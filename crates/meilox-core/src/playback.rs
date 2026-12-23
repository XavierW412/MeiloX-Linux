//! Lock-free real playback resolution (`playback.qualities` + `playback.resolve`),
//! conservative `NO_STORE` in-memory streaming, expiry single-retry, and monotonic
//! `playback_request_id` / `queue_revision` race isolation (`P10`).

use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use meilox_audio::{StreamingMediaSource, create_streaming_media_source};
use meilox_model::{PlaybackStatus, SourceErrorCode, Track};
use meilox_plugin::{
    InMemoryMediaResource, InvocationStep, MAX_MEDIA_BYTES, OpenedMediaStream, RuntimeError,
    open_audio_resource_stream, resolve_package_asset_path,
};
use serde_json::{Value, json};

use crate::{
    AppFacade, CoreError, PreparedPluginInvocation, execute_prepared_invocation,
    plugin_error_to_core_error,
};

const MAX_PLAYBACK_RESOLVE_CURSORS: usize = 3;
/// Pre-buffer ~96 KiB (~2–3 seconds of 320 kbps audio) before opening Symphonia so playback starts immediately.
const INITIAL_STREAM_PREBUFFER_BYTES: usize = 96 * 1024;
const STREAM_READ_CHUNK_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone)]
pub enum PreparedPlaybackKind {
    Local(PathBuf),
    Remote {
        qualities_invocation: Option<Box<PreparedPluginInvocation>>,
        resolve_invocation: Box<PreparedPluginInvocation>,
        preferred_quality: Option<String>,
        network_grants: Vec<String>,
        plugins_dir: PathBuf,
    },
}

/// Snapshot captured under a short `AppFacade` lock so all network/QuickJS playback work
/// executes lock-free and can be discarded cleanly if superseded by a newer command or logout.
#[derive(Debug, Clone)]
pub struct PreparedPlaybackLoad {
    pub request_id: u64,
    pub queue_revision: u64,
    pub session_epoch: u64,
    pub start_ms: u64,
    pub track: Track,
    pub kind: PreparedPlaybackKind,
}

