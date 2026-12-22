//! AES-256-GCM encrypted per-plugin configuration and storage vault.
//!
//! Enforces MeiloX `.meisource` limits (<= 64 keys, <= 64 KiB JSON) and binds ciphertext
//! to `(package_id, namespace)` via AAD so secrets cannot be transplanted across plugins.

use std::collections::BTreeMap;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use rand::RngCore;
use sha2::{Digest, Sha256};
use thiserror::Error;

const MAX_STORAGE_KEYS: usize = 64;
const MAX_STORAGE_BYTES: usize = 64 * 1024;
const NONCE_LEN: usize = 12;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VaultError {
    #[error("storage exceeds maximum 64 keys ({0})")]
    TooManyKeys(usize),
    #[error("storage exceeds maximum 64 KiB budget ({0} bytes)")]
    TooLarge(usize),
    #[error("serialization error: {0}")]
    Json(String),
    #[error("encryption failed")]
    EncryptFailed,
    #[error("decryption failed or authentication tag mismatch")]
    DecryptFailed,
}

#[derive(Clone)]
pub struct PluginVault {
    master_key: [u8; 32],
}

impl PluginVault {
    /// Derives a 256-bit vault key from a host-owned seed bytes buffer.
    pub fn from_seed(seed: &[u8]) -> Self {
        let digest = Sha256::digest(seed);
        let mut master_key = [0u8; 32];
        master_key.copy_from_slice(&digest);
        Self { master_key }
    }

    pub fn encrypt_map(
        &self,
        package_id: &str,
        namespace: &str,
        map: &BTreeMap<String, String>,
    ) -> Result<Vec<u8>, VaultError> {
        if map.len() > MAX_STORAGE_KEYS {
            return Err(VaultError::TooManyKeys(map.len()));
        }
        let plaintext = serde_json::to_vec(map).map_err(|e| VaultError::Json(e.to_string()))?;
        if plaintext.len() > MAX_STORAGE_BYTES {
            return Err(VaultError::TooLarge(plaintext.len()));
        }

        let cipher = Aes256Gcm::new((&self.master_key).into());
        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let aad = format!("{package_id}:{namespace}");

        let ciphertext = cipher
            .encrypt(
                nonce,
                Payload {
                    msg: &plaintext,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| VaultError::EncryptFailed)?;

        let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    pub fn decrypt_map(
        &self,
        package_id: &str,
        namespace: &str,
        blob: &[u8],
    ) -> Result<BTreeMap<String, String>, VaultError> {
        if blob.len() <= NONCE_LEN {
            return Err(VaultError::DecryptFailed);
        }
        let (nonce_bytes, ciphertext) = blob.split_at(NONCE_LEN);
        let cipher = Aes256Gcm::new((&self.master_key).into());
        let nonce = Nonce::from_slice(nonce_bytes);
        let aad = format!("{package_id}:{namespace}");

        let plaintext = cipher
            .decrypt(
                nonce,
                Payload {
                    msg: ciphertext,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| VaultError::DecryptFailed)?;

        serde_json::from_slice(&plaintext).map_err(|e| VaultError::Json(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypts_decrypts_and_rejects_cross_plugin_aad_tampering() {
        let vault = PluginVault::from_seed(b"meilox-test-seed");
        let mut map = BTreeMap::new();
        map.insert("cookie".to_owned(), "MUSIC_U=secret_token".to_owned());

        let blob = vault
            .encrypt_map("org.meilox.source.netease", "storage", &map)
            .expect("encrypt");
        let decoded = vault
            .decrypt_map("org.meilox.source.netease", "storage", &blob)
            .expect("decrypt");
        assert_eq!(decoded, map);

        // Transplanting ciphertext to another package ID MUST fail authentication
        assert_eq!(
            vault.decrypt_map("org.evil.plugin", "storage", &blob),
            Err(VaultError::DecryptFailed)
        );
    }

    #[test]
    fn enforces_64_key_limit() {
        let vault = PluginVault::from_seed(b"seed");
        let mut map = BTreeMap::new();
        for i in 0..65 {
            map.insert(format!("k{i}"), "v".to_owned());
        }
        assert_eq!(
            vault.encrypt_map("org.example.a", "storage", &map),
            Err(VaultError::TooManyKeys(65))
        );
    }
}
