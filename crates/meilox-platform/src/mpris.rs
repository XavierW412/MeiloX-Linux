//! Native Linux MPRIS2 D-Bus server (`org.mpris.MediaPlayer2.meilox`).
//!
//! Connects to the user session bus on a background thread so GNOME top-bar controls,
//! lock-screen cards, and hardware media keys control MeiloX-Linux natively.

#![allow(clippy::unused_self)]

use std::collections::HashMap;
use std::sync::{Arc, RwLock, mpsc};
use std::thread;

use meilox_model::PlaybackStatus;
use zbus::interface;
use zbus::zvariant::{ObjectPath, Value};

use crate::{MprisCommand, MprisMetadataProjection};

struct MprisRoot;

#[interface(name = "org.mpris.MediaPlayer2")]
impl MprisRoot {
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> &'static str {
        "MeiloX"
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> &'static str {
        "meilox-linux"
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<&'static str> {
        vec!["file", "https"]
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<&'static str> {
        vec![
            "audio/flac",
            "audio/mpeg",
            "audio/mp4",
            "audio/ogg",
            "audio/wav",
        ]
    }
}

struct MprisPlayer {
    state: Arc<RwLock<MprisMetadataProjection>>,
    tx: mpsc::Sender<MprisCommand>,
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl MprisPlayer {
    fn play(&self) {
        let _ = self.tx.send(MprisCommand::Play);
    }

    fn pause(&self) {
        let _ = self.tx.send(MprisCommand::Pause);
    }

    fn play_pause(&self) {
        let _ = self.tx.send(MprisCommand::PlayPause);
    }

    fn stop(&self) {
        let _ = self.tx.send(MprisCommand::Stop);
    }

    fn next(&self) {
        let _ = self.tx.send(MprisCommand::Next);
    }

    fn previous(&self) {
        let _ = self.tx.send(MprisCommand::Previous);
    }

    fn seek(&self, offset_us: i64) {
        let _ = self.tx.send(MprisCommand::SeekOffsetUs(offset_us));
    }

    #[zbus(property)]
    fn playback_status(&self) -> &'static str {
        let guard = self.state.read().ok();
        match guard.map(|g| g.status) {
            Some(PlaybackStatus::Playing) => "Playing",
            Some(PlaybackStatus::Paused | PlaybackStatus::Loading) => "Paused",
            _ => "Stopped",
        }
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, Value<'static>> {
        let snap = self.state.read().map_or_default(|g| g.clone());
        let mut map: HashMap<String, Value<'static>> = HashMap::new();
        if let Ok(path) = ObjectPath::try_from("/org/meilox/track/current") {
            map.insert("mpris:trackid".to_owned(), Value::from(path));
        }
        if !snap.title.is_empty() {
            map.insert("xesam:title".to_owned(), Value::from(snap.title));
        }
        if !snap.artist.is_empty() {
            map.insert("xesam:artist".to_owned(), Value::from(vec![snap.artist]));
        }
        if !snap.album.is_empty() {
            map.insert("xesam:album".to_owned(), Value::from(snap.album));
        }
        if snap.duration_us > 0 {
            map.insert(
                "mpris:length".to_owned(),
                Value::from(i64::try_from(snap.duration_us).unwrap_or(i64::MAX)),
            );
        }
        map
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.state.read().map_or(0.85, |g| g.volume)
    }

    #[zbus(property)]
    fn set_volume(&self, volume: f64) {
        let _ = self
            .tx
            .send(MprisCommand::SetVolume(volume.clamp(0.0, 1.0)));
    }

    #[zbus(property)]
    fn position(&self) -> i64 {
        let pos = self.state.read().map_or(0, |g| g.position_us);
        i64::try_from(pos).unwrap_or(i64::MAX)
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}

/// Handle for pushing state updates to the Linux MPRIS2 D-Bus service.
pub struct MprisServerHandle {
    state: Arc<RwLock<MprisMetadataProjection>>,
}

impl MprisServerHandle {
    /// Starts the MPRIS2 D-Bus server in a background thread. Fails silently if no session D-Bus exists.
    pub fn spawn(tx: mpsc::Sender<MprisCommand>) -> Self {
        let state = Arc::new(RwLock::new(MprisMetadataProjection::default()));
        let bg_state = Arc::clone(&state);
        let _ = thread::Builder::new()
            .name("meilox-mpris2".to_owned())
            .spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                rt.block_on(async move {
                    let player = MprisPlayer {
                        state: bg_state,
                        tx,
                    };
                    let conn = match zbus::connection::Builder::session() {
                        Ok(b) => match b
                            .name("org.mpris.MediaPlayer2.meilox")
                            .and_then(|b| b.serve_at("/org/mpris/MediaPlayer2", MprisRoot))
                            .and_then(|b| b.serve_at("/org/mpris/MediaPlayer2", player))
                        {
                            Ok(b) => b.build().await.ok(),
                            Err(_) => None,
                        },
                        Err(_) => None,
                    };
                    if let Some(_conn) = conn {
                        std::future::pending::<()>().await;
                    }
                });
            });
        Self { state }
    }

    pub fn update(&self, projection: MprisMetadataProjection) {
        if let Ok(mut guard) = self.state.write() {
            *guard = projection;
        }
    }
}