#[derive(Debug)]
pub enum ResolvedPlaybackPayload {
    LocalPath {
        path: PathBuf,
        quality_label: Option<String>,
    },
    Memory {
        media: InMemoryMediaResource,
        updated_storage: Option<BTreeMap<String, String>>,
    },
    Stream {
        source: StreamingMediaSource,
        extension: Option<String>,
        quality_label: Option<String>,
        updated_storage: Option<BTreeMap<String, String>>,
    },
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Selects the best available quality from `playback.qualities` items.
pub fn choose_preferred_quality(
    available: &[String],
    preferred: Option<&str>,
    provider_id: &str,
) -> String {
    if let Some(pref) = preferred
        && available.iter().any(|q| q == pref)
    {
        return pref.to_owned();
    }
    // 自动模式默认优先极高音质（exhigh）以兼顾高清晰度与秒开起播；用户可在设置中显式选 lossless 无损。
    for candidate in ["exhigh", "higher", "standard", "high", "lossless"] {
        if available.iter().any(|q| q.eq_ignore_ascii_case(candidate)) {
            return available
                .iter()
                .find(|q| q.eq_ignore_ascii_case(candidate))
                .cloned()
                .unwrap_or_else(|| candidate.to_owned());
        }
    }
    if let Some(first) = available.first() {
        return first.clone();
    }
    if provider_id == "netease" {
        "exhigh".to_owned()
    } else {
        "standard".to_owned()
    }
}

fn query_available_qualities(prepared: &PreparedPluginInvocation, track_id: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut cursor: Option<String> = None;
    let mut seen_cursors: Vec<String> = Vec::new();

    for _ in 0..3 {
        let mut params = json!({ "trackId": track_id });
        if let Some(c) = &cursor {
            params["cursor"] = json!(c);
        }
        let Ok(InvocationStep::Completed { result, .. }) =
            execute_prepared_invocation(prepared, &params)
        else {
            break;
        };
        if let Some(arr) = result
            .get("items")
            .and_then(Value::as_array)
            .or_else(|| result.as_array())
        {
            for item in arr {
                if let Some(s) = item.as_str()
                    && !s.trim().is_empty()
                    && !items.iter().any(|existing| existing == s)
                {
                    items.push(s.trim().to_owned());
                }
            }
        }
        let next = result
            .get("nextCursor")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        match next {
            Some(c) if c.len() <= 512 && !seen_cursors.iter().any(|p| p == &c) => {
                seen_cursors.push(c.clone());
                cursor = Some(c);
            }
            _ => break,
        }
    }
    items
}

fn resolve_audio_resource_json(
    prepared: &PreparedPluginInvocation,
    track_id: &str,
    quality: &str,
) -> Result<(Value, Option<BTreeMap<String, String>>), CoreError> {
    let mut params = json!({ "trackId": track_id, "quality": quality });
    let mut seen_cursors: Vec<String> = Vec::new();
    let mut latest_storage: Option<BTreeMap<String, String>> = None;

    loop {
        let step = execute_prepared_invocation(prepared, &params)?;
        match step {
            InvocationStep::Completed {
                result,
                updated_storage,
                ..
            } => {
                if updated_storage.is_some() {
                    latest_storage = updated_storage;
                }
                if let Some(next_cursor) = result
                    .get("nextCursor")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    if seen_cursors.len() >= MAX_PLAYBACK_RESOLVE_CURSORS
                        || next_cursor.len() > 512
                        || seen_cursors.iter().any(|prev| prev == next_cursor)
                    {
                        return Err(CoreError::Playback(
                            "音源未能在限定步骤内解析出可播放音频流".into(),
                        ));
                    }
                    seen_cursors.push(next_cursor.to_owned());
                    params["cursor"] = json!(next_cursor);
                    continue;
                }
                return Ok((result, latest_storage));
            }
            InvocationStep::PluginError { error, .. } => {
                return Err(format_playback_plugin_error(&error));
            }
            InvocationStep::HostEffect { .. } => {
                return Err(CoreError::Playback("播放解析触发了未支持的宿主效果".into()));
            }
        }
    }
}

fn format_playback_plugin_error(error: &meilox_plugin::PluginErrorEnvelope) -> CoreError {
    match error.code {
        SourceErrorCode::AuthRequired | SourceErrorCode::AuthExpired => {
            CoreError::Playback("此曲目需要登录或当前账号会话已失效，请重新登录".into())
        }
        SourceErrorCode::Unavailable => {
            CoreError::Playback("该曲目无播放权限、需会员权益或受版权/地区限制，无法播放".into())
        }
        SourceErrorCode::NotFound => CoreError::Playback("未找到该曲目的可播放音频源".into()),
        _ => plugin_error_to_core_error(error),
    }
}

fn is_expiring_http_status(err: &RuntimeError) -> bool {
    match err {
        RuntimeError::Transport(msg) => {
            msg.contains("HTTP 401") || msg.contains("HTTP 403") || msg.contains("HTTP 410")
        }
        _ => false,
    }
}

fn spawn_progressive_ram_stream(
    opened: OpenedMediaStream,
    fallback_quality: &str,
    updated_storage: Option<BTreeMap<String, String>>,
) -> Result<ResolvedPlaybackPayload, CoreError> {
    let OpenedMediaStream {
        mut response,
        content_length,
        extension,
        quality,
        ..
    } = opened;
    let effective_quality = quality
        .filter(|q| !q.trim().is_empty())
        .or_else(|| (!fallback_quality.trim().is_empty()).then(|| fallback_quality.to_owned()));
    let (writer, source) = create_streaming_media_source(content_length);

    let _ = thread::Builder::new()
        .name("meilox-stream-dl".to_owned())
        .spawn(move || {
            let mut chunk = vec![0u8; STREAM_READ_CHUNK_BYTES];
            let mut total: u64 = 0;
            loop {
                if writer.is_cancelled() {
                    return;
                }
                match response.read(&mut chunk) {
                    Ok(0) => {
                        writer.finish();
                        return;
                    }
                    Ok(n) => {
                        total = total.saturating_add(n as u64);
                        if total > MAX_MEDIA_BYTES {
                            writer.fail("音频流超出 128 MiB 上限".to_owned());
                            return;
                        }
                        if !writer.push_chunk(&chunk[..n]) {
                            return;
                        }
                    }
                    Err(err) => {
                        writer.fail(format!("音频流读取中断：{err}"));
                        return;
                    }
                }
            }
        });

    source
        .wait_for_initial_bytes(INITIAL_STREAM_PREBUFFER_BYTES, Duration::from_secs(10))
        .map_err(|e| CoreError::Playback(format!("音频拉取失败：{e}")))?;

    Ok(ResolvedPlaybackPayload::Stream {
        source,
        extension,
        quality_label: effective_quality,
        updated_storage,
    })
}

