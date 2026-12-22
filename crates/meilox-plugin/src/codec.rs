//! Pure-Rust implementation of the `netease.transport` wire codec (`api`, `eapi`, `weapi`).
//!
//! Enables official `MeiloX-Netease-Source` `.meisource` plugins to run natively on Linux,
//! macOS, and Windows without any proprietary vendor binaries.

use aes::Aes128;
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyInit, KeyIvInit, block_padding::Pkcs7};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use md5::{Digest, Md5};
use num_bigint::BigUint;
use rand::Rng;
use thiserror::Error;

const PRESET_KEY: &[u8; 16] = b"0CoJUm6Qyw8W8jud";
const WEAPI_IV: &[u8; 16] = b"0102030405060708";
const EAPI_KEY: &[u8; 16] = b"e82ckenh8dichen8";
const RSA_EXPONENT_HEX: &str = "010001";
const RSA_MODULUS_HEX: &str = "00e0b509f6259df8642dbc35662901477df22677ec152b5ff68ace615bb7b725152b3ab17a876aea8a5aa76d2e417629ec4ee341f56135fccf695280104e0312ecbda92557c93870114af6c9d05c4f7f0c3685b7a46bee255932575cce10b424d813cfe4875d3e82047b97ddef52741d546b8e289dc6935b3ece0462db0a22b8e7";

type Aes128EcbEnc = ecb::Encryptor<Aes128>;
type Aes128EcbDec = ecb::Decryptor<Aes128>;
type Aes128CbcEnc = cbc::Encryptor<Aes128>;

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("invalid weapi key length (expected 16 ASCII bytes)")]
    InvalidWeapiKey,
    #[error("invalid api mode JSON object payload")]
    InvalidApiPayload,
    #[error("eapi AES decryption failed")]
    DecryptFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EapiEncoded {
    pub params_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeapiEncoded {
    pub params_base64: String,
    pub enc_sec_key_hex: String,
}

/// Encodes a NetEase `api` JSON object body into `application/x-www-form-urlencoded` form pairs.
///
/// The official `.meisource` plugin emits `Content-Type: application/json` with a JSON string
/// payload for all `netease.transport` modes; the host codec converts `api` mode payloads into
/// flat form fields (serializing nested objects/arrays as compact JSON and omitting `null`).
pub fn encode_api_form_fields(json_body: &str) -> Result<Vec<(String, String)>, CodecError> {
    let trimmed = json_body.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let value: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|_| CodecError::InvalidApiPayload)?;
    let Some(map) = value.as_object() else {
        return Err(CodecError::InvalidApiPayload);
    };
    let mut pairs = Vec::with_capacity(map.len());
    for (key, val) in map {
        match val {
            serde_json::Value::Null => {}
            serde_json::Value::String(s) => pairs.push((key.clone(), s.clone())),
            serde_json::Value::Bool(b) => {
                pairs.push((key.clone(), if *b { "true" } else { "false" }.to_owned()));
            }
            serde_json::Value::Number(n) => pairs.push((key.clone(), n.to_string())),
            serde_json::Value::Array(_) | serde_json::Value::Object(_) => {
                let serialized =
                    serde_json::to_string(val).map_err(|_| CodecError::InvalidApiPayload)?;
                pairs.push((key.clone(), serialized));
            }
        }
    }
    Ok(pairs)
}

/// Encodes a NetEase `eapi` request payload using MD5 digest + AES-128-ECB (PKCS7).
pub fn encrypt_eapi(signing_path: &str, json_body: &str) -> EapiEncoded {
    let message = format!("nobody{signing_path}use{json_body}md5forencrypt");
    let digest_hex = hex::encode(Md5::digest(message.as_bytes()));
    let framed = format!("{signing_path}-36cd479b6b5-{json_body}-36cd479b6b5-{digest_hex}");
    let encrypted =
        Aes128EcbEnc::new(EAPI_KEY.into()).encrypt_padded_vec_mut::<Pkcs7>(framed.as_bytes());
    EapiEncoded {
        params_hex: hex::encode_upper(encrypted),
    }
}

