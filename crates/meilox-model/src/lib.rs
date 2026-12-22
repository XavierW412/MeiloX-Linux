//! Core cross-layer domain models for MeiloX-Linux.
//!
//! All external content identities are strictly modeled as opaque string pairs
//! `(provider_id, content_id)` following the MeiloX multi-source specification.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Canonical content kind matching MeiloX Source Plugin API 1 & 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContentType {
    Track,
    Playlist,
    Album,
    Artist,
}

/// Typed opaque identity scoped to a specific music provider.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentRef {
    pub provider_id: String,
    #[serde(rename = "type")]
    pub content_type: ContentType,
    pub content_id: String,
}

impl ContentRef {
    pub fn track(provider_id: impl Into<String>, track_id: impl Into<String>) -> Self {
        Self {
            provider_id: provider_id.into(),
            content_type: ContentType::Track,
            content_id: track_id.into(),
        }
    }

    pub fn playlist(provider_id: impl Into<String>, playlist_id: impl Into<String>) -> Self {
        Self {
            provider_id: provider_id.into(),
            content_type: ContentType::Playlist,
            content_id: playlist_id.into(),
        }
    }
}

/// Typed source error codes aligned with upstream `source-plugin.d.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SourceErrorCode {
    AuthRequired,
    AuthExpired,
    Unavailable,
    NotFound,
    Network,
    Timeout,
    InvalidResponse,
    Plugin,
    Unsupported,
    MissingProvider,
    AmbiguousMatch,
    Cancelled,
    PermissionDenied,
    VerificationRequired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistCredit {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumCredit {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub provider_id: String,
    pub track_id: String,
    pub title: String,
    pub artists: Vec<ArtistCredit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album: Option<AlbumCredit>,
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artwork_uri: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_label: Option<String>,
    #[serde(default)]
    pub explicit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
}

impl Track {
    pub fn content_ref(&self) -> ContentRef {
        ContentRef::track(&self.provider_id, &self.track_id)
    }

    pub fn artist_display(&self) -> String {
        if self.artists.is_empty() {
            return "Unknown Artist".to_owned();
        }
        self.artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CachePolicy {
    Allow,
    NoStore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioResource {
    pub uri: String,
    pub quality: String,
    pub actual_provider_id: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    pub cache_policy: CachePolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub provider_id: String,
    pub playlist_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artwork_uri: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub track_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackStatus {
    Stopped,
    Loading,
    Playing,
    Paused,
}

/// Persisted Queue Snapshot v3 aligned with MeiloX queue semantics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub schema_version: u32,
    pub items: Vec<Track>,
    pub current_index: Option<usize>,
    pub position_ms: u64,
    pub repeat_mode: RepeatMode,
    pub shuffle_enabled: bool,
    pub volume: f32,
}

impl Default for QueueSnapshot {
    fn default() -> Self {
        Self {
            schema_version: 3,
            items: Vec::new(),
            current_index: None,
            position_ms: 0,
            repeat_mode: RepeatMode::Off,
            shuffle_enabled: false,
            volume: 0.85,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledSourceSummary {
    pub package_id: String,
    pub provider_id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub api_version: u32,
    pub enabled: bool,
    pub capabilities: Vec<String>,
    pub network_grants: Vec<String>,
    pub sha256: String,
}

/// Word/syllable timing span inside a lyric line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricSyllable {
    pub start_ms: u64,
    pub duration_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LyricVoice {
    Main,
    DuetSecondary,
    Background,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    #[serde(default)]
    pub syllables: Vec<LyricSyllable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub romanization: Option<String>,
    pub voice: LyricVoice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsDocument {
    pub source_name: String,
    pub is_word_by_word: bool,
    pub offset_ms: i64,
    pub lines: Vec<LyricLine>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_ref_preserves_opaque_string_ids() {
        let track_ref = ContentRef::track("qqmusic", "001/abc-leading-zero");
        assert_eq!(track_ref.provider_id, "qqmusic");
        assert_eq!(track_ref.content_id, "001/abc-leading-zero");
        assert_eq!(track_ref.content_type, ContentType::Track);
    }

    #[test]
    fn track_artist_display_formats_cleanly() {
        let track = Track {
            provider_id: "local".to_owned(),
            track_id: "file:1".to_owned(),
            title: "Demo".to_owned(),
            artists: vec![
                ArtistCredit {
                    name: "Yonder Voice".to_owned(),
                    artist_id: None,
                },
                ArtistCredit {
                    name: "瑶山百霊".to_owned(),
                    artist_id: None,
                },
            ],
            album: None,
            duration_ms: 240_000,
            artwork_uri: None,
            quality_label: Some("FLAC 24bit/96kHz".to_owned()),
            explicit: false,
            local_path: None,
        };
        assert_eq!(track.artist_display(), "Yonder Voice, 瑶山百霊");
    }
}