type QualityResourceResult = Result<(String, Value, Option<BTreeMap<String, String>>), CoreError>;

fn resolve_quality_and_resource(
    qualities_invocation: Option<&PreparedPluginInvocation>,
    resolve_invocation: &PreparedPluginInvocation,
    preferred_quality: Option<&str>,
    provider_id: &str,
    track_id: &str,
) -> QualityResourceResult {
    let fast_quality = preferred_quality
        .map(str::to_owned)
        .or_else(|| (provider_id == "netease").then(|| "exhigh".to_owned()));
    let Some(q) = fast_quality else {
        let available =
            qualities_invocation.map_or_default(|inv| query_available_qualities(inv, track_id));
        let chosen = choose_preferred_quality(&available, preferred_quality, provider_id);
        let (res, st) = resolve_audio_resource_json(resolve_invocation, track_id, &chosen)?;
        return Ok((chosen, res, st));
    };

    match resolve_audio_resource_json(resolve_invocation, track_id, &q) {
        Ok((res, st))
            if res
                .get("uri")
                .and_then(Value::as_str)
                .is_some_and(|u| !u.trim().is_empty()) =>
        {
            Ok((q, res, st))
        }
        fast_err => {
            let available =
                qualities_invocation.map_or_default(|inv| query_available_qualities(inv, track_id));
            let fallback_q = choose_preferred_quality(&available, preferred_quality, provider_id);
            if fallback_q == q {
                let (res, st) = fast_err?;
                Ok((q, res, st))
            } else {
                let (res, st) =
                    resolve_audio_resource_json(resolve_invocation, track_id, &fallback_q)?;
                Ok((fallback_q, res, st))
            }
        }
    }
}

/// Resolves and opens remote audio completely outside `AppFacade` mutex.
/// Uses progressive pure-RAM streaming (`NO_STORE` guaranteed zero temp files on disk)
/// so playback starts as soon as the initial ~96 KiB arrives instead of waiting for full download.
pub fn resolve_playback_load_lockfree(
    load: &PreparedPlaybackLoad,
) -> Result<ResolvedPlaybackPayload, CoreError> {
    match &load.kind {
        PreparedPlaybackKind::Local(path) => Ok(ResolvedPlaybackPayload::LocalPath {
            path: path.clone(),
            quality_label: load.track.quality_label.clone(),
        }),
        PreparedPlaybackKind::Remote {
            qualities_invocation,
            resolve_invocation,
            preferred_quality,
            network_grants,
            plugins_dir,
        } => {
            let (chosen_quality, mut resource, mut updated_storage) = resolve_quality_and_resource(
                qualities_invocation.as_deref(),
                resolve_invocation,
                preferred_quality.as_deref(),
                &load.track.provider_id,
                &load.track.track_id,
            )?;

            // 若返回的签名地址已过期，立即重解析一次再拉取。
            if let Some(exp) = resource.get("expiresAtMs").and_then(Value::as_u64)
                && exp > 0
                && exp <= now_unix_ms()
            {
                let (fresh, fresh_storage) = resolve_audio_resource_json(
                    resolve_invocation,
                    &load.track.track_id,
                    &chosen_quality,
                )?;
                resource = fresh;
                if fresh_storage.is_some() {
                    updated_storage = fresh_storage;
                }
            }

            let uri = resource
                .get("uri")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    CoreError::Playback("音源未返回可播放地址（可能受 VIP 或版权限制）".into())
                })?;

            if uri.starts_with("asset://") {
                let path =
                    resolve_package_asset_path(plugins_dir, &resolve_invocation.package_id, uri)
                        .ok_or_else(|| CoreError::Playback("插件内嵌音频资源不存在".into()))?;
                let quality_label = resource
                    .get("quality")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                return Ok(ResolvedPlaybackPayload::LocalPath {
                    path,
                    quality_label,
                });
            }

            match open_audio_resource_stream(network_grants, &resource) {
                Ok(opened) => {
                    spawn_progressive_ram_stream(opened, &chosen_quality, updated_storage)
                }
                Err(first_err) if is_expiring_http_status(&first_err) => {
                    // 短时效签名 URL 返回 401/403/410 时最多重解析一次。
                    let (fresh, fresh_storage) = resolve_audio_resource_json(
                        resolve_invocation,
                        &load.track.track_id,
                        &chosen_quality,
                    )?;
                    let opened = open_audio_resource_stream(network_grants, &fresh)?;
                    spawn_progressive_ram_stream(
                        opened,
                        &chosen_quality,
                        fresh_storage.or(updated_storage),
                    )
                }
                Err(err) => Err(CoreError::Playback(format!("音频拉取失败：{err}"))),
            }
        }
    }
}

