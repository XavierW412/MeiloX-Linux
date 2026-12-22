//! Top-level headless business facade orchestrating storage, QuickJS `.meisource` plugins,
//! local library, lyrics, real-time Symphonia+cpal audio playback, and desktop platform projections.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use meilox_audio::{AudioEngine, EqualizerState, PlaybackController, PlaybackEngineState};
use meilox_local::SidecarLyrics;
use meilox_model::{
    AlbumCredit, ArtistCredit, InstalledSourceSummary, LyricsDocument, PlaybackStatus, Track,
};
use meilox_platform::{MprisMetadataProjection, PlatformEnvironment};
use meilox_plugin::{
    InvocationContext, PackageError, PluginVault, RegistryError, RegistryIndex,
    RegistrySourceEntry, RuntimeError, VaultError, download_registry_package, execute_operation,
    fetch_registry_index, install_package_atomically, load_installed_package,
    resolve_package_asset_path,
};
use meilox_storage::{ArtworkStore, StorageError, StorageRepository, default_data_dir};
use serde_json::{Value, json};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("plugin package error: {0}")]
    Plugin(#[from] PackageError),
    #[error("plugin registry error: {0}")]
    Registry(#[from] RegistryError),
    #[error("plugin runtime error: {0}")]
    Runtime(#[from] RuntimeError),
    #[error("secret vault error: {0}")]
    Vault(#[from] VaultError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("provider '{0}' is not installed or enabled")]
    MissingProvider(String),
}

pub struct AppFacade {
    storage: StorageRepository,
    artwork: ArtworkStore,
    vault: PluginVault,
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

    /// Opens an isolated instance (in-memory SQLite + temporary directory) for unit tests.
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
        fs::create_dir_all(data_dir.join("plugins"))?;
        let seed = format!("meilox-linux-vault:{}", data_dir.to_string_lossy());
        let vault = PluginVault::from_seed(seed.as_bytes());
        let snapshot = storage.load_queue_snapshot()?;
        let audio = AudioEngine::spawn();
        audio.set_volume(snapshot.volume);
        let playback = PlaybackController::from_snapshot(snapshot);
        let platform = PlatformEnvironment::detect();
        Ok(Self {
            storage,
            artwork,
            vault,
            playback,
            audio,
            platform,
            data_dir,
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn plugins_dir(&self) -> PathBuf {
        self.data_dir.join("plugins")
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

    pub fn fetch_registry(&self) -> RegistryIndex {
        let _ = &self.data_dir;
        fetch_registry_index()
    }

    /// Inspects, atomically installs into `plugins/`, and registers a local `.meisource` package.
    pub fn inspect_and_register_plugin(
        &self,
        meisource_path: &Path,
    ) -> Result<InstalledSourceSummary, CoreError> {
        let raw_bytes = fs::read(meisource_path)?;
        let (inspected, _) = install_package_atomically(&self.plugins_dir(), &raw_bytes)?;
        let summary = inspected.to_summary(true);
        self.storage.upsert_installed_source(&summary)?;
        Ok(summary)
    }

    /// Downloads, verifies, atomically installs, and registers an official registry package.
    pub fn install_registry_source(
        &self,
        entry: &RegistrySourceEntry,
    ) -> Result<InstalledSourceSummary, CoreError> {
        let (raw_bytes, _) = download_registry_package(entry)?;
        let (inspected, _) = install_package_atomically(&self.plugins_dir(), &raw_bytes)?;
        let summary = inspected.to_summary(true);
        self.storage.upsert_installed_source(&summary)?;
        Ok(summary)
    }

    pub fn toggle_source_enabled(
        &self,
        package_id: &str,
        enabled: bool,
    ) -> Result<Vec<InstalledSourceSummary>, CoreError> {
        let mut sources = self.storage.list_installed_sources()?;
        if let Some(src) = sources.iter_mut().find(|s| s.package_id == package_id) {
            src.enabled = enabled;
            self.storage.upsert_installed_source(src)?;
        }
        Ok(sources)
    }

    pub fn remove_source(
        &self,
        package_id: &str,
    ) -> Result<Vec<InstalledSourceSummary>, CoreError> {
        self.storage.delete_installed_source(package_id)?;
        let dir = self.plugins_dir().join(package_id);
        if dir.is_dir() {
            let _ = fs::remove_dir_all(dir);
        }
        Ok(self.storage.list_installed_sources()?)
    }

    pub fn list_installed_sources(&self) -> Result<Vec<InstalledSourceSummary>, CoreError> {
        Ok(self.storage.list_installed_sources()?)
    }

    /// Searches either the built-in `local` library or an enabled `.meisource` QuickJS plugin.
    pub fn search_source(
        &self,
        provider_id: &str,
        query: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<Track>, CoreError> {
        let q_lower = query.trim().to_ascii_lowercase();
        if q_lower.is_empty() {
            return Ok(Vec::new());
        }
        if provider_id == "local" {
            let tracks = self.storage.list_tracks_by_provider("local")?;
            return Ok(tracks
                .into_iter()
                .filter(|t| {
                    t.title.to_ascii_lowercase().contains(&q_lower)
                        || t.artist_display().to_ascii_lowercase().contains(&q_lower)
                })
                .collect());
        }

        let summary = self
            .storage
            .list_installed_sources()?
            .into_iter()
            .find(|s| s.provider_id == provider_id && s.enabled)
            .ok_or_else(|| CoreError::MissingProvider(provider_id.to_owned()))?;

        let pkg = load_installed_package(&self.plugins_dir(), &summary.package_id)?;
        let ctx = self.load_invocation_context(&summary.package_id, true)?;
        let output = execute_operation(
            &pkg,
            "catalog.search",
            &json!({ "query": query, "type": "track", "offset": offset, "limit": limit }),
            &ctx,
        )?;
        self.persist_updated_storage(&summary.package_id, output.updated_storage.as_ref())?;

        Ok(parse_tracks_from_search_result(provider_id, &output.result))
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

    /// Resolves lyrics independently from cache, local sidecar files, or the owning plugin's `lyrics.get`.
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
        if track.provider_id != "local"
            && let Some(summary) = self
                .storage
                .list_installed_sources()?
                .into_iter()
                .find(|s| s.provider_id == track.provider_id && s.enabled)
            && summary.capabilities.iter().any(|c| c == "lyrics.get")
            && let Ok(pkg) = load_installed_package(&self.plugins_dir(), &summary.package_id)
            && let Ok(ctx) = self.load_invocation_context(&summary.package_id, true)
            && let Ok(out) = execute_operation(
                &pkg,
                "lyrics.get",
                &json!({ "trackId": track.track_id }),
                &ctx,
            )
            && let Some(text) = out.result.get("text").and_then(Value::as_str)
        {
            let trans = out.result.get("translation").and_then(Value::as_str);
            let doc = meilox_lyrics::parse_lrc(text, trans, &summary.name);
            self.storage
                .save_cached_lyrics(&track.provider_id, &track.track_id, &doc)?;
            return Ok(Some(doc));
        }
        Ok(None)
    }

    fn load_invocation_context(
        &self,
        package_id: &str,
        read_only_storage: bool,
    ) -> Result<InvocationContext, CoreError> {
        let config = match self.storage.load_plugin_kv(package_id, "config")? {
            Some(blob) => self.vault.decrypt_map(package_id, "config", &blob)?,
            None => BTreeMap::new(),
        };
        let storage = match self.storage.load_plugin_kv(package_id, "storage")? {
            Some(blob) => self.vault.decrypt_map(package_id, "storage", &blob)?,
            None => BTreeMap::new(),
        };
        Ok(InvocationContext {
            config,
            storage,
            read_only_storage,
            account_user_id: None,
        })
    }

    fn persist_updated_storage(
        &self,
        package_id: &str,
        updated: Option<&BTreeMap<String, String>>,
    ) -> Result<(), CoreError> {
        if let Some(map) = updated {
            let blob = self.vault.encrypt_map(package_id, "storage", map)?;
            self.storage.save_plugin_kv(package_id, "storage", &blob)?;
        }
        Ok(())
    }

    fn load_current_into_engine(&self, start_ms: u64) {
        let Some(track) = self.playback.current_track() else {
            return;
        };
        if let Some(path) = &track.local_path {
            let pb = PathBuf::from(path);
            if pb.is_file() {
                self.audio.load_and_play(pb, start_ms);
                return;
            }
        }
        // Resolve plugin playback (e.g. `asset://tone.wav`) through QuickJS sandbox
        if let Some(resolved_path) = self.resolve_plugin_audio_file(track) {
            self.audio.load_and_play(resolved_path, start_ms);
        }
    }

    fn resolve_plugin_audio_file(&self, track: &Track) -> Option<PathBuf> {
        let summary = self
            .storage
            .list_installed_sources()
            .ok()?
            .into_iter()
            .find(|s| s.provider_id == track.provider_id && s.enabled)?;
        let pkg = load_installed_package(&self.plugins_dir(), &summary.package_id).ok()?;
        let ctx = self
            .load_invocation_context(&summary.package_id, true)
            .ok()?;
        let out = execute_operation(
            &pkg,
            "playback.resolve",
            &json!({ "trackId": track.track_id }),
            &ctx,
        )
        .ok()?;
        let uri = out.result.get("uri").and_then(Value::as_str)?;
        if uri.starts_with("asset://") {
            return resolve_package_asset_path(&self.plugins_dir(), &summary.package_id, uri);
        }
        None
    }
}

fn parse_tracks_from_search_result(provider_id: &str, result: &Value) -> Vec<Track> {
    let Some(items) = result.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let raw_track = if item.get("type").and_then(Value::as_str) == Some("track") {
            item.get("track").unwrap_or(item)
        } else {
            item
        };
        let Some(track_id) = raw_track.get("trackId").and_then(Value::as_str) else {
            continue;
        };
        let Some(title) = raw_track.get("title").and_then(Value::as_str) else {
            continue;
        };
        let artists = raw_track
            .get("artists")
            .and_then(Value::as_array)
            .map_or_default(|arr| {
                arr.iter()
                    .filter_map(|a| {
                        if let Some(name) = a.as_str() {
                            Some(ArtistCredit {
                                name: name.to_owned(),
                                artist_id: None,
                            })
                        } else {
                            let name = a.get("name")?.as_str()?.to_owned();
                            let artist_id =
                                a.get("artistId").and_then(Value::as_str).map(str::to_owned);
                            Some(ArtistCredit { name, artist_id })
                        }
                    })
                    .collect()
            });

        let album = raw_track.get("album").and_then(|alb| {
            if let Some(t) = alb.as_str() {
                Some(AlbumCredit {
                    title: t.to_owned(),
                    album_id: None,
                })
            } else {
                Some(AlbumCredit {
                    title: alb.get("title")?.as_str()?.to_owned(),
                    album_id: alb
                        .get("albumId")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                })
            }
        });

        out.push(Track {
            provider_id: provider_id.to_owned(),
            track_id: track_id.to_owned(),
            title: title.to_owned(),
            artists,
            album,
            duration_ms: raw_track
                .get("durationMs")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            artwork_uri: raw_track
                .get("artworkUrl")
                .and_then(Value::as_str)
                .map(str::to_owned),
            quality_label: Some("PLUGIN".to_owned()),
            explicit: raw_track
                .get("explicit")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            local_path: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn facade_executes_installed_offline_mock_plugin_search_playback_and_lyrics() {
        let dir = tempdir().expect("tempdir");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/plugins/offline-mock.meisource");
        let db_dir = dir.path().join("data");

        let mut facade = AppFacade::open_persistent(Some(db_dir.clone())).expect("open facade");
        let summary = facade
            .inspect_and_register_plugin(&fixture)
            .expect("install mock plugin");
        assert_eq!(summary.provider_id, "org.meilox.mock");

        let results = facade
            .search_source("org.meilox.mock", "Mock Recording", 0, 20)
            .expect("search mock plugin via QuickJS");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].track_id, "demo:offline/中文 1");

        let lyrics = facade
            .resolve_lyrics_for_track(&results[0])
            .expect("resolve plugin lyrics")
            .expect("mock lyrics exist");
        assert_eq!(lyrics.lines[0].text, "Offline SDK fixture");

        facade.play_tracks(results, 0).expect("play plugin track");
        assert_eq!(facade.playback_state().status, PlaybackStatus::Playing);

        drop(facade);
        let reopened = AppFacade::open_persistent(Some(db_dir)).expect("reopen facade");
        assert_eq!(reopened.list_installed_sources().expect("sources").len(), 1);
        assert_eq!(reopened.playback_state().queue.len(), 1);
    }
}
