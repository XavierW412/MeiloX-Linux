//! Top-level headless business facade orchestrating storage, QuickJS `.meisource` plugins,
//! local library, lyrics, real-time Symphonia+cpal audio playback, and desktop platform projections.

pub mod discovery;
pub mod library;
pub mod playback;
pub mod qr_encode;
pub mod qr_login;
pub mod session;
pub mod social;
pub mod web_auth;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use meilox_audio::{AudioEngine, EqualizerState, PlaybackController, PlaybackEngineState};
use meilox_local::SidecarLyrics;
use meilox_model::{
    AlbumCredit, ArtistCredit, EnsureSourceAction, EnsureSourceOutcome, EnsureSourceStatus,
    InstalledSourceSummary, LyricsDocument, PlaybackStatus, SessionStatus, SourceInstallOrigin,
    SourceInstallPreview, Track, VaultKeyMode,
};
use meilox_platform::{MprisMetadataProjection, PlatformEnvironment};
use meilox_plugin::{
    BUILTIN_CONTINUE_EFFECT, CANONICAL_NETEASE_PACKAGE_ID, CANONICAL_NETEASE_PROVIDER_ID,
    ContinuationError, ContinuationStore, HostEffectOutcome, InspectedPackage, InvocationContext,
    InvocationStep, MAX_EFFECT_STEPS, PackageError, PluginErrorEnvelope, PluginManifest,
    PluginVault, RegistryError, RegistryIndex, RegistrySourceEntry, RuntimeError, VaultError,
    build_continuation_parameters, download_registry_package, execute_operation_step,
    fetch_registry_index, fetch_registry_index_strict, inspect_meisource_bytes,
    install_package_atomically, load_installed_package, verify_registry_package_bytes,
};
use meilox_storage::{ArtworkStore, StorageError, StorageRepository, default_data_dir};
use serde_json::{Value, json};
use thiserror::Error;

