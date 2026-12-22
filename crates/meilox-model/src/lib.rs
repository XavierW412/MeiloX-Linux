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

/// Origin from which a `.meisource` package was installed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceInstallOrigin {
    OfficialRegistry,
    LocalFile,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcePermissionsSnapshot {
    #[serde(default)]
    pub network: Vec<String>,
    #[serde(default)]
    pub storage: bool,
    #[serde(default)]
    pub effects: Vec<String>,
    #[serde(default)]
    pub native_sdks: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcePermissionDiff {
    #[serde(default)]
    pub added_network: Vec<String>,
    #[serde(default)]
    pub removed_network: Vec<String>,
    #[serde(default)]
    pub added_effects: Vec<String>,
    #[serde(default)]
    pub removed_effects: Vec<String>,
    #[serde(default)]
    pub added_native_sdks: Vec<String>,
    #[serde(default)]
    pub removed_native_sdks: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage_changed: Option<(bool, bool)>,
}

impl SourcePermissionDiff {
    pub fn has_expansion(&self) -> bool {
        !self.added_network.is_empty()
            || !self.added_effects.is_empty()
            || !self.added_native_sdks.is_empty()
            || matches!(self.storage_changed, Some((false, true)))
    }

    pub fn is_empty(&self) -> bool {
        self.added_network.is_empty()
            && self.removed_network.is_empty()
            && self.added_effects.is_empty()
            && self.removed_effects.is_empty()
            && self.added_native_sdks.is_empty()
            && self.removed_native_sdks.is_empty()
            && self.storage_changed.is_none()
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
    #[serde(default)]
    pub source_revision: u64,
    #[serde(default)]
    pub storage_permission: bool,
    #[serde(default)]
    pub effect_grants: Vec<String>,
    #[serde(default)]
    pub native_sdk_grants: Vec<String>,
    #[serde(default)]
    pub install_origin: SourceInstallOrigin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
}

impl InstalledSourceSummary {
    pub fn permissions_snapshot(&self) -> SourcePermissionsSnapshot {
        SourcePermissionsSnapshot {
            network: self.network_grants.clone(),
            storage: self.storage_permission,
            effects: self.effect_grants.clone(),
            native_sdks: self.native_sdk_grants.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInstallPreview {
    pub package_id: String,
    pub provider_id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub api_version: u32,
    pub sha256: String,
    pub origin: SourceInstallOrigin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    pub permissions: SourcePermissionsSnapshot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing_sha256: Option<String>,
    pub permission_diff: SourcePermissionDiff,
    pub requires_permission_approval: bool,
    pub already_installed_same_hash: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnsureSourceStatus {
    Ready,
    Disabled,
    NeedsApproval,
    Offline,
    CorruptPackage,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnsureSourceAction {
    Enable,
    ApproveAndInstall,
    Retry,
    ImportOfflineFile,
    ContinueLocal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnsureSourceOutcome {
    pub status: EnsureSourceStatus,
    pub package_id: String,
    pub provider_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed: Option<InstalledSourceSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<SourceInstallPreview>,
    pub message: String,
    pub available_actions: Vec<EnsureSourceAction>,
    pub installed_sources: Vec<InstalledSourceSummary>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VaultKeyMode {
    SecretService,
    #[default]
    PrivateKeyFile,
    EphemeralSessionOnly,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    #[default]
    LoggedOut,
    Authenticated,
    OfflinePending,
    Expired,
}

/// Public, verified server-side account identity summary (never contains cookies or tokens).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub account_id: String,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_type: Option<String>,
}

/// Public session projection for an installed source package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSessionState {
    pub package_id: String,
    pub provider_id: String,
    pub status: SessionStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<AccountSummary>,
    pub session_epoch: u64,
    pub source_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_at_unix: Option<i64>,
    #[serde(default)]
    pub vault_mode: VaultKeyMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

impl SourceSessionState {
    pub fn logged_out(
        package_id: impl Into<String>,
        provider_id: impl Into<String>,
        session_epoch: u64,
        source_revision: u64,
        vault_mode: VaultKeyMode,
    ) -> Self {
        Self {
            package_id: package_id.into(),
            provider_id: provider_id.into(),
            status: SessionStatus::LoggedOut,
            account: None,
            session_epoch,
            source_revision,
            verified_at_unix: None,
            vault_mode,
            error_message: None,
        }
    }

    pub fn account_scope(&self) -> String {
        match (self.status, &self.account) {
            (SessionStatus::Authenticated | SessionStatus::OfflinePending, Some(acct)) => {
                format!("acct:{}", acct.account_id)
            }
            _ => "guest".to_owned(),
        }
    }
}

/// Compact SVG path representation of an ISO/IEC 18004 QR Code matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrMatrix {
    pub size: u8,
    pub svg_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QrLoginStage {
    Idle,
    FetchingKey,
    WaitingScan,
    WaitingConfirm,
    Verifying,
    Authenticated,
    Expired,
    Cancelled,
    Error,
}

/// Safe UI-facing projection of the active QR login state (never exposes raw `key` or `url`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrLoginSnapshot {
    pub attempt_id: u64,
    pub package_id: String,
    pub stage: QrLoginStage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qr_matrix: Option<QrMatrix>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_ms: Option<u64>,
    pub message: String,
    pub retryable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<AccountSummary>,
}

impl QrLoginSnapshot {
    pub fn idle(package_id: impl Into<String>) -> Self {
        Self {
            attempt_id: 0,
            package_id: package_id.into(),
            stage: QrLoginStage::Idle,
            qr_matrix: None,
            expires_at_ms: None,
            message: String::new(),
            retryable: false,
            account: None,
        }
    }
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

/// Summary of a user-created, saved, or browsed playlist (`L10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    pub provider_id: String,
    pub playlist_id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creator_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play_count: Option<u64>,
    #[serde(default)]
    pub editable_actions: Vec<String>,
    #[serde(default)]
    pub is_liked_playlist: bool,
}

/// Paginated list of playlists with loop/error guard metadata (`L10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistPage {
    pub items: Vec<PlaylistSummary>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub next_offset: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pagination_warning: Option<String>,
}

/// Paginated track list or playlist-snapshot backed liked songs response (`L10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackPage {
    pub items: Vec<Track>,
    /// Complete ordered track IDs when the source returns a `PlaylistSnapshot` (preserves duplicates).
    #[serde(default)]
    pub track_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_count: Option<u64>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub next_offset: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist: Option<PlaylistSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pagination_warning: Option<String>,
}

/// Complete playlist detail header + ordered track ID index + hydrated track slots (`L10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetailSnapshot {
    pub playlist: PlaylistSummary,
    /// Complete ordered opaque track IDs (duplicates preserved).
    pub track_ids: Vec<String>,
    /// Initial hydrated tracks aligned by index (or first page when `track_ids` is empty).
    pub tracks: Vec<Option<Track>>,
    /// Indices already requested whose metadata could not be resolved (shown as unavailable).
    #[serde(default)]
    pub unavailable_indices: Vec<usize>,
    pub supports_catalog_batch: bool,
    pub catalog_batch_size: u32,
    pub has_more_paged_tracks: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// Result of hydrating a slice of playlist tracks via `catalog.tracks` or `playlist.tracks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HydratedTrackSlice {
    pub offset: u32,
    pub tracks: Vec<Option<Track>>,
    #[serde(default)]
    pub unavailable_indices: Vec<usize>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub next_offset: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pagination_warning: Option<String>,
}

/// Summary of an album from saved library, search, or artist discography (`L11`/`D11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub provider_id: String,
    pub album_id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork_uri: Option<String>,
    #[serde(default)]
    pub artists: Vec<ArtistCredit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumPage {
    pub items: Vec<AlbumSummary>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub next_offset: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pagination_warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetailSnapshot {
    pub album: AlbumSummary,
    pub tracks: Vec<Track>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// Summary of an artist from followed artists, search, or discovery (`L11`/`D11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistSummary {
    pub provider_id: String,
    pub artist_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistPage {
    pub items: Vec<ArtistSummary>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub next_offset: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pagination_warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDetailSnapshot {
    pub artist: ArtistSummary,
    pub top_tracks: Vec<Track>,
    pub albums: Vec<AlbumSummary>,
}

/// Verified user profile metrics (`L11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountProfileDetail {
    pub account_id: String,
    pub nickname: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listen_songs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub followers: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist_subscribed_count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedCategory {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedCardItem {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub target_kind: String,
    pub provider_id: String,
    pub content_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedSection {
    pub id: String,
    pub title: String,
    pub layout: String,
    pub cards: Vec<FeedCardItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedPage {
    pub sections: Vec<FeedSection>,
    #[serde(default)]
    pub categories: Vec<FeedCategory>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyRecommendationsPage {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub reasons: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultsPage {
    pub search_type: String,
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub playlists: Vec<PlaylistSummary>,
    #[serde(default)]
    pub albums: Vec<AlbumSummary>,
    #[serde(default)]
    pub artists: Vec<ArtistSummary>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub next_offset: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pagination_warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedLinkTarget {
    pub kind: String,
    pub provider_id: String,
    pub content_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PodcastSummary {
    pub provider_id: String,
    pub podcast_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_name: Option<String>,
    pub program_count: u64,
    pub subscriber_count: u64,
    pub play_count: u64,
    pub is_subscribed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PodcastProgramItem {
    pub provider_id: String,
    pub program_id: String,
    pub podcast_id: String,
    pub podcast_name: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub duration_ms: u64,
    pub listener_count: u64,
    pub liked_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_song_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub create_time: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PodcastHomeData {
    pub categories: Vec<FeedCategory>,
    pub featured: Vec<PodcastSummary>,
    pub personalized: Vec<PodcastSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PodcastDetailData {
    pub podcast: PodcastSummary,
    pub programs: Vec<PodcastProgramItem>,
    pub has_more: bool,
    pub total_count: u64,
    pub next_offset: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentSongRecord {
    pub track: Track,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played_at_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play_count: Option<u64>,
    pub source_kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningStatsSummary {
    pub period: String,
    pub total_minutes: u64,
    pub listened_days: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutputDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

// --- R3 X10 Social (Comments / Messages / Wiki) ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentRowDto {
    pub comment_id: String,
    pub user_id: String,
    pub nickname: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    pub content: String,
    pub time: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_str: Option<String>,
    pub liked: bool,
    pub liked_count: u64,
    pub reply_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentPageDto {
    pub comments: Vec<CommentRowDto>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    pub total_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateConversationDto {
    pub id: String,
    pub peer_id: String,
    pub peer_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer_avatar: Option<String>,
    pub last_message_time: i64,
    pub summary: String,
    pub unread_count: u64,
    pub is_official_group: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateMessageDto {
    pub id: String,
    pub from_id: String,
    pub from_name: String,
    pub time: i64,
    pub text: String,
}

// --- R3 X11 Cloud Disk ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudSongDto {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub album: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    pub duration_ms: u64,
    pub file_size: u64,
    pub bitrate: u64,
    pub add_time: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudPageDto {
    pub songs: Vec<CloudSongDto>,
    pub count: u64,
    pub used_size: u64,
    pub max_size: u64,
    pub has_more: bool,
    pub next_offset: u32,
}

// --- R3 X12 Together & X13 Security ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TogetherRoomDto {
    pub id: String,
    pub creator_id: String,
    pub member_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountBindingDto {
    pub binding_type: i64,
    pub bound: bool,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDeviceDto {
    pub key: String,
    pub name: String,
    pub region: String,
    pub last_active_time: i64,
    pub current: bool,
    pub os: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSecuritySummaryDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone_masked: Option<String>,
    pub phone_bound: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protection_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_count: Option<u64>,
    #[serde(default)]
    pub bindings: Vec<AccountBindingDto>,
    #[serde(default)]
    pub errors: Vec<String>,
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
