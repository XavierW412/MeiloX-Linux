//! Top-level headless business facade orchestrating storage, plugins, local library,
//! lyrics, audio controller, and desktop platform projections.

use std::path::Path;

use meilox_audio::{PlaybackController, PlaybackEngineState};
use meilox_model::{InstalledSourceSummary, LyricsDocument, Track};
use meilox_platform::PlatformEnvironment;
use meilox_plugin::{PackageError, inspect_meisource_file};
use meilox_storage::{StorageError, StorageRepository};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("plugin package error: {0}")]
    Plugin(#[from] PackageError),
}

pub struct AppFacade {
    storage: StorageRepository,
    playback: PlaybackController,
    platform: PlatformEnvironment,
}

impl AppFacade {
    pub fn open(db_path: Option<&Path>) -> Result<Self, CoreError> {
        let storage = match db_path {
            Some(path) => StorageRepository::open_file(path)?,
            None => StorageRepository::open_in_memory()?,
        };
        let snapshot = storage.load_queue_snapshot()?;
        let playback = PlaybackController::from_snapshot(snapshot);
        let platform = PlatformEnvironment::detect();
        Ok(Self {
            storage,
            playback,
            platform,
        })
    }

    pub fn platform(&self) -> &PlatformEnvironment {
        &self.platform
    }

    pub fn playback_state(&self) -> &PlaybackEngineState {
        self.playback.state()
    }

    pub fn scan_local_folder(&self, folder: &Path) -> Result<Vec<Track>, CoreError> {
        let tracks = meilox_local::scan_directory(folder);
        for track in &tracks {
            self.storage.upsert_track(track)?;
        }
        Ok(tracks)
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
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn toggle_play_pause(&mut self) -> Result<(), CoreError> {
        self.playback.toggle_play_pause();
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn parse_demo_lyrics(&self, yrc: &str, translation_lrc: Option<&str>) -> LyricsDocument {
        meilox_lyrics::parse_yrc(yrc, translation_lrc, "host-lyric-engine")
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn facade_registers_upstream_mock_plugin_and_persists_state() {
        let facade = AppFacade::open(None).expect("open facade");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/plugins/offline-mock.meisource");
        let summary = facade
            .inspect_and_register_plugin(&fixture)
            .expect("register mock plugin");
        assert_eq!(summary.api_version, 1);

        let sources = facade.list_installed_sources().expect("list sources");
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].package_id, summary.package_id);
    }
}
