//! Cross-platform OS integration: Linux MPRIS2 D-Bus server & GNOME color-scheme detection.

#[cfg(target_os = "linux")]
pub mod mpris;

use meilox_model::{PlaybackStatus, Track};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DesktopSessionKind {
    Wayland,
    X11,
    MacOs,
    Windows,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SystemColorScheme {
    NoPreference,
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformEnvironment {
    pub os: String,
    pub desktop_env: Option<String>,
    pub session: DesktopSessionKind,
    pub supports_mpris2: bool,
    pub color_scheme: SystemColorScheme,
}

impl PlatformEnvironment {
    pub fn detect() -> Self {
        let desktop_env = std::env::var("XDG_CURRENT_DESKTOP").ok();
        let session = match std::env::var("XDG_SESSION_TYPE")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "wayland" => DesktopSessionKind::Wayland,
            "x11" => DesktopSessionKind::X11,
            _ if cfg!(target_os = "macos") => DesktopSessionKind::MacOs,
            _ if cfg!(target_os = "windows") => DesktopSessionKind::Windows,
            _ => DesktopSessionKind::Unknown,
        };
        Self {
            os: std::env::consts::OS.to_owned(),
            desktop_env,
            session,
            supports_mpris2: cfg!(target_os = "linux"),
            color_scheme: SystemColorScheme::NoPreference,
        }
    }
}

/// Commands received from OS media controls (GNOME top bar, lock screen, hardware media keys).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MprisCommand {
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    SeekOffsetUs(i64),
    SetVolume(f64),
}

/// Snapshot projected onto Linux MPRIS2 D-Bus (`org.mpris.MediaPlayer2.Player`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MprisMetadataProjection {
    pub status: PlaybackStatus,
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_us: u64,
    pub position_us: u64,
    pub volume: f64,
}

impl Default for MprisMetadataProjection {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Stopped,
            track_id: String::new(),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            duration_us: 0,
            position_us: 0,
            volume: 0.85,
        }
    }
}

impl MprisMetadataProjection {
    pub fn from_track(
        track: &Track,
        status: PlaybackStatus,
        position_ms: u64,
        volume: f32,
    ) -> Self {
        Self {
            status,
            track_id: format!("{}:{}", track.provider_id, track.track_id),
            title: track.title.clone(),
            artist: track.artist_display(),
            album: track
                .album
                .as_ref()
                .map_or_else(String::new, |a| a.title.clone()),
            duration_us: track.duration_ms.saturating_mul(1_000),
            position_us: position_ms.saturating_mul(1_000),
            volume: f64::from(volume.clamp(0.0, 1.0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_linux_mpris_capability() {
        let env = PlatformEnvironment::detect();
        assert_eq!(env.supports_mpris2, cfg!(target_os = "linux"));
    }
}
