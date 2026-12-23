//! Bounded, in-memory remote audio streaming for active playback (`P10`).
//!
//! Enforces:
//! - Strict `NetworkPolicy` domain/HTTPS validation on initial URL and all redirect hops
//! - Conservative `NO_STORE` default: zero temporary audio files written to disk
//! - Sensitive request headers stripped on cross-origin redirects
//! - Signed audio URLs and headers never written to SQLite or logs

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::blocking::Client;
use serde_json::Value;

use crate::{NetworkPolicy, RuntimeError};

pub const MAX_MEDIA_BYTES: u64 = 128 * 1024 * 1024;
const MAX_MEDIA_REDIRECTS: usize = 4;

fn pooled_media_client() -> Result<&'static Client, RuntimeError> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    if let Some(existing) = CLIENT.get() {
        return Ok(existing);
    }
    let built = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(300))
        .pool_max_idle_per_host(6)
        .build()
        .map_err(|e| RuntimeError::Transport(e.without_url().to_string()))?;
    let _ = CLIENT.set(built);
    CLIENT
        .get()
        .ok_or_else(|| RuntimeError::Transport("media client unavailable".into()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCachePolicy {
    Allow,
    NoStore,
}

impl MediaCachePolicy {
    /// Parses `AudioResource.cachePolicy`, defaulting conservatively to `NoStore`.
    pub fn from_resource(resource: &Value) -> Self {
        match resource.get("cachePolicy").and_then(Value::as_str) {
            Some("ALLOW") => Self::Allow,
            _ => Self::NoStore,
        }
    }
}

#[derive(Debug, Clone)]
pub struct InMemoryMediaResource {
    pub bytes: Vec<u8>,
    pub extension: Option<String>,
    pub cache_policy: MediaCachePolicy,
    pub quality: Option<String>,
}

/// Live validated HTTPS audio response ready for progressive in-memory streaming.
pub struct OpenedMediaStream {
    pub response: reqwest::blocking::Response,
    pub content_length: Option<u64>,
    pub extension: Option<String>,
    pub cache_policy: MediaCachePolicy,
    pub quality: Option<String>,
}

/// Maps `mimeType` or URL path suffix into a Symphonia probe extension hint.
pub fn infer_audio_extension(mime: Option<&str>, uri: &str) -> Option<String> {
    if let Some(m) = mime {
        let lower = m
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let ext = match lower.as_str() {
            "audio/mpeg" | "audio/mp3" => Some("mp3"),
            "audio/flac" | "audio/x-flac" => Some("flac"),
            "audio/mp4" | "audio/aac" | "audio/x-m4a" | "audio/m4a" => Some("m4a"),
            "audio/ogg" | "application/ogg" => Some("ogg"),
            "audio/wav" | "audio/x-wav" | "audio/wave" => Some("wav"),
            _ => None,
        };
        if let Some(found) = ext {
            return Some(found.to_owned());
        }
    }
    let path_only = uri.split('?').next().unwrap_or(uri);
    let suffix = path_only.rsplit('.').next()?.to_ascii_lowercase();
    match suffix.as_str() {
        "mp3" | "flac" | "m4a" | "mp4" | "aac" | "ogg" | "wav" | "opus" => Some(suffix),
        _ => None,
    }
}

fn is_blocked_header(name: &str) -> bool {
    ["host", "content-length", "transfer-encoding", "connection"]
        .iter()
        .any(|blocked| name.eq_ignore_ascii_case(blocked))
}

fn is_sensitive_header(name: &str) -> bool {
    [
        "cookie",
        "authorization",
        "proxy-authorization",
        "x-music-u",
    ]
    .iter()
    .any(|h| name.eq_ignore_ascii_case(h))
}

fn extract_resource_headers(resource: &Value) -> Result<Vec<(String, String)>, RuntimeError> {
    let mut headers_list = Vec::new();
    if let Some(headers) = resource.get("headers").and_then(Value::as_object) {
        for (name, value) in headers {
            if let Some(val) = value.as_str() {
                if is_blocked_header(name) {
                    return Err(RuntimeError::InvalidResponse("invalid audio header".into()));
                }
                headers_list.push((name.clone(), val.to_owned()));
            }
        }
    }
    Ok(headers_list)
}

fn send_media_request_with_redirects(
    policy: &NetworkPolicy,
    initial_url: url::Url,
    headers_list: &[(String, String)],
) -> Result<(reqwest::blocking::Response, url::Url), RuntimeError> {
    let initial_origin = (
        initial_url.scheme().to_owned(),
        initial_url.host_str().unwrap_or_default().to_owned(),
        initial_url.port_or_known_default(),
    );
    let client = pooled_media_client()?;

    let mut current_url = initial_url;
    let mut hops = 0usize;
    loop {
        let same_origin = (
            current_url.scheme(),
            current_url.host_str().unwrap_or_default(),
            current_url.port_or_known_default(),
        ) == (
            initial_origin.0.as_str(),
            initial_origin.1.as_str(),
            initial_origin.2,
        );
        let mut req = client.get(current_url.clone());
        for (name, val) in headers_list {
            if !same_origin && is_sensitive_header(name) {
                continue;
            }
            req = req.header(name.as_str(), val.as_str());
        }
        let resp = req
            .send()
            .map_err(|e| RuntimeError::Transport(e.without_url().to_string()))?;
        let status = resp.status();
        if status.is_redirection() {
            if hops >= MAX_MEDIA_REDIRECTS {
                return Err(RuntimeError::Transport(
                    "audio redirect limit exceeded".into(),
                ));
            }
            let location = resp
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| RuntimeError::InvalidResponse("redirect missing Location".into()))?;
            let next_url = current_url
                .join(location)
                .map_err(|_| RuntimeError::InvalidResponse("invalid redirect URL".into()))?;
            current_url = policy.validate_url(next_url.as_str())?;
            hops += 1;
            continue;
        }
        if !status.is_success() {
            return Err(RuntimeError::Transport(format!("HTTP {}", status.as_u16())));
        }
        return Ok((resp, current_url));
    }
}

/// Opens a validated HTTPS audio response immediately without downloading the whole body first.
/// Allows callers to stream chunks progressively into RAM (`NO_STORE`, zero disk tempfiles).
pub fn open_audio_resource_stream(
    grants: &[String],
    resource: &Value,
) -> Result<OpenedMediaStream, RuntimeError> {
    let policy = NetworkPolicy::from_grants(grants)?;
    let uri = resource
        .get("uri")
        .and_then(Value::as_str)
        .ok_or_else(|| RuntimeError::InvalidResponse("missing audio URI".into()))?;
    let initial_url = policy.validate_url(uri)?;
    let headers_list = extract_resource_headers(resource)?;
    let (response, final_url) =
        send_media_request_with_redirects(&policy, initial_url, &headers_list)?;

    let content_length = response.content_length();
    if content_length.is_some_and(|length| length > MAX_MEDIA_BYTES) {
        return Err(RuntimeError::InvalidResponse(
            "audio resource exceeds 128 MiB".into(),
        ));
    }

    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let mime_hint = resource
        .get("mimeType")
        .and_then(Value::as_str)
        .or(content_type.as_deref());
    let extension = infer_audio_extension(mime_hint, final_url.as_str());

    Ok(OpenedMediaStream {
        response,
        content_length,
        extension,
        cache_policy: MediaCachePolicy::from_resource(resource),
        quality: resource
            .get("quality")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

/// Downloads a plugin-resolved `AudioResource` strictly into RAM (zero disk writes).
/// Returns `Err(RuntimeError::Transport(...))` with status hints when a signed URL expires (401/403/410).
pub fn fetch_audio_resource_in_memory(
    grants: &[String],
    resource: &Value,
) -> Result<InMemoryMediaResource, RuntimeError> {
    let opened = open_audio_resource_stream(grants, resource)?;
    let capacity = opened
        .content_length
        .and_then(|n| usize::try_from(n.min(MAX_MEDIA_BYTES)).ok())
        .unwrap_or(256 * 1024);
    let mut bytes = Vec::with_capacity(capacity);
    let len = std::io::copy(&mut opened.response.take(MAX_MEDIA_BYTES + 1), &mut bytes)
        .map_err(|e| RuntimeError::Transport(e.to_string()))?;
    if len == 0 || len > MAX_MEDIA_BYTES {
        return Err(RuntimeError::InvalidResponse(
            "empty or oversized audio resource".into(),
        ));
    }

    Ok(InMemoryMediaResource {
        bytes,
        extension: opened.extension,
        cache_policy: opened.cache_policy,
        quality: opened.quality,
    })
}

/// Legacy file-backed buffer helper retained for `ALLOW` cache paths; rejects `NO_STORE` resources.
pub fn buffer_audio_resource(
    grants: &[String],
    resource: &Value,
    mut file: File,
) -> Result<File, RuntimeError> {
    if MediaCachePolicy::from_resource(resource) == MediaCachePolicy::NoStore {
        return Err(RuntimeError::InvalidResponse(
            "NO_STORE audio resource cannot be written to disk".into(),
        ));
    }
    let loaded = fetch_audio_resource_in_memory(grants, resource)?;
    std::io::Write::write_all(&mut file, &loaded.bytes)
        .map_err(|e| RuntimeError::Transport(e.to_string()))?;
    file.seek(SeekFrom::Start(0))
        .map_err(|e| RuntimeError::Transport(e.to_string()))?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ungranted_or_insecure_media_before_network_access() {
        for uri in [
            "http://cdn.example.com/song",
            "https://elsewhere.example/song",
            "https://127.0.0.1/song",
        ] {
            assert!(matches!(
                fetch_audio_resource_in_memory(
                    &["cdn.example.com".into()],
                    &serde_json::json!({"uri": uri}),
                ),
                Err(RuntimeError::NetworkPolicy(_))
            ));
        }
    }

    #[test]
    fn no_store_defaults_conservatively_and_refuses_disk_buffering() {
        assert_eq!(
            MediaCachePolicy::from_resource(
                &serde_json::json!({"uri": "https://cdn.example.com/a.mp3"})
            ),
            MediaCachePolicy::NoStore
        );
        assert_eq!(
            MediaCachePolicy::from_resource(
                &serde_json::json!({"uri": "https://cdn.example.com/a.mp3", "cachePolicy": "NO_STORE"})
            ),
            MediaCachePolicy::NoStore
        );
        assert_eq!(
            MediaCachePolicy::from_resource(
                &serde_json::json!({"uri": "https://cdn.example.com/a.mp3", "cachePolicy": "ALLOW"})
            ),
            MediaCachePolicy::Allow
        );
        assert!(matches!(
            buffer_audio_resource(
                &["cdn.example.com".into()],
                &serde_json::json!({"uri": "https://cdn.example.com/a.mp3", "cachePolicy": "NO_STORE"}),
                tempfile::tempfile().unwrap()
            ),
            Err(RuntimeError::InvalidResponse(_))
        ));
        assert_eq!(
            infer_audio_extension(
                Some("audio/mpeg; charset=binary"),
                "https://cdn.example.com/x"
            ),
            Some("mp3".to_owned())
        );
        assert_eq!(
            infer_audio_extension(None, "https://cdn.example.com/track.flac?token=1"),
            Some("flac".to_owned())
        );
    }
}