pub use discovery::{
    parse_account_profile_detail, parse_album_detail, parse_album_page, parse_artist_detail,
    parse_artist_page, parse_daily_recommendations, parse_feed_page, parse_listening_stats_summary,
    parse_plugin_album, parse_plugin_artist, parse_podcast_detail, parse_podcast_home,
    parse_podcast_summary, parse_recent_songs, parse_resolved_link, parse_search_results_page,
};
pub use library::{
    DEFAULT_LIBRARY_PAGE_SIZE, hydrate_slice_via_catalog_tracks, parse_liked_tracks_response,
    parse_playlist_detail, parse_playlist_page, parse_playlist_tracks_fallback,
    parse_plugin_playlist, parse_plugin_track,
};
pub use meilox_model::{
    HydratedTrackSlice, PlaylistDetailSnapshot, PlaylistPage, PlaylistSummary, QrLoginSnapshot,
    QrLoginStage, QrMatrix, TrackPage,
};
pub use playback::{
    PreparedPlaybackKind, PreparedPlaybackLoad, ResolvedPlaybackPayload, choose_preferred_quality,
    resolve_playback_load_lockfree,
};
pub use qr_encode::{QrEncodeError, encode_qr_matrix};
pub use qr_login::{
    PollStepOutcome, QrLoginManager, has_valid_music_u_cookie, poll_backoff_duration,
    validate_netease_qr_url,
};
pub use session::{
    CandidateSessionInput, LEGACY_SESSION_CONFIG_KEYS, SESSION_STORAGE_NAMESPACE,
    StartupRecheckOutcome, parse_account_summary, strip_legacy_session_keys,
    verify_candidate_account_lockfree,
};
pub use social::{
    ScopedFileHandleStore, parse_account_devices, parse_cloud_page, parse_comment_page,
    parse_private_conversations, parse_private_messages, parse_security_summary,
    parse_together_room,
};
pub use web_auth::{
    WebAuthScope, filter_whitelisted_cookies, is_navigation_url_allowed, validate_web_auth_effect,
};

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
    #[error("effect continuation error: {0}")]
    Continuation(#[from] ContinuationError),
    #[error("secret vault error: {0}")]
    Vault(#[from] VaultError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("provider '{0}' is not installed or enabled")]
    MissingProvider(String),
    #[error("multiple enabled packages provide '{0}'; select a specific package instance first")]
    AmbiguousProvider(String),
    #[error("{0}")]
    Playback(String),
}

#[derive(Debug, Clone)]
struct StagedPackage {
    raw_bytes: Vec<u8>,
    origin: SourceInstallOrigin,
    repository: Option<String>,
    sha256: String,
}

/// Lock-free snapshot required to execute a plugin operation outside `AppFacade` mutex.
#[derive(Debug, Clone)]
pub struct PreparedPluginInvocation {
    pub package_id: String,
    pub provider_id: String,
    pub source_revision: u64,
    pub session_epoch: u64,
    pub account_scope: String,
    pub operation: String,
    pub is_read_only: bool,
    pub package: InspectedPackage,
    pub context: InvocationContext,
}

/// Executes a prepared plugin invocation completely outside any `AppFacade` lock.
///
/// Automatically resolves built-in `source.continue` steps (up to `MAX_EFFECT_STEPS`) without
/// resetting the operation's 4-hop HTTP budget; privileged host effects are returned to the caller.
pub fn execute_prepared_invocation(
    prepared: &PreparedPluginInvocation,
    parameters: &Value,
) -> Result<InvocationStep, CoreError> {
    execute_prepared_with_continuation_flag(prepared, parameters, false)
}

/// Resumes a host-verified `$continuation` callback (e.g. after `web.auth`) outside `AppFacade` lock.
pub fn execute_prepared_continuation(
    prepared: &PreparedPluginInvocation,
    parameters: &Value,
) -> Result<InvocationStep, CoreError> {
    execute_prepared_with_continuation_flag(prepared, parameters, true)
}

fn execute_prepared_with_continuation_flag(
    prepared: &PreparedPluginInvocation,
    parameters: &Value,
    initial_allow_continuation: bool,
) -> Result<InvocationStep, CoreError> {
    let mut current_ctx = prepared.context.clone();
    let mut current_params = parameters.clone();
    let mut used_hops = 0usize;
    let mut effect_step = 0usize;
    let mut allow_continuation = initial_allow_continuation;

    loop {
        let step = execute_operation_step(
            &prepared.package,
            &prepared.operation,
            &current_params,
            &current_ctx,
            used_hops,
            allow_continuation,
        )?;
        match step {
            InvocationStep::HostEffect {
                effect,
                updated_storage,
                used_http_hops,
            } if effect.effect_type == BUILTIN_CONTINUE_EFFECT => {
                if effect_step >= MAX_EFFECT_STEPS {
                    return Err(ContinuationError::TooManySteps.into());
                }
                effect_step += 1;
                used_hops = used_http_hops;
                if let Some(next_storage) = updated_storage
                    && !current_ctx.read_only_storage
                {
                    current_ctx.storage = next_storage;
                }
                let synthetic_token = format!("continue-{effect_step}");
                if prepared.operation == "feature.invoke" {
                    let mut top = parameters.as_object().cloned().unwrap_or_default();
                    let inner = top.get("parameters").cloned().unwrap_or_else(|| json!({}));
                    top.insert(
                        "parameters".to_owned(),
                        build_continuation_parameters(
                            &inner,
                            &effect.continuation,
                            &HostEffectOutcome::Ok(json!({})),
                            &synthetic_token,
                        ),
                    );
                    current_params = Value::Object(top);
                } else {
                    current_params = build_continuation_parameters(
                        parameters,
                        &effect.continuation,
                        &HostEffectOutcome::Ok(json!({})),
                        &synthetic_token,
                    );
                }
                allow_continuation = true;
            }
            other => return Ok(other),
        }
    }
}

/// Formats a structured plugin error envelope into a user-facing `CoreError`, distinguishing
/// HTTP transport status codes from JSON business `apiCode` values.
pub fn plugin_error_to_core_error(error: &PluginErrorEnvelope) -> CoreError {
    let base = match error.code {
        meilox_model::SourceErrorCode::AuthRequired
        | meilox_model::SourceErrorCode::AuthExpired => "此音源需要登录或会话已过期，请重新登录",
        meilox_model::SourceErrorCode::VerificationRequired => "音源要求账号安全验证",
        meilox_model::SourceErrorCode::Unavailable => "当前音源无法提供此内容",
        meilox_model::SourceErrorCode::Timeout | meilox_model::SourceErrorCode::Network => {
            "音源网络连接失败，请稍后重试"
        }
        meilox_model::SourceErrorCode::NotFound => "音源未找到对应内容",
        meilox_model::SourceErrorCode::PermissionDenied => "当前音源或操作缺少所需权限",
        meilox_model::SourceErrorCode::Unsupported => "当前音源或 Linux 平台不支持此操作",
        _ => "音源返回错误，请检查音源配置或版本",
    };
    let message = match (error.http_status, error.api_code) {
        (Some(http), Some(api)) => format!("{base}（HTTP {http} / 业务码 {api}）"),
        (None, Some(api)) => format!("{base}（业务码 {api}）"),
        (Some(http), None) if !(200..300).contains(&http) => format!("{base}（HTTP {http}）"),
        _ => base.to_owned(),
    };
    CoreError::Playback(message)
}

/// Parses search track items from a plugin's `catalog.search` result JSON.
pub fn parse_search_tracks(provider_id: &str, result: &Value) -> Vec<Track> {
    parse_tracks_from_search_result(provider_id, result)
}

/// Downloads and validates an official `.meisource` package from `MeiloX-Source-Registry`
/// without holding any `AppFacade` lock.
pub fn fetch_official_source_package(
    package_id: &str,
) -> Result<(RegistrySourceEntry, Vec<u8>), RegistryError> {
    let index = fetch_registry_index_strict()?;
    let entry = index
        .sources
        .into_iter()
        .find(|s| s.package_id == package_id)
        .ok_or_else(|| RegistryError::UntrustedSource(package_id.to_owned()))?;
    let (bytes, _) = download_registry_package(&entry)?;
    Ok((entry, bytes))
}

pub struct AppFacade {
    storage: StorageRepository,
    artwork: ArtworkStore,
    vault: PluginVault,
    legacy_vault: PluginVault,
    vault_mode: VaultKeyMode,
    playback: PlaybackController,
    audio: AudioEngine,
    platform: PlatformEnvironment,
    data_dir: PathBuf,
    audio_loaded: bool,
    last_saved_position_ms: u64,
    state_seq: u64,
    playback_request_id: u64,
    queue_revision: u64,
    preferred_quality: Option<String>,
    active_package_by_provider: BTreeMap<String, String>,
    staged_packages: BTreeMap<String, StagedPackage>,
    continuation_store: ContinuationStore,
    forced_logged_out_packages: BTreeSet<String>,
    qr_login: QrLoginManager,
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
        let legacy_vault = PluginVault::from_seed(seed.as_bytes());
        let (vault, vault_mode) = match PluginVault::open(&data_dir.join("vault.key")) {
            Ok(v) => (v, VaultKeyMode::PrivateKeyFile),
            Err(_) => (PluginVault::ephemeral(), VaultKeyMode::EphemeralSessionOnly),
        };
        let snapshot = storage.load_queue_snapshot()?;
        let audio = AudioEngine::spawn_with_silent_driver(cfg!(test));
        audio.set_volume(snapshot.volume);
        let playback = PlaybackController::from_snapshot(snapshot);
        let platform = PlatformEnvironment::detect();
        Ok(Self {
            storage,
            artwork,
            vault,
            legacy_vault,
            vault_mode,
            playback,
            audio,
            platform,
            data_dir,
            audio_loaded: false,
            last_saved_position_ms: 0,
            state_seq: 1,
            playback_request_id: 0,
            queue_revision: 1,
            preferred_quality: None,
            active_package_by_provider: BTreeMap::new(),
            staged_packages: BTreeMap::new(),
            continuation_store: ContinuationStore::default(),
            forced_logged_out_packages: BTreeSet::new(),
            qr_login: QrLoginManager::default(),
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

    /// Polls live audio engine position/energy & prepares lock-free next-track loading on EOF.
    pub fn poll_playback_state_async(
        &mut self,
    ) -> (PlaybackEngineState, Option<PreparedPlaybackLoad>) {
        let mut pending_load = None;
        if self.playback.state().status == PlaybackStatus::Playing {
            let pos = self.audio.position_ms();
            let energy = self.audio.energy();
            self.playback.sync_live_metrics(pos, energy);
            if self.audio.take_finished_flag() {
                if self.playback.advance_after_finished().is_some() {
                    if let Ok(load) = self.prepare_current_playback_load(0) {
                        pending_load = load;
                    }
                } else {
                    self.bump_playback_request();
                    self.audio.stop();
                    self.audio_loaded = false;
                }
                let _ = self
                    .storage
                    .save_queue_snapshot(&self.playback.to_snapshot());
            } else if pos.abs_diff(self.last_saved_position_ms) >= 5_000 {
                let _ = self
                    .storage
                    .save_queue_snapshot(&self.playback.to_snapshot());
                self.last_saved_position_ms = pos;
            }
        }
        (self.playback.state().clone(), pending_load)
    }

    /// Polls live audio engine position/energy & auto-advances queue synchronously (for tests/headless use).
    pub fn poll_playback_state(&mut self) -> PlaybackEngineState {
        let (state, pending) = self.poll_playback_state_async();
        if let Some(load) = pending {
            let resolved = resolve_playback_load_lockfree(&load);
            let _ = self.commit_resolved_playback(&load, resolved);
            return self.playback.state().clone();
        }
        state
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
        // 支持用户直接输入 ~/音乐，并统一使用绝对路径作为本地曲目标识。
        let expanded = if let Ok(relative) = folder.strip_prefix("~") {
            let home = std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::NotFound, "用户目录不可用")
                })?;
            PathBuf::from(home).join(relative)
        } else {
            folder.to_path_buf()
        };
        let folder = expanded.canonicalize()?;
        if !folder.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "请选择有效的音乐目录",
            )
            .into());
        }
        let canonical_folder = folder.to_string_lossy().into_owned();
        let tracks = meilox_local::scan_directory_with_artwork(&folder, Some(&self.artwork));
        self.storage.add_local_folder(&canonical_folder)?;
        for track in &tracks {
            self.storage.upsert_track(track)?;
        }
        self.list_local_tracks()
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
        self.install_verified_bytes(&raw_bytes, SourceInstallOrigin::LocalFile, None)
    }

    /// Previews a local `.meisource` file (including permissions & upgrade diff) and stages it in memory.
    pub fn preview_meisource_file(
        &mut self,
        meisource_path: &Path,
    ) -> Result<SourceInstallPreview, CoreError> {
        let raw_bytes = fs::read(meisource_path)?;
        self.stage_and_preview_bytes(raw_bytes, SourceInstallOrigin::LocalFile, None)
    }

    /// Downloads, verifies, atomically installs, and registers an official registry package.
    pub fn install_registry_source(
        &self,
        entry: &RegistrySourceEntry,
    ) -> Result<InstalledSourceSummary, CoreError> {
        let (raw_bytes, _) = download_registry_package(entry)?;
        self.install_verified_bytes(
            &raw_bytes,
            SourceInstallOrigin::OfficialRegistry,
            Some(entry.repository.clone()),
        )
    }

    /// Stages candidate package bytes in memory and computes permission differences against any installed copy.
    pub fn stage_and_preview_bytes(
        &mut self,
        raw_bytes: Vec<u8>,
        origin: SourceInstallOrigin,
        repository: Option<String>,
    ) -> Result<SourceInstallPreview, CoreError> {
        let inspected = inspect_meisource_bytes(&raw_bytes)?;
        let existing = self
            .storage
            .list_installed_sources()?
            .into_iter()
            .find(|s| s.package_id == inspected.manifest.id);
        let prev_perms = existing
            .as_ref()
            .map(InstalledSourceSummary::permissions_snapshot);
        let next_perms = inspected.manifest.permissions_snapshot();
        let diff = PluginManifest::diff_permissions(prev_perms.as_ref(), &next_perms);
        let already_installed_same_hash = existing
            .as_ref()
            .is_some_and(|s| s.sha256 == inspected.sha256);
        let requires_permission_approval = existing.is_none() || diff.has_expansion();

        let preview = SourceInstallPreview {
            package_id: inspected.manifest.id.clone(),
            provider_id: inspected.manifest.effective_provider_id().to_owned(),
            name: inspected.manifest.name.clone(),
            author: inspected.manifest.author.clone(),
            version: inspected.manifest.version.clone(),
            api_version: inspected.manifest.api_version,
            sha256: inspected.sha256.clone(),
            origin,
            repository: repository.clone(),
            permissions: next_perms,
            existing_version: existing.as_ref().map(|s| s.version.clone()),
            existing_sha256: existing.as_ref().map(|s| s.sha256.clone()),
            permission_diff: diff,
            requires_permission_approval,
            already_installed_same_hash,
        };

        self.staged_packages.insert(
            inspected.manifest.id,
            StagedPackage {
                raw_bytes,
                origin,
                repository,
                sha256: inspected.sha256,
            },
        );
        Ok(preview)
    }

    /// Commits a previously staged package whose SHA-256 matches user approval.
    pub fn commit_staged_package(
        &mut self,
        package_id: &str,
        expected_sha256: &str,
    ) -> Result<InstalledSourceSummary, CoreError> {
        let staged = self
            .staged_packages
            .get(package_id)
            .cloned()
            .ok_or_else(|| CoreError::Playback("待安装音源已过期，请重新获取".into()))?;
        if staged.sha256 != expected_sha256 {
            return Err(CoreError::Playback(
                "音源摘要与已确认版本不一致，已中止安装".into(),
            ));
        }
        let summary =
            self.install_verified_bytes(&staged.raw_bytes, staged.origin, staged.repository)?;
        self.staged_packages.remove(package_id);
        Ok(summary)
    }

    /// Fast lock-scoped check before network download in `ensure_official_source`:
    /// returns `Some(outcome)` if the package is already ready, disabled, corrupted on disk,
    /// or can be committed immediately from a matching staged package.
    pub fn check_or_commit_official_source(
        &mut self,
        package_id: &str,
        provider_id: &str,
        approve_sha256: Option<&str>,
    ) -> Result<Option<EnsureSourceOutcome>, CoreError> {
        if let Some(sha) = approve_sha256
            && self
                .staged_packages
                .get(package_id)
                .is_some_and(|staged| staged.sha256 == sha)
        {
            let installed = self.commit_staged_package(package_id, sha)?;
            let sources = self.storage.list_installed_sources()?;
            return Ok(Some(EnsureSourceOutcome {
                status: EnsureSourceStatus::Ready,
                package_id: installed.package_id.clone(),
                provider_id: installed.provider_id.clone(),
                installed: Some(installed),
                preview: None,
                message: "已验证官方音源并完成安装".to_owned(),
                available_actions: Vec::new(),
                installed_sources: sources,
            }));
        }

        let sources = self.storage.list_installed_sources()?;
        let Some(existing) = sources.iter().find(|s| s.package_id == package_id).cloned() else {
            return Ok(None);
        };

        // 如果允许强制重装或已安装但磁盘损坏，返回明确恢复动作。
        if load_installed_package(&self.plugins_dir(), &existing.package_id).is_err() {
            return Ok(Some(EnsureSourceOutcome {
                status: EnsureSourceStatus::CorruptPackage,
                package_id: existing.package_id,
                provider_id: existing.provider_id,
                installed: None,
                preview: None,
                message: "本地已安装的音源包文件损坏或缺失，可重试下载官方包、从本地导入或继续使用本地音乐".to_owned(),
                available_actions: vec![
                    EnsureSourceAction::Retry,
                    EnsureSourceAction::ImportOfflineFile,
                    EnsureSourceAction::ContinueLocal,
                ],
                installed_sources: sources,
            }));
        }

        if !existing.enabled {
            return Ok(Some(EnsureSourceOutcome {
                status: EnsureSourceStatus::Disabled,
                package_id: existing.package_id.clone(),
                provider_id: existing.provider_id.clone(),
                installed: Some(existing),
                preview: None,
                message: "网易云官方音源当前已停用，重新启用后即可登录，或继续使用本地音乐"
                    .to_owned(),
                available_actions: vec![
                    EnsureSourceAction::Enable,
                    EnsureSourceAction::ContinueLocal,
                ],
                installed_sources: sources,
            }));
        }

        Ok(Some(EnsureSourceOutcome {
            status: EnsureSourceStatus::Ready,
            package_id: existing.package_id.clone(),
            provider_id: if existing.provider_id.is_empty() {
                provider_id.to_owned()
            } else {
                existing.provider_id.clone()
            },
            installed: Some(existing),
            preview: None,
            message: "官方音源已就绪".to_owned(),
            available_actions: Vec::new(),
            installed_sources: sources,
        }))
    }

    /// Evaluates the outcome of an official registry download (outside lock) and either
    /// surfaces permission approval, commits approved bytes, or returns a deterministic recovery state.
    pub fn evaluate_official_download(
        &mut self,
        package_id: &str,
        provider_id: &str,
        download: Result<(RegistrySourceEntry, Vec<u8>), RegistryError>,
        approve_sha256: Option<&str>,
    ) -> Result<EnsureSourceOutcome, CoreError> {
        let sources = self.storage.list_installed_sources()?;
        let (entry, raw_bytes) = match download {
            Ok(pair) => pair,
            Err(err) => {
                return Ok(map_download_error_outcome(
                    package_id,
                    provider_id,
                    &err,
                    sources,
                ));
            }
        };

        if let Err(err) = verify_registry_package_bytes(&entry, &raw_bytes) {
            return Ok(corrupt_package_outcome(
                package_id,
                provider_id,
                format!(
                    "音源包完整性或身份核验未通过（{err}）。已阻止安装，可重试、导入本地包或继续使用本地音乐"
                ),
                sources,
            ));
        }

        let preview = match self.stage_and_preview_bytes(
            raw_bytes,
            SourceInstallOrigin::OfficialRegistry,
            Some(entry.repository.clone()),
        ) {
            Ok(p) => p,
            Err(err) => {
                return Ok(corrupt_package_outcome(
                    package_id,
                    provider_id,
                    format!("音源包清单解析失败：{err}"),
                    sources,
                ));
            }
        };

        if approve_sha256 == Some(preview.sha256.as_str())
            || (!preview.requires_permission_approval && !preview.already_installed_same_hash)
        {
            let installed = self.commit_staged_package(&preview.package_id, &preview.sha256)?;
            let updated_sources = self.storage.list_installed_sources()?;
            return Ok(EnsureSourceOutcome {
                status: EnsureSourceStatus::Ready,
                package_id: installed.package_id.clone(),
                provider_id: installed.provider_id.clone(),
                installed: Some(installed),
                preview: None,
                message: "已验证官方音源并完成安装".to_owned(),
                available_actions: Vec::new(),
                installed_sources: updated_sources,
            });
        }

        let approval_message = if preview.existing_version.is_some() {
            format!(
                "检测到 {} v{} 存在权限变化，请核对来源、SHA-256 摘要与新增权限后确认更新",
                preview.name, preview.version
            )
        } else {
            format!(
                "已从官方仓库核验 {} v{}，请确认来源、摘要与权限后安装",
                preview.name, preview.version
            )
        };
        Ok(EnsureSourceOutcome {
            status: EnsureSourceStatus::NeedsApproval,
            package_id: preview.package_id.clone(),
            provider_id: preview.provider_id.clone(),
            installed: None,
            preview: Some(preview),
            message: approval_message,
            available_actions: vec![
                EnsureSourceAction::ApproveAndInstall,
                EnsureSourceAction::ImportOfflineFile,
                EnsureSourceAction::ContinueLocal,
            ],
            installed_sources: sources,
        })
    }

    fn install_verified_bytes(
        &self,
        raw_bytes: &[u8],
        origin: SourceInstallOrigin,
        repository: Option<String>,
    ) -> Result<InstalledSourceSummary, CoreError> {
        let existing = self.storage.list_installed_sources()?;
        let preview_inspected = inspect_meisource_bytes(raw_bytes)?;
        let prev = existing
            .into_iter()
            .find(|s| s.package_id == preview_inspected.manifest.id);

        // 相同哈希重复安装且磁盘包完好时保持幂等，不破坏启用状态与修订号。
        if let Some(prev_summary) = &prev
            && prev_summary.sha256 == preview_inspected.sha256
            && load_installed_package(&self.plugins_dir(), &prev_summary.package_id).is_ok()
        {
            let mut updated = prev_summary.clone();
            if !updated.enabled {
                updated.enabled = true;
                updated.source_revision = updated.source_revision.saturating_add(1).max(1);
                self.storage.upsert_installed_source(&updated)?;
            }
            return Ok(updated);
        }

        let (inspected, _) = install_package_atomically(&self.plugins_dir(), raw_bytes)?;
        let next_revision = prev
            .as_ref()
            .map_or(1, |s| s.source_revision.saturating_add(1).max(1));
        let summary = inspected.to_summary_with_meta(true, next_revision, origin, repository);
        self.storage.upsert_installed_source(&summary)?;
        Ok(summary)
    }

    /// Explicitly selects which installed package instance serves a given `provider_id`.
    pub fn select_source_instance(
        &mut self,
        provider_id: &str,
        package_id: &str,
    ) -> Result<InstalledSourceSummary, CoreError> {
        let summary = self.require_installed_source(package_id)?;
        if summary.provider_id != provider_id || !summary.enabled {
            return Err(CoreError::MissingProvider(provider_id.to_owned()));
        }
        self.active_package_by_provider
            .insert(provider_id.to_owned(), package_id.to_owned());
        Ok(summary)
    }

    /// Resolves the active enabled package instance for `provider_id` without silent multi-instance ambiguity.
    pub fn resolve_enabled_source(
        &self,
        provider_id: &str,
    ) -> Result<InstalledSourceSummary, CoreError> {
        let enabled: Vec<InstalledSourceSummary> = self
            .storage
            .list_installed_sources()?
            .into_iter()
            .filter(|s| s.provider_id == provider_id && s.enabled)
            .collect();
        match enabled.len() {
            0 => Err(CoreError::MissingProvider(provider_id.to_owned())),
            1 => Ok(enabled.into_iter().next().expect("single source")),
            _ => {
                if let Some(selected_pkg) = self.active_package_by_provider.get(provider_id)
                    && let Some(found) = enabled.iter().find(|s| &s.package_id == selected_pkg)
                {
                    return Ok(found.clone());
                }
                if provider_id == CANONICAL_NETEASE_PROVIDER_ID
                    && let Some(canonical) = enabled
                        .iter()
                        .find(|s| s.package_id == CANONICAL_NETEASE_PACKAGE_ID)
                {
                    return Ok(canonical.clone());
                }
                Err(CoreError::AmbiguousProvider(provider_id.to_owned()))
            }
        }
    }

    pub fn toggle_source_enabled(
        &mut self,
        package_id: &str,
        enabled: bool,
    ) -> Result<Vec<InstalledSourceSummary>, CoreError> {
        let mut sources = self.storage.list_installed_sources()?;
        if let Some(src) = sources.iter_mut().find(|s| s.package_id == package_id)
            && src.enabled != enabled
        {
            src.enabled = enabled;
            src.source_revision = src.source_revision.saturating_add(1).max(1);
            self.storage.upsert_installed_source(src)?;
            if !enabled {
                self.bump_playback_request();
                let _ = self.qr_login.cancel_active("音源已停用，扫码登录已取消");
                self.continuation_store.invalidate_for_package(package_id);
            }
        }
        Ok(sources)
    }

    pub fn remove_source(
        &mut self,
        package_id: &str,
    ) -> Result<Vec<InstalledSourceSummary>, CoreError> {
        self.require_installed_source(package_id)?;
        self.bump_playback_request();
        let _ = self.qr_login.cancel_active("音源已移除，扫码登录已取消");
        self.continuation_store.invalidate_for_package(package_id);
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

    /// Captures a short-lock snapshot so plugin QuickJS/HTTPS execution can run without holding `AppFacade`.
    pub fn prepare_plugin_invocation(
        &self,
        provider_id: &str,
        operation: &str,
        feature_action: Option<(&str, &str)>,
    ) -> Result<PreparedPluginInvocation, CoreError> {
        let summary = self.resolve_enabled_source(provider_id)?;
        let package = load_installed_package(&self.plugins_dir(), &summary.package_id)?;
        let is_read_only = match (operation, feature_action) {
            ("feature.invoke", Some((feature, action))) => {
                package.manifest.is_feature_read_only(feature, action)
            }
            _ => package.manifest.is_read_only(operation),
        };
        let session = self.account_session(&summary.package_id)?;
        let context = self.load_invocation_context(&summary.package_id, is_read_only)?;
        Ok(PreparedPluginInvocation {
            package_id: summary.package_id,
            provider_id: summary.provider_id,
            source_revision: summary.source_revision,
            session_epoch: session.session_epoch,
            account_scope: session.account_scope(),
            operation: operation.to_owned(),
            is_read_only,
            package,
            context,
        })
    }

    /// Commits updated plugin storage only if the package is still installed, enabled,
    /// and matches both `source_revision` and `session_epoch` captured when the invocation started.
    pub fn commit_plugin_invocation_storage(
        &self,
        prepared: &PreparedPluginInvocation,
        updated_storage: Option<&BTreeMap<String, String>>,
    ) -> Result<bool, CoreError> {
        let Some(storage_map) = updated_storage else {
            return Ok(true);
        };
        if prepared.is_read_only {
            return Ok(false);
        }
        let current = self.storage.list_installed_sources()?;
        let valid_source = current.iter().any(|src| {
            src.package_id == prepared.package_id
                && src.enabled
                && src.source_revision == prepared.source_revision
        });
        if !valid_source {
            return Ok(false);
        }
        let session = self.account_session(&prepared.package_id)?;
        if session.session_epoch != prepared.session_epoch
            || session.account_scope() != prepared.account_scope
        {
            return Ok(false);
        }
        if session.status == SessionStatus::Authenticated {
            let blob = self.vault.encrypt_scoped_map(
                &prepared.package_id,
                SESSION_STORAGE_NAMESPACE,
                &prepared.account_scope,
                storage_map,
            )?;
            self.storage
                .save_plugin_kv(&prepared.package_id, SESSION_STORAGE_NAMESPACE, &blob)?;
        } else {
            // 游客态仅持久化非凭据协议字段，不覆写已验证账号作用域。
            self.persist_updated_storage(&prepared.package_id, Some(storage_map))?;
        }
        Ok(true)
    }

    /// Invokes a declared `feature.invoke` action on an enabled provider source.
    pub fn invoke_feature(
        &self,
        provider_id: &str,
        feature: &str,
        action: &str,
        parameters: &Value,
    ) -> Result<InvocationStep, CoreError> {
        let prepared =
            self.prepare_plugin_invocation(provider_id, "feature.invoke", Some((feature, action)))?;
        let step = execute_prepared_invocation(
            &prepared,
            &json!({
                "feature": feature,
                "action": action,
                "parameters": parameters,
            }),
        )?;
        let updated_storage = match &step {
            InvocationStep::Completed {
                updated_storage, ..
            }
            | InvocationStep::HostEffect {
                updated_storage, ..
            }
            | InvocationStep::PluginError {
                updated_storage, ..
            } => updated_storage.as_ref(),
        };
        self.commit_plugin_invocation_storage(&prepared, updated_storage)?;
        Ok(step)
    }

    /// Searches either the built-in `local` library or an enabled `.meisource` QuickJS plugin.
    pub fn search_source(
        &self,
        provider_id: &str,
        query: &str,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<Track>, CoreError> {
        let q_lower = query.trim().to_lowercase();
        if q_lower.is_empty() {
            return Ok(Vec::new());
        }
        if provider_id == "local" {
            let tracks = self.storage.list_tracks_by_provider("local")?;
            return Ok(tracks
                .into_iter()
                .filter(|t| {
                    t.title.to_lowercase().contains(&q_lower)
                        || t.artist_display().to_lowercase().contains(&q_lower)
                        || t.album
                            .as_ref()
                            .is_some_and(|album| album.title.to_lowercase().contains(&q_lower))
                })
                .skip(offset as usize)
                .take(limit as usize)
                .collect());
        }

        let prepared = self.prepare_plugin_invocation(provider_id, "catalog.search", None)?;
        let step = execute_prepared_invocation(
            &prepared,
            &json!({ "query": query, "type": "track", "offset": offset, "limit": limit }),
        )?;
        match step {
            InvocationStep::Completed {
                result,
                updated_storage,
                ..
            } => {
                self.commit_plugin_invocation_storage(&prepared, updated_storage.as_ref())?;
                Ok(parse_tracks_from_search_result(provider_id, &result))
            }
            InvocationStep::PluginError {
                error,
                updated_storage,
                ..
            } => {
                self.commit_plugin_invocation_storage(&prepared, updated_storage.as_ref())?;
                Err(plugin_error_to_core_error(&error))
            }
            InvocationStep::HostEffect { .. } => {
                Err(CoreError::Playback("搜索操作返回了未支持的宿主效果".into()))
            }
        }
    }

    pub fn play_tracks(&mut self, tracks: Vec<Track>, start_index: usize) -> Result<(), CoreError> {
        self.playback.set_queue(tracks, start_index);
        let result = self.load_current_into_engine(0);
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        result
    }

    pub fn toggle_play_pause(&mut self) -> Result<(), CoreError> {
        let prev_status = self.playback.state().status;
        self.playback.toggle_play_pause();
        let result = match (prev_status, self.playback.state().status) {
            (PlaybackStatus::Playing, PlaybackStatus::Paused) => {
                self.playback
                    .sync_live_metrics(self.audio.position_ms(), 0.0);
                self.audio.pause();
                Ok(())
            }
            (_, PlaybackStatus::Playing) => {
                if self.audio_loaded && prev_status == PlaybackStatus::Paused {
                    self.audio.resume();
                    Ok(())
                } else {
                    self.load_current_into_engine(self.playback.state().position_ms)
                }
            }
            _ => Ok(()),
        };
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        result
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
        self.bump_playback_request();
        self.audio.stop();
        self.audio_loaded = false;
        self.playback.set_status(PlaybackStatus::Stopped);
        self.playback.seek(0);
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn next_track(&mut self) -> Result<(), CoreError> {
        let result = if self.playback.next_track().is_some() {
            self.load_current_into_engine(0)
        } else {
            self.audio.stop();
            self.audio_loaded = false;
            Ok(())
        };
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        result
    }

    pub fn previous_track(&mut self) -> Result<(), CoreError> {
        let result = if self.playback.previous_track().is_some() {
            self.load_current_into_engine(0)
        } else {
            Ok(())
        };
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        result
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

    /// Fast short-lock lookup for cached or local sidecar lyrics, plus optional plugin `lyrics.get` snapshot.
    pub fn prepare_lyrics_lookup(
        &self,
        track: &Track,
    ) -> Result<(Option<LyricsDocument>, Option<PreparedPluginInvocation>), CoreError> {
        if let Some(cached) = self
            .storage
            .load_cached_lyrics(&track.provider_id, &track.track_id)?
            && !cached.lines.is_empty()
        {
            return Ok((Some(cached), None));
        }
        if let Some(local_path) = &track.local_path
            && let Some(sidecar) = meilox_local::find_sidecar_lyrics(Path::new(local_path))
        {
            let doc = match sidecar {
                SidecarLyrics::Lrc(raw) => meilox_lyrics::parse_auto(&raw, None, "local-sidecar"),
                SidecarLyrics::Ttml(raw) => meilox_lyrics::parse_ttml(&raw, "local-ttml"),
            };
            if !doc.lines.is_empty() {
                self.storage
                    .save_cached_lyrics(&track.provider_id, &track.track_id, &doc)?;
            }
            return Ok((Some(doc), None));
        }
        let plugin_inv = if track.provider_id != "local"
            && let Ok(summary) = self.resolve_enabled_source(&track.provider_id)
            && summary.capabilities.iter().any(|c| c == "lyrics.get")
        {
            self.prepare_plugin_invocation(&track.provider_id, "lyrics.get", None)
                .ok()
        } else {
            None
        };
        Ok((None, plugin_inv))
    }

    pub fn save_cached_lyrics_if_non_empty(
        &self,
        track: &Track,
        doc: &LyricsDocument,
    ) -> Result<(), CoreError> {
        if !doc.lines.is_empty() {
            self.storage
                .save_cached_lyrics(&track.provider_id, &track.track_id, doc)?;
        }
        Ok(())
    }

    /// Resolves lyrics from cache, local sidecar, plugin `lyrics.get`, or independent online providers.
    pub fn resolve_lyrics_for_track(
        &self,
        track: &Track,
    ) -> Result<Option<LyricsDocument>, CoreError> {
        let (local_hit, plugin_inv) = self.prepare_lyrics_lookup(track)?;
        if let Some(doc) = local_hit {
            return Ok(Some(doc));
        }
        let Some((doc, updated_storage)) =
            resolve_online_lyrics_lockfree(track, plugin_inv.as_ref())
        else {
            return Ok(None);
        };
        if let Some(inv) = plugin_inv.as_ref() {
            let _ = self.commit_plugin_invocation_storage(inv, updated_storage.as_ref());
        }
        self.save_cached_lyrics_if_non_empty(track, &doc)?;
        Ok(Some(doc))
    }

    pub(crate) fn load_plugin_map_raw(
        &self,
        package_id: &str,
        namespace: &str,
    ) -> Result<BTreeMap<String, String>, CoreError> {
        let Some(blob) = self.storage.load_plugin_kv(package_id, namespace)? else {
            return Ok(BTreeMap::new());
        };
        if let Ok(map) = self.vault.decrypt_map(package_id, namespace, &blob) {
            return Ok(map);
        }
        let map = self
            .legacy_vault
            .decrypt_map(package_id, namespace, &blob)?;
        let updated = self.vault.encrypt_map(package_id, namespace, &map)?;
        self.storage
            .save_plugin_kv(package_id, namespace, &updated)?;
        Ok(map)
    }

    fn load_plugin_map(
        &self,
        package_id: &str,
        namespace: &str,
    ) -> Result<BTreeMap<String, String>, CoreError> {
        self.load_plugin_map_raw(package_id, namespace)
    }

    pub fn plugin_config_fields(
        &self,
        package_id: &str,
    ) -> Result<Vec<meilox_plugin::PluginConfigField>, CoreError> {
        self.require_installed_source(package_id)?;
        Ok(load_installed_package(&self.plugins_dir(), package_id)?
            .manifest
            .config)
    }

    pub fn update_plugin_config(
        &self,
        package_id: &str,
        changes: BTreeMap<String, String>,
    ) -> Result<(), CoreError> {
        let fields = self.plugin_config_fields(package_id)?;
        let mut config = self.load_plugin_map(package_id, "config")?;
        for (key, value) in changes {
            if !fields.iter().any(|field| field.key == key) {
                return Err(CoreError::Playback("未知音源配置项".into()));
            }
            if value.is_empty() {
                config.remove(&key);
            } else {
                config.insert(key, value);
            }
        }
        let blob = self.vault.encrypt_map(package_id, "config", &config)?;
        self.storage.save_plugin_kv(package_id, "config", &blob)?;
        Ok(())
    }

    fn require_installed_source(
        &self,
        package_id: &str,
    ) -> Result<InstalledSourceSummary, CoreError> {
        self.storage
            .list_installed_sources()?
            .into_iter()
            .find(|source| source.package_id == package_id)
            .ok_or_else(|| CoreError::MissingProvider(package_id.to_owned()))
    }

    fn load_invocation_context(
        &self,
        package_id: &str,
        read_only_storage: bool,
    ) -> Result<InvocationContext, CoreError> {
        let raw_config = self
            .load_plugin_map_raw(package_id, "config")
            .unwrap_or_default();
        // 常规调用绝不将旧 config 中的会话字段直接注入插件，必须经 A10 候选核验迁移。
        let config = strip_legacy_session_keys(&raw_config);
        let session = self.account_session(package_id)?;

        if session.status == SessionStatus::Authenticated
            && let Some(account) = &session.account
        {
            let scope = format!("acct:{}", account.account_id);
            let storage = match self
                .storage
                .load_plugin_kv(package_id, SESSION_STORAGE_NAMESPACE)?
            {
                Some(blob) => self.vault.decrypt_scoped_map(
                    package_id,
                    SESSION_STORAGE_NAMESPACE,
                    &scope,
                    &blob,
                )?,
                None => BTreeMap::new(),
            };
            return Ok(InvocationContext {
                config,
                storage,
                read_only_storage,
                account_user_id: Some(account.account_id.clone()),
            });
        }

        let guest_storage = self
            .load_plugin_map_raw(package_id, "storage")
            .unwrap_or_default();
        let guest_storage = strip_legacy_session_keys(&guest_storage);
        Ok(InvocationContext {
            config,
            storage: guest_storage,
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

    fn load_current_into_engine(&mut self, start_ms: u64) -> Result<(), CoreError> {
        let Some(load) = self.prepare_current_playback_load(start_ms)? else {
            return Ok(());
        };
        let resolved = resolve_playback_load_lockfree(&load);
        let _ = self.commit_resolved_playback(&load, resolved)?;
        Ok(())
    }
}

/// Fetches and parses online lyrics completely outside `AppFacade` mutex.
/// Tries plugin `lyrics.get` when declared, and falls back to independent NetEase YRC/LRC retrieval.
pub fn resolve_online_lyrics_lockfree(
    track: &Track,
    plugin_inv: Option<&PreparedPluginInvocation>,
) -> Option<(LyricsDocument, Option<BTreeMap<String, String>>)> {
    if let Some(inv) = plugin_inv
        && let Ok(InvocationStep::Completed {
            result,
            updated_storage,
            ..
        }) = execute_prepared_invocation(inv, &json!({ "trackId": track.track_id }))
        && let Some(text) = result.get("text").and_then(Value::as_str)
    {
        let trans = result.get("translation").and_then(Value::as_str);
        let doc = meilox_lyrics::parse_auto(text, trans, &inv.package.manifest.name);
        if !doc.lines.is_empty() {
            return Some((doc, updated_storage));
        }
    }

    if track.provider_id == CANONICAL_NETEASE_PROVIDER_ID
        && let Ok(Some(raw)) = meilox_plugin::fetch_netease_lyrics_raw(&track.track_id)
        && let Some(doc) = meilox_lyrics::parse_netease_lyrics(
            raw.yrc.as_deref(),
            raw.lrc.as_deref(),
            raw.translation.as_deref(),
            raw.romanization.as_deref(),
        )
    {
        return Some((doc, None));
    }

    None
}

fn corrupt_package_outcome(
    package_id: &str,
    provider_id: &str,
    message: String,
    installed_sources: Vec<InstalledSourceSummary>,
) -> EnsureSourceOutcome {
    EnsureSourceOutcome {
        status: EnsureSourceStatus::CorruptPackage,
        package_id: package_id.to_owned(),
        provider_id: provider_id.to_owned(),
        installed: None,
        preview: None,
        message,
        available_actions: vec![
            EnsureSourceAction::Retry,
            EnsureSourceAction::ImportOfflineFile,
            EnsureSourceAction::ContinueLocal,
        ],
        installed_sources,
    }
}

fn map_download_error_outcome(
    package_id: &str,
    provider_id: &str,
    err: &RegistryError,
    installed_sources: Vec<InstalledSourceSummary>,
) -> EnsureSourceOutcome {
    match err {
        RegistryError::Network(reason) => EnsureSourceOutcome {
            status: EnsureSourceStatus::Offline,
            package_id: package_id.to_owned(),
            provider_id: provider_id.to_owned(),
            installed: None,
            preview: None,
            message: format!(
                "当前无法连接官方音源仓库（{reason}）。请重试、从本地导入 .meisource 文件，或继续使用本地音乐"
            ),
            available_actions: vec![
                EnsureSourceAction::Retry,
                EnsureSourceAction::ImportOfflineFile,
                EnsureSourceAction::ContinueLocal,
            ],
            installed_sources,
        },
        RegistryError::Package(_)
        | RegistryError::DigestMismatch { .. }
        | RegistryError::Json(_)
        | RegistryError::UntrustedSource(_) => corrupt_package_outcome(
            package_id,
            provider_id,
            format!(
                "官方音源包校验失败（{err}）。已阻止安装并保留现有数据，可重试、导入本地音源包或继续使用本地音乐"
            ),
            installed_sources,
        ),
        RegistryError::Io(_) => EnsureSourceOutcome {
            status: EnsureSourceStatus::Failed,
            package_id: package_id.to_owned(),
            provider_id: provider_id.to_owned(),
            installed: None,
            preview: None,
            message: format!("音源文件读写失败：{err}"),
            available_actions: vec![EnsureSourceAction::Retry, EnsureSourceAction::ContinueLocal],
            installed_sources,
        },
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
    fn missing_local_directory_and_unplayable_file_are_reported() {
        let dir = tempdir().unwrap();
        let mut facade = AppFacade::open_persistent(Some(dir.path().join("data"))).unwrap();
        assert!(
            facade
                .scan_local_folder(&dir.path().join("missing"))
                .is_err()
        );
        assert_eq!(facade.list_local_folders().unwrap().len(), 0);
        let track = Track {
            provider_id: "local".into(),
            track_id: "opaque/001".into(),
            title: "test".into(),
            artists: vec![],
            album: None,
            duration_ms: 42,
            artwork_uri: None,
            quality_label: None,
            explicit: false,
            local_path: Some(
                dir.path()
                    .join("missing.wav")
                    .to_string_lossy()
                    .into_owned(),
            ),
        };
        assert!(facade.play_tracks(vec![track], 0).is_err());
        assert_eq!(facade.playback_state().status, PlaybackStatus::Paused);
        assert!(facade.playback_state().error.is_some());
    }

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

    fn build_test_meisource(manifest_json: &str) -> Vec<u8> {
        meilox_plugin::pack_meisource_bytes(
            manifest_json,
            "function handle() { return { result: { items: [] } }; }",
        )
        .expect("pack test meisource")
    }

    fn netease_registry_entry() -> RegistrySourceEntry {
        RegistrySourceEntry {
            package_id: CANONICAL_NETEASE_PACKAGE_ID.into(),
            provider_id: CANONICAL_NETEASE_PROVIDER_ID.into(),
            name: "网易云音乐".into(),
            repository: "https://github.com/MeiloX/MeiloX-Netease-Source".into(),
            package_path: "netease.meisource".into(),
            api_version: 2,
            expected_sha256: None,
        }
    }

    #[test]
    fn ensure_official_source_handles_offline_and_corrupt_packages() {
        let dir = tempdir().expect("tempdir");
        let mut facade = AppFacade::open_persistent(Some(dir.path().join("data"))).expect("open");

        let offline = facade
            .evaluate_official_download(
                CANONICAL_NETEASE_PACKAGE_ID,
                CANONICAL_NETEASE_PROVIDER_ID,
                Err(RegistryError::Network("dns failed".into())),
                None,
            )
            .expect("offline outcome");
        assert_eq!(offline.status, EnsureSourceStatus::Offline);
        assert!(
            offline
                .available_actions
                .contains(&EnsureSourceAction::Retry)
        );
        assert!(
            offline
                .available_actions
                .contains(&EnsureSourceAction::ImportOfflineFile)
        );
        assert!(
            offline
                .available_actions
                .contains(&EnsureSourceAction::ContinueLocal)
        );
        assert!(facade.list_local_tracks().is_ok());

        let corrupt = facade
            .evaluate_official_download(
                CANONICAL_NETEASE_PACKAGE_ID,
                CANONICAL_NETEASE_PROVIDER_ID,
                Ok((netease_registry_entry(), b"corrupt-zip".to_vec())),
                None,
            )
            .expect("corrupt outcome");
        assert_eq!(corrupt.status, EnsureSourceStatus::CorruptPackage);
        assert_eq!(facade.list_installed_sources().unwrap().len(), 0);
    }

    #[test]
    fn ensure_official_source_approval_disabled_duplicate_and_upgrade_diff() {
        let dir = tempdir().expect("tempdir");
        let mut facade = AppFacade::open_persistent(Some(dir.path().join("data"))).expect("open");
        let entry = netease_registry_entry();

        let v1_bytes = build_test_meisource(
            r#"{
                "id": "org.meilox.source.netease",
                "providerId": "netease",
                "name": "网易云音乐",
                "author": "MeiloX",
                "version": "0.1.23",
                "apiVersion": 2,
                "entry": "index.js",
                "capabilities": ["catalog.search", "feature.invoke"],
                "permissions": {
                    "network": ["music.163.com"],
                    "storage": true,
                    "nativeSdks": ["netease.transport"],
                    "effects": ["web.auth"]
                }
            }"#,
        );
        let approval = facade
            .evaluate_official_download(
                CANONICAL_NETEASE_PACKAGE_ID,
                CANONICAL_NETEASE_PROVIDER_ID,
                Ok((entry.clone(), v1_bytes.clone())),
                None,
            )
            .expect("approval outcome");
        assert_eq!(approval.status, EnsureSourceStatus::NeedsApproval);
        let preview = approval.preview.expect("preview present");
        assert!(preview.requires_permission_approval);
        assert_eq!(preview.permission_diff.added_network, vec!["music.163.com"]);

        assert!(
            facade
                .commit_staged_package(CANONICAL_NETEASE_PACKAGE_ID, &"f".repeat(64))
                .is_err()
        );

        let ready = facade
            .check_or_commit_official_source(
                CANONICAL_NETEASE_PACKAGE_ID,
                CANONICAL_NETEASE_PROVIDER_ID,
                Some(&preview.sha256),
            )
            .expect("commit")
            .expect("ready outcome");
        assert_eq!(ready.status, EnsureSourceStatus::Ready);
        let installed = ready.installed.expect("installed");
        assert_eq!(installed.source_revision, 1);

        let dup_summary = facade
            .install_verified_bytes(&v1_bytes, SourceInstallOrigin::OfficialRegistry, None)
            .expect("idempotent duplicate");
        assert_eq!(dup_summary.source_revision, 1);
        assert_eq!(dup_summary.sha256, installed.sha256);

        facade
            .toggle_source_enabled(CANONICAL_NETEASE_PACKAGE_ID, false)
            .expect("disable");
        let disabled = facade
            .check_or_commit_official_source(
                CANONICAL_NETEASE_PACKAGE_ID,
                CANONICAL_NETEASE_PROVIDER_ID,
                None,
            )
            .expect("check disabled")
            .expect("disabled outcome");
        assert_eq!(disabled.status, EnsureSourceStatus::Disabled);
        assert!(
            disabled
                .available_actions
                .contains(&EnsureSourceAction::Enable)
        );
        facade
            .toggle_source_enabled(CANONICAL_NETEASE_PACKAGE_ID, true)
            .expect("re-enable");
    }

    #[test]
    fn ensure_official_source_upgrade_surfaces_permission_diff_and_preserves_old() {
        let dir = tempdir().expect("tempdir");
        let mut facade = AppFacade::open_persistent(Some(dir.path().join("data"))).expect("open");
        let entry = netease_registry_entry();

        let v1_bytes = build_test_meisource(
            r#"{
                "id": "org.meilox.source.netease",
                "providerId": "netease",
                "name": "网易云音乐",
                "author": "MeiloX",
                "version": "0.1.23",
                "apiVersion": 2,
                "entry": "index.js",
                "capabilities": ["catalog.search", "feature.invoke"],
                "permissions": {
                    "network": ["music.163.com"],
                    "storage": true,
                    "nativeSdks": ["netease.transport"],
                    "effects": ["web.auth"]
                }
            }"#,
        );
        facade
            .install_verified_bytes(&v1_bytes, SourceInstallOrigin::OfficialRegistry, None)
            .expect("install v1");

        let v2_bytes = build_test_meisource(
            r#"{
                "id": "org.meilox.source.netease",
                "providerId": "netease",
                "name": "网易云音乐",
                "author": "MeiloX",
                "version": "0.1.28",
                "apiVersion": 2,
                "entry": "index.js",
                "capabilities": ["catalog.search", "feature.invoke"],
                "permissions": {
                    "network": ["music.163.com", "y.music.163.com"],
                    "storage": true,
                    "nativeSdks": ["netease.transport"],
                    "effects": ["web.auth"]
                }
            }"#,
        );
        let upgrade_preview = facade
            .evaluate_official_download(
                CANONICAL_NETEASE_PACKAGE_ID,
                CANONICAL_NETEASE_PROVIDER_ID,
                Ok((entry, v2_bytes)),
                None,
            )
            .expect("upgrade approval");
        assert_eq!(upgrade_preview.status, EnsureSourceStatus::NeedsApproval);
        let up_preview = upgrade_preview.preview.expect("upgrade preview");
        assert_eq!(
            up_preview.permission_diff.added_network,
            vec!["y.music.163.com"]
        );
        let still_v1 = facade
            .resolve_enabled_source(CANONICAL_NETEASE_PROVIDER_ID)
            .expect("still v1");
        assert_eq!(still_v1.version, "0.1.23");
    }

    #[test]
    fn explicit_source_routing_rejects_ambiguous_multi_instance_providers() {
        let dir = tempdir().expect("tempdir");
        let mut facade = AppFacade::open_persistent(Some(dir.path().join("data"))).expect("open");

        let pkg_a = build_test_meisource(
            r#"{
                "id": "org.example.custom.a",
                "providerId": "customprov",
                "name": "Custom A",
                "author": "A",
                "version": "1.0.0",
                "apiVersion": 2,
                "entry": "index.js"
            }"#,
        );
        let pkg_b = build_test_meisource(
            r#"{
                "id": "org.example.custom.b",
                "providerId": "customprov",
                "name": "Custom B",
                "author": "B",
                "version": "1.0.0",
                "apiVersion": 2,
                "entry": "index.js"
            }"#,
        );
        facade
            .install_verified_bytes(&pkg_a, SourceInstallOrigin::LocalFile, None)
            .expect("install a");
        facade
            .install_verified_bytes(&pkg_b, SourceInstallOrigin::LocalFile, None)
            .expect("install b");

        assert!(matches!(
            facade.resolve_enabled_source("customprov"),
            Err(CoreError::AmbiguousProvider(_))
        ));

        facade
            .select_source_instance("customprov", "org.example.custom.b")
            .expect("select b");
        let chosen = facade
            .resolve_enabled_source("customprov")
            .expect("resolved b");
        assert_eq!(chosen.package_id, "org.example.custom.b");
    }

    #[test]
    fn prepared_invocation_executes_without_holding_facade_lock_and_rejects_stale_revision() {
        use std::sync::{Arc, Mutex};

        let dir = tempdir().expect("tempdir");
        let facade = Arc::new(Mutex::new(
            AppFacade::open_persistent(Some(dir.path().join("data"))).expect("open"),
        ));

        let script = r"
            globalThis.sourcePlugin = {
                'feature.invoke': function(params) {
                    if (params.parameters && params.parameters.$continuation) {
                        return {
                            result: { resumed: true, tokenSeen: Boolean(params.parameters.$continuation.token) },
                            storage: { staleWrite: 'should-be-dropped' }
                        };
                    }
                    return {
                        result: {
                            hostEffect: { type: 'source.continue', parameters: {} },
                            continuation: { step: 1 }
                        }
                    };
                }
            };
        ";
        let manifest = r#"{
            "id": "org.example.cont",
            "providerId": "contprov",
            "name": "Continuation Test",
            "author": "Tester",
            "version": "1.0.0",
            "apiVersion": 2,
            "entry": "index.js",
            "capabilities": ["feature.invoke"],
            "features": { "login": ["qrKey"] },
            "permissions": { "storage": true }
        }"#;
        let bytes = meilox_plugin::pack_meisource_bytes(manifest, script).expect("pack");

        let prepared = {
            let guard = facade.lock().unwrap();
            guard
                .install_verified_bytes(&bytes, SourceInstallOrigin::LocalFile, None)
                .expect("install");
            guard
                .prepare_plugin_invocation("contprov", "feature.invoke", Some(("login", "qrKey")))
                .expect("prepare")
        };

        // Execute continuation completely outside `facade` lock while playback controls remain unblocked.
        let handle = std::thread::spawn(move || {
            execute_prepared_invocation(
                &prepared,
                &json!({ "feature": "login", "action": "qrKey", "parameters": {} }),
            )
            .map(|step| (prepared, step))
        });

        {
            let mut guard = facade.lock().unwrap();
            guard.set_volume(0.42).expect("playback control unblocked");
            assert!((guard.playback_state().volume - 0.42).abs() < 0.001);
            // Bump source revision while invocation is in flight.
            guard
                .toggle_source_enabled("org.example.cont", false)
                .expect("disable");
            guard
                .toggle_source_enabled("org.example.cont", true)
                .expect("re-enable");
        }

        let (prepared, step) = handle.join().unwrap().expect("invocation succeeded");
        match step {
            InvocationStep::Completed {
                result,
                updated_storage,
                ..
            } => {
                assert_eq!(result["resumed"], true);
                assert_eq!(result["tokenSeen"], true);
                let guard = facade.lock().unwrap();
                // Stale revision must NOT commit storage.
                let committed = guard
                    .commit_plugin_invocation_storage(&prepared, updated_storage.as_ref())
                    .expect("commit check");
                assert!(!committed);
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    fn install_test_netease_for_session(facade: &AppFacade) -> InstalledSourceSummary {
        let pkg = build_test_meisource(
            r#"{
                "id": "org.meilox.source.netease",
                "providerId": "netease",
                "name": "网易云音乐",
                "author": "MeiloX",
                "version": "0.1.23",
                "apiVersion": 2,
                "entry": "index.js",
                "capabilities": ["account.get", "catalog.search"],
                "permissions": { "storage": true },
                "config": [
                    { "key": "cookie", "label": "Cookie", "secret": true },
                    { "key": "sessionType", "label": "Type", "secret": false }
                ]
            }"#,
        );
        facade
            .install_verified_bytes(&pkg, SourceInstallOrigin::OfficialRegistry, None)
            .expect("install netease")
    }

    fn candidate_for(
        summary: &InstalledSourceSummary,
        expected_epoch: u64,
        token: &str,
    ) -> CandidateSessionInput {
        let mut storage = BTreeMap::new();
        storage.insert("cookie".into(), format!("MUSIC_U={token}"));
        CandidateSessionInput {
            package_id: summary.package_id.clone(),
            provider_id: "netease".into(),
            source_revision: summary.source_revision,
            expected_epoch,
            candidate_storage: storage,
            session_type: Some("Web".into()),
            clear_legacy_config: false,
        }
    }

    #[test]
    fn a10_two_accounts_late_results_cache_isolation_and_queue_preservation() {
        use meilox_model::AccountSummary;

        let dir = tempdir().expect("tempdir");
        let db_dir = dir.path().join("data");
        let mut facade = AppFacade::open_persistent(Some(db_dir.clone())).expect("open");
        let summary = install_test_netease_for_session(&facade);

        let cand_a = candidate_for(&summary, 0, "token_a");
        let acct = |id: &str, name: &str| AccountSummary {
            account_id: id.into(),
            display_name: name.into(),
            avatar_url: None,
            session_type: Some("Web".into()),
        };
        let sess_a = facade
            .commit_verified_session(&cand_a, acct("0010001", "Account A"))
            .expect("commit A");
        assert_eq!(sess_a.session_epoch, 1);
        assert!(
            facade
                .save_scoped_cache(&summary.package_id, 1, "liked", "p0", r#"["songA"]"#)
                .expect("save cache A")
        );
        assert!(
            facade
                .commit_verified_session(&cand_a, acct("0010001", "Stale A"))
                .is_err()
        );

        let prep_a = facade
            .prepare_plugin_invocation("netease", "catalog.search", None)
            .expect("prep A");
        assert_eq!(prep_a.context.account_user_id.as_deref(), Some("0010001"));

        let cand_b = candidate_for(&summary, sess_a.session_epoch, "token_b");
        let sess_b = facade
            .commit_verified_session(&cand_b, acct("0020002", "Account B"))
            .expect("commit B");
        assert_eq!(sess_b.session_epoch, 2);
        assert_eq!(
            facade
                .load_scoped_cache(&summary.package_id, "liked", "p0")
                .expect("load cache B"),
            None
        );
        assert!(
            !facade
                .save_scoped_cache(&summary.package_id, 1, "liked", "p0", r#"["leakA"]"#)
                .expect("reject stale cache")
        );
        assert!(
            !facade
                .commit_plugin_invocation_storage(&prep_a, Some(&cand_a.candidate_storage))
                .expect("reject stale storage")
        );

        drop(facade);
        let mut reopened = AppFacade::open_persistent(Some(db_dir)).expect("reopen");
        let after_restart = reopened
            .account_session(&summary.package_id)
            .expect("reloaded session");
        assert_eq!(
            after_restart
                .account
                .as_ref()
                .map(|a| a.account_id.as_str()),
            Some("0020002")
        );
        let offline = reopened
            .apply_startup_recheck(
                &summary.package_id,
                after_restart.session_epoch,
                StartupRecheckOutcome::NetworkError("offline".into()),
            )
            .expect("offline pending");
        assert_eq!(offline.status, SessionStatus::OfflinePending);
        assert_eq!(
            offline.account.as_ref().map(|a| a.account_id.as_str()),
            Some("0020002")
        );
    }

    #[test]
    fn a10_legacy_config_migration_and_logout_never_resurrect_and_preserve_local_tracks() {
        use meilox_model::AccountSummary;

        let dir = tempdir().expect("tempdir");
        let db_dir = dir.path().join("data");
        let mut facade = AppFacade::open_persistent(Some(db_dir.clone())).expect("open");
        let _ = install_test_netease_for_session(&facade);

        let mut legacy_cfg = BTreeMap::new();
        legacy_cfg.insert("cookie".into(), "MUSIC_U=legacy_token".into());
        legacy_cfg.insert("sessionType".into(), "Web".into());
        facade
            .update_plugin_config(CANONICAL_NETEASE_PACKAGE_ID, legacy_cfg)
            .expect("write legacy config");

        assert_eq!(
            facade
                .account_session(CANONICAL_NETEASE_PACKAGE_ID)
                .unwrap()
                .status,
            SessionStatus::LoggedOut
        );
        let guest_ctx = facade
            .load_invocation_context(CANONICAL_NETEASE_PACKAGE_ID, true)
            .expect("guest ctx");
        assert!(guest_ctx.account_user_id.is_none());
        assert!(!guest_ctx.config.contains_key("cookie"));

        let candidate = facade
            .detect_legacy_cookie_candidate(CANONICAL_NETEASE_PACKAGE_ID)
            .expect("detect")
            .expect("candidate found");
        facade
            .commit_verified_session(
                &candidate,
                AccountSummary {
                    account_id: "998877".into(),
                    display_name: "Migrated User".into(),
                    avatar_url: None,
                    session_type: Some("Web".into()),
                },
            )
            .expect("commit migrated");

        let make_track = |prov: &str, id: &str, path: Option<&str>| Track {
            provider_id: prov.into(),
            track_id: id.into(),
            title: id.into(),
            artists: vec![],
            album: None,
            duration_ms: 1000,
            artwork_uri: None,
            quality_label: None,
            explicit: false,
            local_path: path.map(str::to_owned),
        };
        facade.playback.set_queue(
            vec![
                make_track("local", "local:/demo.wav", Some("/demo.wav")),
                make_track("netease", "12345", None),
            ],
            1,
        );

        let logged_out = facade
            .logout_source(CANONICAL_NETEASE_PACKAGE_ID)
            .expect("logout");
        assert_eq!(logged_out.status, SessionStatus::LoggedOut);
        assert_eq!(facade.playback_state().queue.len(), 1);
        assert_eq!(facade.playback_state().queue[0].provider_id, "local");

        drop(facade);
        let reopened = AppFacade::open_persistent(Some(db_dir)).expect("reopen after logout");
        assert_eq!(
            reopened
                .account_session(CANONICAL_NETEASE_PACKAGE_ID)
                .unwrap()
                .status,
            SessionStatus::LoggedOut
        );
        assert!(
            reopened
                .detect_legacy_cookie_candidate(CANONICAL_NETEASE_PACKAGE_ID)
                .unwrap()
                .is_none()
        );
    }
}
