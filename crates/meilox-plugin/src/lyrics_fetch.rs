//! Independent HTTPS lyrics fetcher for sources that do not declare `lyrics.get`
//! (notably official `org.meilox.source.netease`).
//!
//! Fetches public NetEase `/api/song/lyric/v1` (YRC word-by-word + LRC + translation + romanization)
//! over a pooled HTTPS client without exposing any user credentials or cookies.

use std::sync::OnceLock;
use std::time::Duration;

use reqwest::blocking::Client;
use serde_json::Value;

use crate::RuntimeError;

#[derive(Debug, Clone, Default)]
pub struct RawNeteaseLyrics {
    pub yrc: Option<String>,
    pub lrc: Option<String>,
    pub translation: Option<String>,
    pub romanization: Option<String>,
}

fn pooled_lyrics_client() -> Result<&'static Client, RuntimeError> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    if let Some(existing) = CLIENT.get() {
        return Ok(existing);
    }
    let built = Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(8))
        .pool_max_idle_per_host(4)
        .build()
        .map_err(|e| RuntimeError::Transport(e.without_url().to_string()))?;
    let _ = CLIENT.set(built);
    CLIENT
        .get()
        .ok_or_else(|| RuntimeError::Transport("lyrics client unavailable".into()))
}

fn extract_lyric_field(root: &Value, key: &str) -> Option<String> {
    root.get(key)
        .and_then(|v| v.get("lyric"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Fetches public NetEase lyrics (YRC word-by-word + LRC + translation + romanization) for a numeric track ID.
pub fn fetch_netease_lyrics_raw(track_id: &str) -> Result<Option<RawNeteaseLyrics>, RuntimeError> {
    let clean_id = track_id.trim();
    if clean_id.is_empty() || clean_id.len() > 32 || !clean_id.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }

    let url = format!(
        "https://music.163.com/api/song/lyric/v1?id={clean_id}&cp=false&tv=0&lv=0&rv=0&kv=0&yv=0&ytv=0&yrv=0"
    );
    let client = pooled_lyrics_client()?;
    let resp = client
        .get(&url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36",
        )
        .header("Referer", "https://music.163.com/")
        .send()
        .map_err(|e| RuntimeError::Transport(e.without_url().to_string()))?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let body: Value = resp
        .json()
        .map_err(|e| RuntimeError::InvalidResponse(e.to_string()))?;

    let yrc = extract_lyric_field(&body, "yrc");
    let lrc = extract_lyric_field(&body, "lrc");
    let translation =
        extract_lyric_field(&body, "ytlrc").or_else(|| extract_lyric_field(&body, "tlyric"));
    let romanization =
        extract_lyric_field(&body, "yromalrc").or_else(|| extract_lyric_field(&body, "romalrc"));

    if yrc.is_none() && lrc.is_none() {
        return Ok(None);
    }
    Ok(Some(RawNeteaseLyrics {
        yrc,
        lrc,
        translation,
        romanization,
    }))
}