/// Decrypts an `eapi` AES-128-ECB binary response body back to plaintext UTF-8 bytes.
pub fn decrypt_eapi_bytes(ciphertext: &[u8]) -> Result<Vec<u8>, CodecError> {
    Aes128EcbDec::new(EAPI_KEY.into())
        .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
        .map_err(|_| CodecError::DecryptFailed)
}

/// Encodes a NetEase `weapi` request payload using double AES-128-CBC + RSA-1024.
pub fn encrypt_weapi(
    json_body: &str,
    custom_key: Option<&str>,
) -> Result<WeapiEncoded, CodecError> {
    let key_str = match custom_key {
        Some(k) => {
            if k.len() != 16 || !k.is_ascii() {
                return Err(CodecError::InvalidWeapiKey);
            }
            k.to_owned()
        }
        None => random_alnum_key_16(),
    };

    let first_pass = Aes128CbcEnc::new(PRESET_KEY.into(), WEAPI_IV.into())
        .encrypt_padded_vec_mut::<Pkcs7>(json_body.as_bytes());
    let first_b64 = BASE64.encode(first_pass);

    let key_bytes: [u8; 16] = key_str
        .as_bytes()
        .try_into()
        .map_err(|_| CodecError::InvalidWeapiKey)?;
    let second_pass = Aes128CbcEnc::new((&key_bytes).into(), WEAPI_IV.into())
        .encrypt_padded_vec_mut::<Pkcs7>(first_b64.as_bytes());

    let enc_sec_key_hex = rsa_encrypt_reversed(&key_str);

    Ok(WeapiEncoded {
        params_base64: BASE64.encode(second_pass),
        enc_sec_key_hex,
    })
}

fn rsa_encrypt_reversed(key_16: &str) -> String {
    let reversed: Vec<u8> = key_16.bytes().rev().collect();
    let msg = BigUint::from_bytes_be(&reversed);
    let exp = BigUint::parse_bytes(RSA_EXPONENT_HEX.as_bytes(), 16).unwrap_or_default();
    let modulus = BigUint::parse_bytes(RSA_MODULUS_HEX.as_bytes(), 16).unwrap_or_default();
    let cipher = msg.modpow(&exp, &modulus);
    format!("{cipher:0>256x}")
}

fn random_alnum_key_16() -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = rand::thread_rng();
    (0..16)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eapi_encrypt_and_decrypt_round_trips_exact_frame() {
        let encoded = encrypt_eapi("/api/song/enhance/player/url/v1", r#"{"ids":"[123]"}"#);
        assert_ne!(encoded.params_hex, "");
        let cipher_bytes = hex::decode(&encoded.params_hex).expect("valid hex");
        let plain = decrypt_eapi_bytes(&cipher_bytes).expect("decrypt eapi");
        let plain_str = String::from_utf8(plain).expect("utf8");
        assert!(plain_str.starts_with("/api/song/enhance/player/url/v1-36cd479b6b5-"));
        assert!(plain_str.contains(r#"{"ids":"[123]"}"#));
    }

    #[test]
    fn weapi_produces_valid_base64_and_256_hex_rsa_key() {
        let encoded =
            encrypt_weapi(r#"{"s":"Mock","type":1}"#, Some("1234567890abcdef")).expect("weapi");
        assert_ne!(encoded.params_base64, "");
        assert_eq!(encoded.enc_sec_key_hex.len(), 256);
        assert!(
            encoded
                .enc_sec_key_hex
                .chars()
                .all(|c| c.is_ascii_hexdigit())
        );
    }

    #[test]
    fn api_form_encoder_flattens_primitives_serializes_nested_and_omits_nulls() {
        let pairs = encode_api_form_fields(
            r#"{"s":"晴天","type":1,"csrf_token":null,"total":true,"ids":[1,2],"meta":{"a":1}}"#,
        )
        .expect("encode api form");
        assert!(pairs.contains(&("s".into(), "晴天".into())));
        assert!(pairs.contains(&("type".into(), "1".into())));
        assert!(pairs.contains(&("total".into(), "true".into())));
        assert!(pairs.contains(&("ids".into(), "[1,2]".into())));
        assert!(pairs.contains(&("meta".into(), r#"{"a":1}"#.into())));
        assert!(!pairs.iter().any(|(k, _)| k == "csrf_token"));
        assert!(encode_api_form_fields("[1,2,3]").is_err());
    }
}