impl AppFacade {
    pub fn playback_request_id(&self) -> u64 {
        self.playback_request_id
    }

    pub fn queue_revision(&self) -> u64 {
        self.queue_revision
    }

    pub fn preferred_quality(&self) -> Option<&str> {
        self.preferred_quality.as_deref()
    }

    pub fn set_preferred_quality(&mut self, quality: Option<String>) {
        self.preferred_quality = quality.filter(|q| !q.trim().is_empty());
    }

    /// Switches preferred quality and reloads the currently active remote track from its live position.
    pub fn begin_switch_quality_async(
        &mut self,
        quality: Option<String>,
    ) -> Result<Option<PreparedPlaybackLoad>, CoreError> {
        self.set_preferred_quality(quality);
        let live_pos = if self.audio_loaded {
            self.audio.position_ms()
        } else {
            self.playback.state().position_ms
        };
        if let Some(track) = self.playback.current_track()
            && track.provider_id != "local"
        {
            self.playback.seek(live_pos);
            let prep = self.prepare_current_playback_load(live_pos);
            self.storage
                .save_queue_snapshot(&self.playback.to_snapshot())?;
            return prep;
        }
        Ok(None)
    }

    pub fn list_audio_output_devices(&self) -> Vec<meilox_model::AudioOutputDeviceInfo> {
        meilox_audio::AudioEngine::list_output_devices()
    }

    pub fn select_audio_output_device(&self, device_name: Option<String>) {
        self.audio.select_output_device(device_name);
    }

