//! Top-level headless business facade orchestrating storage, plugins, local library,
//! lyrics, real-time Symphonia+cpal audio playback, and desktop platform projections.

use std::path::{Path, PathBuf};

use meilox_audio::{AudioEngine, EqualizerState, PlaybackController, PlaybackEngineState};
use meilox_local::SidecarLyrics;
use meilox_model::{InstalledSourceSummary, LyricsDocument, PlaybackStatus, Track};
use meilox_platform::{MprisMetadataProjection, PlatformEnvironment};
use meilox_plugin::{PackageError, inspect_meisource_file};
use meilox_storage::{ArtworkStore, StorageError, StorageRepository, default_data_dir};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("plugin package error: {0}")]
    Plugin(#[from] PackageError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub struct AppFacade {
    storage: StorageRepository,
    artwork: ArtworkStore,
    playback: PlaybackController,
    audio: AudioEngine,
    platform: PlatformEnvironment,
    data_dir: PathBuf,
}

impl AppFacade {
    /// Opens a persistent desktop instance under `data_dir` (defaults to `~/.local/share/meilox-linux`).
    pub fn open_persistent(data_dir: Option<PathBuf>) -> Result<Self, CoreError> {
        let dir = data_dir.unwrap_or_else(default_data_dir);
        let db_path = dir.join("meilox.sqlite");
        let artwork_dir = dir.join("artwork");
        let storage = StorageRepository::open_file(&db_path)?;
        let artwork = ArtworkStore::open(artwork_dir)?;
        Self::from_parts(storage, artwork, dir)
    }

    /// Opens an isolated instance (in-memory SQLite + temporary artwork directory) for unit tests.
    pub fn open(db_path: Option<&Path>) -> Result<Self, CoreError> {
        let dir = match db_path.and_then(Path::parent) {
            Some(parent) => parent.to_path_buf(),
            None => std::env::temp_dir().join("meilox-linux-ephemeral"),
        };
        let storage = match db_path {
            Some(path) => StorageRepository::open_file(path)?,
            None => StorageRepository::open_in_memory()?,
        };
        let artwork = ArtworkStore::open(dir.join("artwork"))?;
        Self::from_parts(storage, artwork, dir)
    }

