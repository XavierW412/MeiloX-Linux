//! Cross-platform OS integration contracts (Linux MPRIS2 D-Bus, GNOME color-scheme, tray).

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformEnvironment {
    pub os: String,
    pub desktop_env: Option<String>,
    pub session: DesktopSessionKind,
    pub supports_mpris2: bool,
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
        }
    }
}

/// Snapshot projected onto Linux MPRIS2 D-Bus (`org.mpris.MediaPlayer2.Player`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MprisMetadataProjection {
    pub status: PlaybackStatus,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_us: u64,
    pub position_us: u64,
}

impl MprisMetadataProjection {
    pub fn from_track(track: &Track, status: PlaybackStatus, position_ms: u64) -> Self {
        Self {
            status,
            title: track.title.clone(),
            artist: track.artist_display(),
            album: track
                .album
                .as_ref()
                .map_or_else(String::new, |a| a.title.clone()),
            duration_us: track.duration_ms.saturating_mul(1_000),
            position_us: position_ms.saturating_mul(1_000),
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