    pub fn insert_next_in_queue(&mut self, track: Track) -> Result<(), CoreError> {
        self.queue_revision = self.queue_revision.saturating_add(1);
        self.playback.insert_next(track);
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn append_to_queue(&mut self, track: Track) -> Result<(), CoreError> {
        self.queue_revision = self.queue_revision.saturating_add(1);
        self.playback.append_to_queue(track);
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn remove_from_queue_async(
        &mut self,
        index: usize,
    ) -> Result<Option<PreparedPlaybackLoad>, CoreError> {
        self.queue_revision = self.queue_revision.saturating_add(1);
        let removed_active = self.playback.remove_at(index);
        let prep = if removed_active {
            if self.playback.current_track().is_some() {
                self.prepare_current_playback_load(0)
            } else {
                self.bump_playback_request();
                self.audio.stop();
                self.audio_loaded = false;
                Ok(None)
            }
        } else {
            Ok(None)
        };
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        prep
    }

    pub fn reorder_queue(&mut self, from: usize, to: usize) -> Result<(), CoreError> {
        self.queue_revision = self.queue_revision.saturating_add(1);
        self.playback.move_item(from, to);
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    pub fn clear_queue(&mut self) -> Result<(), CoreError> {
        self.queue_revision = self.queue_revision.saturating_add(1);
        self.bump_playback_request();
        self.audio.stop();
        self.audio_loaded = false;
        self.playback.clear_queue();
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        Ok(())
    }

    /// Starts a new queue context, setting `Loading` for remote tracks and returning a lock-free
    /// `PreparedPlaybackLoad` so the caller can resolve audio without blocking playback controls.
    pub fn begin_play_tracks_async(
        &mut self,
        tracks: Vec<Track>,
        start_index: usize,
    ) -> Result<Option<PreparedPlaybackLoad>, CoreError> {
        self.queue_revision = self.queue_revision.saturating_add(1);
        self.playback.set_queue(tracks, start_index);
        let prep = self.prepare_current_playback_load(0);
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        prep
    }

    pub fn begin_next_track_async(&mut self) -> Result<Option<PreparedPlaybackLoad>, CoreError> {
        let prep = if self.playback.next_track().is_some() {
            self.prepare_current_playback_load(0)
        } else {
            self.bump_playback_request();
            self.audio.stop();
            self.audio_loaded = false;
            Ok(None)
        };
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        prep
    }

    pub fn begin_previous_track_async(
        &mut self,
    ) -> Result<Option<PreparedPlaybackLoad>, CoreError> {
        let prep = if self.playback.previous_track().is_some() {
            self.prepare_current_playback_load(0)
        } else {
            Ok(None)
        };
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        prep
    }

    /// Handles toggle play/pause cleanly without holding the lock across remote audio downloads.
    pub fn begin_toggle_play_pause_async(
        &mut self,
    ) -> Result<Option<PreparedPlaybackLoad>, CoreError> {
        let prev_status = self.playback.state().status;
        if prev_status == PlaybackStatus::Loading {
            // 正在加载时点击暂停立即取消本次加载请求。
            self.bump_playback_request();
            self.audio.stop();
            self.audio_loaded = false;
            self.playback.set_status(PlaybackStatus::Paused);
            self.storage
                .save_queue_snapshot(&self.playback.to_snapshot())?;
            return Ok(None);
        }
        self.playback.toggle_play_pause();
        let prep = match (prev_status, self.playback.state().status) {
            (PlaybackStatus::Playing, PlaybackStatus::Paused) => {
                self.bump_playback_request();
                self.playback
                    .sync_live_metrics(self.audio.position_ms(), 0.0);
                self.audio.pause();
                Ok(None)
            }
            (_, PlaybackStatus::Playing) => {
                if self.audio_loaded && prev_status == PlaybackStatus::Paused {
                    self.audio.resume();
                    Ok(None)
                } else {
                    self.prepare_current_playback_load(self.playback.state().position_ms)
                }
            }
            _ => Ok(None),
        };
        self.storage
            .save_queue_snapshot(&self.playback.to_snapshot())?;
        prep
    }

    pub(crate) fn bump_playback_request(&mut self) -> u64 {
        self.playback_request_id = self.playback_request_id.saturating_add(1);
        self.playback_request_id
    }

    /// Prepares a lock-free `PreparedPlaybackLoad` for the current queue entry.
    pub fn prepare_current_playback_load(
        &mut self,
        start_ms: u64,
    ) -> Result<Option<PreparedPlaybackLoad>, CoreError> {
        let request_id = self.bump_playback_request();
        self.audio.stop();
        self.audio_loaded = false;
        self.playback.set_error(None);

        let Some(track) = self.playback.current_track().cloned() else {
            return Ok(None);
        };

        if track.provider_id == "local" {
            let Some(path) = track.local_path.as_ref().map(PathBuf::from) else {
                let err = CoreError::Playback("本地歌曲文件路径不可用".into());
                self.playback.set_status(PlaybackStatus::Paused);
                self.playback.set_error(Some(err.to_string()));
                return Err(err);
            };
            self.playback.set_status(PlaybackStatus::Loading);
            return Ok(Some(PreparedPlaybackLoad {
                request_id,
                queue_revision: self.queue_revision,
                session_epoch: 0,
                start_ms,
                track,
                kind: PreparedPlaybackKind::Local(path),
            }));
        }

        let summary = match self.resolve_enabled_source(&track.provider_id) {
            Ok(s) => s,
            Err(err) => {
                self.playback.set_status(PlaybackStatus::Paused);
                self.playback.set_error(Some(err.to_string()));
                return Err(err);
            }
        };
        let resolve_invocation =
            match self.prepare_plugin_invocation(&track.provider_id, "playback.resolve", None) {
                Ok(p) => p,
                Err(err) => {
                    self.playback.set_status(PlaybackStatus::Paused);
                    self.playback.set_error(Some(err.to_string()));
                    return Err(err);
                }
            };
        let qualities_invocation = if summary
            .capabilities
            .iter()
            .any(|c| c == "playback.qualities")
        {
            self.prepare_plugin_invocation(&track.provider_id, "playback.qualities", None)
                .ok()
                .map(Box::new)
        } else {
            None
        };
        let session_epoch = resolve_invocation.session_epoch;
        self.playback.set_status(PlaybackStatus::Loading);

        Ok(Some(PreparedPlaybackLoad {
            request_id,
            queue_revision: self.queue_revision,
            session_epoch,
            start_ms,
            track,
            kind: PreparedPlaybackKind::Remote {
                qualities_invocation,
                resolve_invocation: Box::new(resolve_invocation),
                preferred_quality: self.preferred_quality.clone(),
                network_grants: summary.network_grants,
                plugins_dir: self.plugins_dir(),
            },
        }))
    }

    /// Commits a lock-free playback resolution result only if `request_id`, `queue_revision`,
    /// and (for remote tracks) `session_epoch` still match the current active state.
    pub fn commit_resolved_playback(
        &mut self,
        load: &PreparedPlaybackLoad,
        resolved: Result<ResolvedPlaybackPayload, CoreError>,
    ) -> Result<bool, CoreError> {
        if self.playback_request_id != load.request_id || self.queue_revision != load.queue_revision
        {
            return Ok(false);
        }
        if let PreparedPlaybackKind::Remote {
            resolve_invocation, ..
        } = &load.kind
        {
            let current_session = self.account_session(&resolve_invocation.package_id)?;
            if current_session.session_epoch != load.session_epoch {
                return Ok(false);
            }
            let still_enabled = self.storage.list_installed_sources()?.iter().any(|s| {
                s.package_id == resolve_invocation.package_id
                    && s.enabled
                    && s.source_revision == resolve_invocation.source_revision
            });
            if !still_enabled {
                return Ok(false);
            }
        }

        let play_result = match resolved {
            Ok(ResolvedPlaybackPayload::LocalPath {
                path,
                quality_label,
            }) => {
                if quality_label.is_some() {
                    self.playback.set_current_quality_label(quality_label);
                }
                self.audio
                    .load_and_play(path, load.start_ms)
                    .map_err(CoreError::Playback)
            }
            Ok(ResolvedPlaybackPayload::Memory {
                media,
                updated_storage,
            }) => {
                if let PreparedPlaybackKind::Remote {
                    resolve_invocation, ..
                } = &load.kind
                {
                    let _ = self.commit_plugin_invocation_storage(
                        resolve_invocation,
                        updated_storage.as_ref(),
                    );
                }
                if media.quality.is_some() {
                    self.playback.set_current_quality_label(media.quality);
                }
                self.audio
                    .load_memory_and_play(media.bytes, media.extension, load.start_ms)
                    .map_err(CoreError::Playback)
            }
            Ok(ResolvedPlaybackPayload::Stream {
                source,
                extension,
                quality_label,
                updated_storage,
            }) => {
                if let PreparedPlaybackKind::Remote {
                    resolve_invocation, ..
                } = &load.kind
                {
                    let _ = self.commit_plugin_invocation_storage(
                        resolve_invocation,
                        updated_storage.as_ref(),
                    );
                }
                if quality_label.is_some() {
                    self.playback.set_current_quality_label(quality_label);
                }
                self.audio
                    .load_stream_and_play(source, extension, load.start_ms)
                    .map_err(CoreError::Playback)
            }
            Err(err) => Err(err),
        };

        match play_result {
            Ok(()) => {
                self.audio_loaded = true;
                self.last_saved_position_ms = load.start_ms;
                self.playback.set_status(PlaybackStatus::Playing);
                self.playback.set_error(None);
                let _ = self
                    .storage
                    .save_queue_snapshot(&self.playback.to_snapshot());
                Ok(true)
            }
            Err(err) => {
                self.audio_loaded = false;
                self.playback.set_status(PlaybackStatus::Paused);
                self.playback.set_error(Some(err.to_string()));
                let _ = self
                    .storage
                    .save_queue_snapshot(&self.playback.to_snapshot());
                Err(err)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meilox_model::{ArtistCredit, SourceInstallOrigin};
    use meilox_plugin::pack_meisource_bytes;
    use tempfile::tempdir;

    #[test]
    fn slow_or_stale_playback_resolve_is_discarded_after_track_switch_or_logout() {
        let dir = tempdir().expect("tempdir");
        let mut facade = AppFacade::open_persistent(Some(dir.path().join("data"))).expect("open");

        let manifest = json!({
            "id": "org.example.play",
            "providerId": "playprov",
            "name": "Play Mock",
            "author": "Test",
            "version": "1.0.0",
            "apiVersion": 2,
            "entry": "index.js",
            "capabilities": ["playback.qualities", "playback.resolve"],
            "permissions": { "network": [], "storage": false }
        })
        .to_string();
        let script = r"
globalThis.sourcePlugin = {
  'playback.qualities': function() {
    return { result: { items: ['standard', 'exhigh'] } };
  },
  'playback.resolve': function(params) {
    if (params.trackId === 'vip-locked') {
      return { error: 'UNAVAILABLE' };
    }
    return { error: 'NOT_FOUND' };
  }
};
";
        let bytes = pack_meisource_bytes(&manifest, script).expect("pack");
        facade
            .install_verified_bytes(&bytes, SourceInstallOrigin::LocalFile, None)
            .expect("install");

        let track_a = Track {
            provider_id: "playprov".into(),
            track_id: "vip-locked".into(),
            title: "VIP Track".into(),
            artists: vec![ArtistCredit {
                name: "Singer".into(),
                artist_id: None,
            }],
            album: None,
            duration_ms: 180_000,
            artwork_uri: None,
            quality_label: None,
            explicit: false,
            local_path: None,
        };
        let track_b = Track {
            track_id: "other".into(),
            title: "Track B".into(),
            ..track_a.clone()
        };

        let load_a = facade
            .begin_play_tracks_async(vec![track_a.clone(), track_b], 0)
            .expect("begin a")
            .expect("prepared a");
        assert_eq!(facade.playback_state().status, PlaybackStatus::Loading);

        // Resolve A lock-free -> fails cleanly with VIP/rights explanation.
        let resolved_a = resolve_playback_load_lockfree(&load_a);
        assert!(resolved_a.is_err());
        let err_msg = resolved_a.as_ref().unwrap_err().to_string();
        assert!(err_msg.contains("无播放权限") || err_msg.contains("会员"));

        // User immediately switches to next track before A finishes committing.
        let _load_b = facade.begin_next_track_async().expect("next b");

        // Late commit from A MUST be silently ignored (returns Ok(false)), not overwriting B!
        let applied = facade
            .commit_resolved_playback(&load_a, resolved_a)
            .expect("stale ignored");
        assert!(!applied);
        assert_eq!(facade.playback_state().current_index, Some(1));
        assert!(facade.playback_state().error.is_none());
    }

    #[test]
    fn chooses_declared_quality_over_hardcoded_guess() {
        let avail = vec!["standard".to_owned(), "higher".to_owned()];
        assert_eq!(choose_preferred_quality(&avail, None, "netease"), "higher");
        assert_eq!(
            choose_preferred_quality(&avail, Some("standard"), "netease"),
            "standard"
        );
        assert_eq!(choose_preferred_quality(&[], None, "netease"), "exhigh");
    }
}