    fn from_parts(
        storage: StorageRepository,
        artwork: ArtworkStore,
        data_dir: PathBuf,
    ) -> Result<Self, CoreError> {
        let snapshot = storage.load_queue_snapshot()?;
        let audio = AudioEngine::spawn();
        audio.set_volume(snapshot.volume);
        let playback = PlaybackController::from_snapshot(snapshot);
        let platform = PlatformEnvironment::detect();
        Ok(Self {
            storage,
            artwork,
            playback,
            audio,
            platform,
            data_dir,
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn artwork_store(&self) -> &ArtworkStore {
        &self.artwork
    }

    pub fn platform(&self) -> &PlatformEnvironment {
        &self.platform
    }

    /// Polls live audio engine position/energy & auto-advances queue when a track finishes.
    pub fn poll_playback_state(&mut self) -> PlaybackEngineState {
        if self.playback.state().status == PlaybackStatus::Playing {
            let pos = self.audio.position_ms();
            let energy = self.audio.energy();
            self.playback.sync_live_metrics(pos, energy);
            if self.audio.take_finished_flag() {
                let _ = self.next_track();
            }
        }
        self.playback.state().clone()
    }

    pub fn playback_state(&self) -> &PlaybackEngineState {
        self.playback.state()
    }

    pub fn mpris_projection(&self) -> MprisMetadataProjection {
        let state = self.playback.state();
        match self.playback.current_track() {
            Some(track) => MprisMetadataProjection::from_track(
                track,
                state.status,
                state.position_ms,
                state.volume,
            ),
            None => MprisMetadataProjection::default(),
        }
    }

    pub fn scan_local_folder(&self, folder: &Path) -> Result<Vec<Track>, CoreError> {
        let canonical_folder = folder.to_string_lossy().into_owned();
        self.storage.add_local_folder(&canonical_folder)?;
        let tracks = meilox_local::scan_directory_with_artwork(folder, Some(&self.artwork));
        for track in &tracks {
            self.storage.upsert_track(track)?;
        }
        Ok(tracks)
    }

    pub fn list_local_folders(&self) -> Result<Vec<String>, CoreError> {
        Ok(self.storage.list_local_folders()?)
    }

    pub fn list_local_tracks(&self) -> Result<Vec<Track>, CoreError> {
        Ok(self.storage.list_tracks_by_provider("local")?)
    }

    pub fn inspect_and_register_plugin(
        &self,
        meisource_path: &Path,
    ) -> Result<InstalledSourceSummary, CoreError> {
        let inspected = inspect_meisource_file(meisource_path)?;
        let summary = inspected.to_summary(true);
        self.storage.upsert_installed_source(&summary)?;
        Ok(summary)
    }

    pub fn list_installed_sources(&self) -> Result<Vec<InstalledSourceSummary>, CoreError> {
        Ok(self.storage.list_installed_sources()?)
    }

    pub fn play_tracks(&mut self, tracks: Vec<Track>, start_index: usize) -> Result<(), CoreError> {
        self.playback.set_queue(tracks, start_index);
        self.load_current_into_engine(0);
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn toggle_play_pause(&mut self) -> Result<(), CoreError> {
        let prev_status = self.playback.state().status;
        self.playback.toggle_play_pause();
        match (prev_status, self.playback.state().status) {
            (PlaybackStatus::Playing, PlaybackStatus::Paused) => self.audio.pause(),
            (PlaybackStatus::Paused, PlaybackStatus::Playing) => {
                // If restored from cold snapshot, ensure track is loaded into decoder
                if self.audio.position_ms() == 0 && self.playback.state().position_ms > 0 {
                    self.load_current_into_engine(self.playback.state().position_ms);
                } else {
                    self.audio.resume();
                }
            }
            (PlaybackStatus::Stopped, PlaybackStatus::Playing) => {
                self.load_current_into_engine(0);
            }
            _ => {}
        }
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn play(&mut self) -> Result<(), CoreError> {
        if self.playback.state().status != PlaybackStatus::Playing {
            self.toggle_play_pause()?;
        }
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), CoreError> {
        if self.playback.state().status == PlaybackStatus::Playing {
            self.toggle_play_pause()?;
        }
        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), CoreError> {
        self.audio.stop();
        self.playback.set_status(PlaybackStatus::Stopped);
        self.playback.seek(0);
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn next_track(&mut self) -> Result<(), CoreError> {
        if self.playback.next_track().is_some() {
            self.load_current_into_engine(0);
        } else {
            self.audio.stop();
        }
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn previous_track(&mut self) -> Result<(), CoreError> {
        if self.playback.previous_track().is_some() {
            self.load_current_into_engine(0);
        }
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn seek(&mut self, position_ms: u64) -> Result<(), CoreError> {
        self.playback.seek(position_ms);
        self.audio.seek(self.playback.state().position_ms);
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn set_volume(&mut self, volume: f32) -> Result<(), CoreError> {
        self.playback.set_volume(volume);
        self.audio.set_volume(self.playback.state().volume);
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn toggle_shuffle(&mut self) -> Result<(), CoreError> {
        self.playback.toggle_shuffle();
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn cycle_repeat_mode(&mut self) -> Result<(), CoreError> {
        self.playback.cycle_repeat_mode();
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn set_equalizer(&mut self, eq: EqualizerState) {
        self.playback.set_equalizer(eq);
        self.audio
            .set_equalizer(self.playback.state().equalizer.clone());
    }

    /// Resolves local sidecar or cached lyrics independently of the active browse source.
    pub fn resolve_lyrics_for_track(
        &self,
        track: &Track,
    ) -> Result<Option<LyricsDocument>, CoreError> {
        if let Some(cached) = self
            .storage
            .load_cached_lyrics(&track.provider_id, &track.track_id)?
        {
            return Ok(Some(cached));
        }
        if let Some(local_path) = &track.local_path
            && let Some(sidecar) = meilox_local::find_sidecar_lyrics(Path::new(local_path))
        {
            let doc = match sidecar {
                SidecarLyrics::Lrc(raw) => meilox_lyrics::parse_lrc(&raw, None, "local-sidecar"),
                SidecarLyrics::Ttml(raw) => meilox_lyrics::parse_lrc(&raw, None, "local-ttml"),
            };
            self.storage
                .save_cached_lyrics(&track.provider_id, &track.track_id, &doc)?;
            return Ok(Some(doc));
        }
        Ok(None)
    }

    fn load_current_into_engine(&self, start_ms: u64) {
        if let Some(path) = self
            .playback
            .current_track()
            .and_then(|t| t.local_path.as_ref())
        {
            let pb = PathBuf::from(path);
            if pb.is_file() {
                self.audio.load_and_play(pb, start_ms);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn facade_registers_mock_plugin_and_restores_queue_across_restart() {
        let dir = tempdir().expect("tempdir");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/plugins/offline-mock.meisource");
        let wav_dest = dir.path().join("tone.wav");
        {
            let inspected = inspect_meisource_file(&fixture).expect("inspect fixture");
            std::fs::write(&wav_dest, &inspected.assets["tone.wav"]).expect("write wav");
        }

        let db_dir = dir.path().join("data");
        {
            let mut facade = AppFacade::open_persistent(Some(db_dir.clone())).expect("open facade");
            let summary = facade
                .inspect_and_register_plugin(&fixture)
                .expect("register mock plugin");
            assert_eq!(summary.api_version, 1);

            let scanned = facade.scan_local_folder(dir.path()).expect("scan folder");
            assert_eq!(scanned.len(), 1);
            facade.play_tracks(scanned, 0).expect("play scanned track");
            facade.set_volume(0.65).expect("set volume");
        }

        // Reopen persistent storage and confirm Queue Snapshot v3 + installed sources survived restart
        let reopened = AppFacade::open_persistent(Some(db_dir)).expect("reopen facade");
        assert_eq!(reopened.list_installed_sources().expect("sources").len(), 1);
        assert_eq!(reopened.playback_state().queue.len(), 1);
        assert_eq!(reopened.playback_state().current_index, Some(0));
        assert!((reopened.playback_state().volume - 0.65).abs() < 0.01);
    }
}
