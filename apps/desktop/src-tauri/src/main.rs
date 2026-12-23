//! Thin Tauri v2 desktop adapter bridging `meilox-core` to the Liquid Glass UI,
//! custom `meilox-art://` streaming protocol, isolated `web.auth` WebView windows,
//! and Linux MPRIS2 D-Bus.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::needless_pass_by_value)]

mod auth;
mod discovery;
mod library;
mod social;
mod web_auth;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use meilox_audio::{EqualizerState, PlaybackEngineState};
use meilox_core::{
    AppFacade, PreparedPlaybackKind, PreparedPlaybackLoad, execute_prepared_invocation,
    fetch_official_source_package, parse_search_tracks, plugin_error_to_core_error,
    resolve_playback_load_lockfree,
};
use meilox_model::{
    AudioOutputDeviceInfo, EnsureSourceOutcome, InstalledSourceSummary, LyricsDocument,
    SourceInstallPreview, SourceSessionState, Track,
};
use meilox_platform::{MprisCommand, PlatformEnvironment};
use meilox_plugin::{
    CANONICAL_NETEASE_PACKAGE_ID, CANONICAL_NETEASE_PROVIDER_ID, InvocationStep, PluginConfigField,
    RegistryIndex, RegistrySourceEntry,
};
use serde::Serialize;
use serde_json::json;
use tauri::http::{Response, StatusCode, header};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::auth::QrWakeSignal;

pub(crate) struct DesktopState {
    pub(crate) facade: Arc<Mutex<AppFacade>>,
    /// Per-package write serialization lock so mutating plugin calls never block playback controls.
    pub(crate) plugin_write_locks: Arc<Mutex<BTreeMap<String, Arc<Mutex<()>>>>>,
    /// Signals active QR polling threads to wake and exit immediately upon cancel or refresh.
    pub(crate) qr_wake: Arc<QrWakeSignal>,
}

impl DesktopState {
    fn write_lock_for(&self, package_id: &str) -> Arc<Mutex<()>> {
        let mut map = self
            .plugin_write_locks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(
            map.entry(package_id.to_owned())
                .or_insert_with(|| Arc::new(Mutex::new(()))),
        )
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BootstrapPayload {
    platform: PlatformEnvironment,
    playback: PlaybackEngineState,
    local_folders: Vec<String>,
    local_tracks: Vec<Track>,
    installed_sources: Vec<InstalledSourceSummary>,
    sessions: Vec<SourceSessionState>,
    state_seq: u64,
}

pub(crate) async fn with_facade<T: Send + 'static>(
    state: &DesktopState,
    operation: impl FnOnce(&mut AppFacade) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let facade = Arc::clone(&state.facade);
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = facade.lock().map_err(|e| e.to_string())?;
        operation(&mut guard)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_bootstrap_state(state: State<'_, DesktopState>) -> Result<BootstrapPayload, String> {
    with_facade(&state, move |guard| {
        let playback = guard.poll_playback_state();
        Ok(BootstrapPayload {
            platform: guard.platform().clone(),
            playback,
            local_folders: guard.list_local_folders().map_err(|e| e.to_string())?,
            local_tracks: guard.list_local_tracks().map_err(|e| e.to_string())?,
            installed_sources: guard.list_installed_sources().map_err(|e| e.to_string())?,
            sessions: guard.list_account_sessions().map_err(|e| e.to_string())?,
            state_seq: guard.state_seq(),
        })
    })
    .await
}

#[tauri::command]
async fn list_account_sessions(
    state: State<'_, DesktopState>,
) -> Result<Vec<SourceSessionState>, String> {
    with_facade(&state, move |guard| {
        guard.list_account_sessions().map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn logout_source_account(
    package_id: String,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<SourceSessionState, String> {
    let (best_effort_logout, session, playback) = with_facade(&state, move |guard| {
        let remote_logout = guard.prepare_best_effort_remote_logout(&package_id);
        let session = guard
            .logout_source(&package_id)
            .map_err(|e| e.to_string())?;
        let playback = guard.playback_state().clone();
        Ok((remote_logout, session, playback))
    })
    .await?;

    state.qr_wake.notify_all();
    let _ = app.emit("session-changed", &session);
    let _ = app.emit("playback-state-changed", &playback);

    // 远端 login.logout 仅尽力通知，绝不阻塞或阻止本地立即注销。
    if let Some(prepared) = best_effort_logout {
        let _ = thread::Builder::new()
            .name("meilox-remote-logout".to_owned())
            .spawn(move || {
                let _ = execute_prepared_invocation(
                    &prepared,
                    &json!({ "feature": "login", "action": "logout", "parameters": {} }),
                );
            });
    }

    Ok(session)
}

#[tauri::command]
async fn get_playback_state(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    with_facade(&state, move |guard| Ok(guard.poll_playback_state())).await
}

#[tauri::command]
async fn scan_local_music(
    folder: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<Track>, String> {
    with_facade(&state, move |guard| {
        guard
            .scan_local_folder(&PathBuf::from(folder))
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn list_local_tracks(state: State<'_, DesktopState>) -> Result<Vec<Track>, String> {
    with_facade(&state, move |guard| {
        guard.list_local_tracks().map_err(|e| e.to_string())
    })
    .await
}

fn spawn_remote_playback_load(
    app: AppHandle,
    facade: Arc<Mutex<AppFacade>>,
    load: PreparedPlaybackLoad,
) {
    let _ = thread::Builder::new()
        .name(format!("meilox-play-{}", load.request_id))
        .spawn(move || {
            let resolved = resolve_playback_load_lockfree(&load);
            let next_state = {
                let Ok(mut guard) = facade.lock() else {
                    return;
                };
                match guard.commit_resolved_playback(&load, resolved) {
                    Ok(true) | Err(_) => Some(guard.playback_state().clone()),
                    Ok(false) => None,
                }
            };
            if let Some(state) = next_state {
                let _ = app.emit("playback-state-changed", &state);
            }
        });
}

async fn finish_playback_transition(
    app: AppHandle,
    state: &DesktopState,
    pending: Option<PreparedPlaybackLoad>,
) -> Result<PlaybackEngineState, String> {
    if let Some(load) = pending {
        match load.kind {
            PreparedPlaybackKind::Local(_) => {
                let resolved = resolve_playback_load_lockfree(&load);
                return with_facade(state, move |guard| {
                    let _ = guard
                        .commit_resolved_playback(&load, resolved)
                        .map_err(|e| e.to_string())?;
                    Ok(guard.playback_state().clone())
                })
                .await;
            }
            PreparedPlaybackKind::Remote { .. } => {
                let snapshot =
                    with_facade(state, move |guard| Ok(guard.playback_state().clone())).await?;
                let _ = app.emit("playback-state-changed", &snapshot);
                spawn_remote_playback_load(app, Arc::clone(&state.facade), load);
                return Ok(snapshot);
            }
        }
    }
    with_facade(state, move |guard| Ok(guard.playback_state().clone())).await
}

#[tauri::command]
async fn play_tracks(
    tracks: Vec<Track>,
    start_index: usize,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let pending = with_facade(&state, move |guard| {
        guard
            .begin_play_tracks_async(tracks, start_index)
            .map_err(|e| e.to_string())
    })
    .await?;
    finish_playback_transition(app, &state, pending).await
}

#[tauri::command]
async fn toggle_play_pause(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let pending = with_facade(&state, move |guard| {
        guard
            .begin_toggle_play_pause_async()
            .map_err(|e| e.to_string())
    })
    .await?;
    finish_playback_transition(app, &state, pending).await
}

#[tauri::command]
async fn next_track(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let pending = with_facade(&state, move |guard| {
        guard.begin_next_track_async().map_err(|e| e.to_string())
    })
    .await?;
    finish_playback_transition(app, &state, pending).await
}

#[tauri::command]
async fn previous_track(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let pending = with_facade(&state, move |guard| {
        guard
            .begin_previous_track_async()
            .map_err(|e| e.to_string())
    })
    .await?;
    finish_playback_transition(app, &state, pending).await
}

#[tauri::command]
async fn seek_track(
    position_ms: u64,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    with_facade(&state, move |guard| {
        guard.seek(position_ms).map_err(|e| e.to_string())?;
        Ok(guard.playback_state().clone())
    })
    .await
}

#[tauri::command]
async fn set_volume(
    volume: f32,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    with_facade(&state, move |guard| {
        guard.set_volume(volume).map_err(|e| e.to_string())?;
        Ok(guard.playback_state().clone())
    })
    .await
}

#[tauri::command]
async fn toggle_shuffle(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    with_facade(&state, move |guard| {
        guard.toggle_shuffle().map_err(|e| e.to_string())?;
        Ok(guard.playback_state().clone())
    })
    .await
}

#[tauri::command]
async fn cycle_repeat_mode(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    with_facade(&state, move |guard| {
        guard.cycle_repeat_mode().map_err(|e| e.to_string())?;
        Ok(guard.playback_state().clone())
    })
    .await
}

#[tauri::command]
async fn set_equalizer(
    eq: EqualizerState,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    with_facade(&state, move |guard| {
        guard.set_equalizer(eq);
        Ok(guard.playback_state().clone())
    })
    .await
}

#[tauri::command]
async fn insert_next_in_queue(
    track: Track,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let next = with_facade(&state, move |guard| {
        guard
            .insert_next_in_queue(track)
            .map_err(|e| e.to_string())?;
        Ok(guard.playback_state().clone())
    })
    .await?;
    let _ = app.emit("playback-state-changed", &next);
    Ok(next)
}

#[tauri::command]
async fn append_to_queue(
    track: Track,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let next = with_facade(&state, move |guard| {
        guard.append_to_queue(track).map_err(|e| e.to_string())?;
        Ok(guard.playback_state().clone())
    })
    .await?;
    let _ = app.emit("playback-state-changed", &next);
    Ok(next)
}

#[tauri::command]
async fn remove_from_queue(
    index: usize,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let pending = with_facade(&state, move |guard| {
        guard
            .remove_from_queue_async(index)
            .map_err(|e| e.to_string())
    })
    .await?;
    finish_playback_transition(app, &state, pending).await
}

#[tauri::command]
async fn reorder_queue(
    from: usize,
    to: usize,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let next = with_facade(&state, move |guard| {
        guard.reorder_queue(from, to).map_err(|e| e.to_string())?;
        Ok(guard.playback_state().clone())
    })
    .await?;
    let _ = app.emit("playback-state-changed", &next);
    Ok(next)
}

#[tauri::command]
async fn clear_queue(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let next = with_facade(&state, move |guard| {
        guard.clear_queue().map_err(|e| e.to_string())?;
        Ok(guard.playback_state().clone())
    })
    .await?;
    let _ = app.emit("playback-state-changed", &next);
    Ok(next)
}

#[tauri::command]
async fn set_preferred_quality(
    quality: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<Option<String>, String> {
    with_facade(&state, move |guard| {
        guard.set_preferred_quality(quality);
        Ok(guard.preferred_quality().map(str::to_owned))
    })
    .await
}

#[tauri::command]
async fn switch_playback_quality(
    quality: Option<String>,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let pending = with_facade(&state, move |guard| {
        guard
            .begin_switch_quality_async(quality)
            .map_err(|e| e.to_string())
    })
    .await?;
    finish_playback_transition(app, &state, pending).await
}

#[tauri::command]
async fn list_audio_output_devices(
    state: State<'_, DesktopState>,
) -> Result<Vec<AudioOutputDeviceInfo>, String> {
    with_facade(&state, move |guard| Ok(guard.list_audio_output_devices())).await
}

#[tauri::command]
async fn select_audio_output_device(
    device_name: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    with_facade(&state, move |guard| {
        guard.select_audio_output_device(device_name);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn get_track_lyrics(
    track: Track,
    state: State<'_, DesktopState>,
) -> Result<Option<LyricsDocument>, String> {
    let track_for_prep = track.clone();
    let (cached_or_local, plugin_inv) = with_facade(&state, move |guard| {
        guard
            .prepare_lyrics_lookup(&track_for_prep)
            .map_err(|e| e.to_string())
    })
    .await?;
    if let Some(doc) = cached_or_local {
        return Ok(Some(doc));
    }

    let track_for_fetch = track.clone();
    let fetched = tauri::async_runtime::spawn_blocking(move || {
        let res =
            meilox_core::resolve_online_lyrics_lockfree(&track_for_fetch, plugin_inv.as_ref());
        (res, plugin_inv)
    })
    .await
    .map_err(|e| e.to_string())?;

    let (Some((doc, updated_storage)), plugin_inv) = fetched else {
        return Ok(None);
    };
    let doc_to_save = doc.clone();
    let _ = with_facade(&state, move |guard| {
        if let Some(inv) = plugin_inv.as_ref() {
            let _ = guard.commit_plugin_invocation_storage(inv, updated_storage.as_ref());
        }
        let _ = guard.save_cached_lyrics_if_non_empty(&track, &doc_to_save);
        Ok(())
    })
    .await;
    Ok(Some(doc))
}

#[tauri::command]
async fn fetch_registry_index() -> Result<RegistryIndex, String> {
    tauri::async_runtime::spawn_blocking(meilox_plugin::fetch_registry_index)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn ensure_official_source(
    package_id: String,
    approve_sha256: Option<String>,
    force_check_update: Option<bool>,
    state: State<'_, DesktopState>,
) -> Result<EnsureSourceOutcome, String> {
    let provider_id = if package_id == CANONICAL_NETEASE_PACKAGE_ID {
        CANONICAL_NETEASE_PROVIDER_ID.to_owned()
    } else {
        package_id.clone()
    };
    let check_pkg = package_id.clone();
    let check_provider = provider_id.clone();
    let check_approve = approve_sha256.clone();
    let force_update = force_check_update.unwrap_or(false);

    // 短锁检查本地已安装/已暂存状态，网络下载在锁外执行，避免阻塞播放控制。
    let fast_path = with_facade(&state, move |guard| {
        if !force_update || check_approve.is_some() {
            guard
                .check_or_commit_official_source(
                    &check_pkg,
                    &check_provider,
                    check_approve.as_deref(),
                )
                .map_err(|e| e.to_string())
        } else {
            Ok(None)
        }
    })
    .await?;

    if let Some(outcome) = fast_path {
        return Ok(outcome);
    }

    let dl_pkg = package_id.clone();
    let download =
        tauri::async_runtime::spawn_blocking(move || fetch_official_source_package(&dl_pkg))
            .await
            .map_err(|e| e.to_string())?;

    with_facade(&state, move |guard| {
        guard
            .evaluate_official_download(
                &package_id,
                &provider_id,
                download,
                approve_sha256.as_deref(),
            )
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn preview_meisource_file(
    path: String,
    state: State<'_, DesktopState>,
) -> Result<SourceInstallPreview, String> {
    with_facade(&state, move |guard| {
        guard
            .preview_meisource_file(&PathBuf::from(path))
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn commit_staged_source(
    package_id: String,
    expected_sha256: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<InstalledSourceSummary>, String> {
    with_facade(&state, move |guard| {
        guard
            .commit_staged_package(&package_id, &expected_sha256)
            .map_err(|e| e.to_string())?;
        guard.list_installed_sources().map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn select_source_instance(
    provider_id: String,
    package_id: String,
    state: State<'_, DesktopState>,
) -> Result<InstalledSourceSummary, String> {
    with_facade(&state, move |guard| {
        guard
            .select_source_instance(&provider_id, &package_id)
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn install_registry_source(
    entry: RegistrySourceEntry,
    state: State<'_, DesktopState>,
) -> Result<Vec<InstalledSourceSummary>, String> {
    with_facade(&state, move |guard| {
        guard
            .install_registry_source(&entry)
            .map_err(|e| e.to_string())?;
        guard.list_installed_sources().map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn install_meisource_file(
    path: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<InstalledSourceSummary>, String> {
    with_facade(&state, move |guard| {
        guard
            .inspect_and_register_plugin(&PathBuf::from(path))
            .map_err(|e| e.to_string())?;
        guard.list_installed_sources().map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn toggle_source_enabled(
    package_id: String,
    enabled: bool,
    state: State<'_, DesktopState>,
) -> Result<Vec<InstalledSourceSummary>, String> {
    with_facade(&state, move |guard| {
        guard
            .toggle_source_enabled(&package_id, enabled)
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn remove_source(
    package_id: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<InstalledSourceSummary>, String> {
    with_facade(&state, move |guard| {
        guard.remove_source(&package_id).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn search_source(
    provider_id: String,
    query: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<Track>, String> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    if provider_id == "local" {
        return with_facade(&state, move |guard| {
            guard
                .search_source("local", &query, 0, 30)
                .map_err(|e| e.to_string())
        })
        .await;
    }

    // 短锁准备上下文，释放主锁后执行插件与网络请求，确保播放控制不被占锁。
    let prep_provider = provider_id.clone();
    let prepared = with_facade(&state, move |guard| {
        guard
            .prepare_plugin_invocation(&prep_provider, "catalog.search", None)
            .map_err(|e| e.to_string())
    })
    .await?;

    let write_lock = if prepared.is_read_only {
        None
    } else {
        Some(state.write_lock_for(&prepared.package_id))
    };
    let exec_prepared = prepared.clone();
    let step = tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_lock.as_ref().map(|lock| {
            lock.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        });
        execute_prepared_invocation(
            &exec_prepared,
            &json!({ "query": query, "type": "track", "offset": 0, "limit": 30 }),
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    match step {
        InvocationStep::Completed {
            result,
            updated_storage,
            ..
        } => {
            if updated_storage.is_some() {
                with_facade(&state, move |guard| {
                    guard
                        .commit_plugin_invocation_storage(&prepared, updated_storage.as_ref())
                        .map_err(|e| e.to_string())?;
                    Ok(())
                })
                .await?;
            }
            Ok(parse_search_tracks(&provider_id, &result))
        }
        InvocationStep::PluginError {
            error,
            updated_storage,
            ..
        } => {
            if updated_storage.is_some() {
                let _ = with_facade(&state, move |guard| {
                    guard
                        .commit_plugin_invocation_storage(&prepared, updated_storage.as_ref())
                        .map_err(|e| e.to_string())?;
                    Ok(())
                })
                .await;
            }
            Err(plugin_error_to_core_error(&error).to_string())
        }
        InvocationStep::HostEffect { .. } => Err("搜索操作返回了未支持的宿主效果".to_owned()),
    }
}

#[tauri::command]
async fn get_plugin_config_fields(
    package_id: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<PluginConfigField>, String> {
    with_facade(&state, move |guard| {
        guard
            .plugin_config_fields(&package_id)
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn update_plugin_config(
    package_id: String,
    changes: BTreeMap<String, String>,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    with_facade(&state, move |guard| {
        guard
            .update_plugin_config(&package_id, changes)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Ubuntu 自带的文件选择对话框，保留文本路径输入兼容其他桌面环境。
#[tauri::command]
async fn choose_music_path(directory: bool) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut command = std::process::Command::new("zenity");
        command.arg("--file-selection");
        if directory {
            command.arg("--directory").arg("--title=选择音乐目录");
        } else {
            command
                .arg("--title=选择音源包")
                .arg("--file-filter=MeiloX Source | *.meisource");
        }
        let output = command
            .output()
            .map_err(|_| "文件选择器不可用，请直接输入路径".to_owned())?;
        if output.status.success() {
            Ok(Some(
                String::from_utf8_lossy(&output.stdout)
                    .trim_end()
                    .to_owned(),
            ))
        } else {
            Ok(None)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Toggles the frameless, shadowless, transparent, always-on-top Desktop Floating Lyrics window.
#[tauri::command]
fn toggle_desktop_lyrics(app: AppHandle) -> Result<bool, String> {
    if let Some(existing) = app.get_webview_window("desktop-lyrics") {
        let _ = existing.close();
        return Ok(false);
    }
    WebviewWindowBuilder::new(
        &app,
        "desktop-lyrics",
        WebviewUrl::App("index.html#desktop-lyrics".into()),
    )
    .title("MeiloX Lyrics")
    .inner_size(840.0, 128.0)
    .resizable(true)
    .decorations(false)
    .shadow(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .build()
    .map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
fn set_desktop_lyrics_locked(locked: bool, app: AppHandle) -> bool {
    if let Some(win) = app.get_webview_window("desktop-lyrics") {
        let _ = win.set_ignore_cursor_events(locked);
    }
    locked
}

#[tauri::command]
fn focus_main_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

/// Toggles the compact always-on-top Mini Player window (`P12`) without recreating the audio engine.
#[tauri::command]
fn toggle_mini_player(app: AppHandle) -> Result<bool, String> {
    if let Some(existing) = app.get_webview_window("mini-player") {
        let _ = existing.close();
        return Ok(false);
    }
    WebviewWindowBuilder::new(
        &app,
        "mini-player",
        WebviewUrl::App("index.html#mini-player".into()),
    )
    .title("MeiloX Mini")
    .inner_size(344.0, 148.0)
    .resizable(false)
    .decorations(false)
    .shadow(false)
    .transparent(true)
    .always_on_top(true)
    .build()
    .map_err(|e| e.to_string())?;
    Ok(true)
}

fn apply_mpris_command(facade: &mut AppFacade, cmd: MprisCommand) -> Option<PreparedPlaybackLoad> {
    match cmd {
        MprisCommand::Play => {
            if facade.playback_state().status == meilox_model::PlaybackStatus::Playing {
                None
            } else {
                facade.begin_toggle_play_pause_async().ok().flatten()
            }
        }
        MprisCommand::Pause => {
            let _ = facade.pause();
            None
        }
        MprisCommand::PlayPause => facade.begin_toggle_play_pause_async().ok().flatten(),
        MprisCommand::Stop => {
            let _ = facade.stop();
            None
        }
        MprisCommand::Next => facade.begin_next_track_async().ok().flatten(),
        MprisCommand::Previous => facade.begin_previous_track_async().ok().flatten(),
        MprisCommand::SeekOffsetUs(offset_us) => {
            let current = i64::try_from(facade.playback_state().position_ms).unwrap_or(0);
            let target = current.saturating_add(offset_us / 1_000).max(0);
            let _ = facade.seek(u64::try_from(target).unwrap_or(0));
            None
        }
        MprisCommand::SetVolume(vol) => {
            #[allow(clippy::cast_possible_truncation)]
            let _ = facade.set_volume(vol as f32);
            None
        }
    }
}

fn spawn_event_pump(
    handle: AppHandle,
    bg_facade: Arc<Mutex<AppFacade>>,
    mpris_rx: mpsc::Receiver<MprisCommand>,
    #[cfg(target_os = "linux")] mpris_handle: meilox_platform::mpris::MprisServerHandle,
) {
    let _ = thread::Builder::new()
        .name("meilox-event-pump".to_owned())
        .spawn(move || {
            let mut last_state: Option<PlaybackEngineState> = None;
            loop {
                let mut changed = false;
                let mut pending_from_mpris = None;
                if let Ok(mut guard) = bg_facade.lock() {
                    while let Ok(cmd) = mpris_rx.try_recv() {
                        if let Some(load) = apply_mpris_command(&mut guard, cmd) {
                            pending_from_mpris = Some(load);
                        }
                        changed = true;
                    }
                    let (state, pending_from_eof) = guard.poll_playback_state_async();
                    let pending_load = pending_from_mpris.or(pending_from_eof);
                    #[cfg(target_os = "linux")]
                    mpris_handle.update(guard.mpris_projection());

                    if changed || last_state.as_ref() != Some(&state) {
                        last_state = Some(state.clone());
                        let _ = handle.emit("playback-state-changed", &state);
                    }
                    if let Some(load) = pending_load {
                        drop(guard);
                        spawn_remote_playback_load(handle.clone(), Arc::clone(&bg_facade), load);
                    }
                }
                thread::sleep(Duration::from_millis(100));
            }
        });
}

#[allow(clippy::too_many_lines)]
fn main() {
    let facade = AppFacade::open_persistent(None)
        .or_else(|_| AppFacade::open(None))
        .expect("failed to initialize MeiloX core facade");
    let artwork_store = facade.artwork_store().clone();
    let shared_facade = Arc::new(Mutex::new(facade));

    let bg_facade = Arc::clone(&shared_facade);
    let (mpris_tx, mpris_rx) = mpsc::channel::<MprisCommand>();

    #[cfg(target_os = "linux")]
    let mpris_handle = meilox_platform::mpris::MprisServerHandle::spawn(mpris_tx);
    #[cfg(not(target_os = "linux"))]
    let _ = mpris_tx;

    tauri::Builder::default()
        .manage(DesktopState {
            facade: shared_facade,
            plugin_write_locks: Arc::new(Mutex::new(BTreeMap::new())),
            qr_wake: Arc::new(QrWakeSignal::default()),
        })
        .register_uri_scheme_protocol("meilox-art", move |_ctx, request| {
            let key = request.uri().host().unwrap_or_default().to_owned();
            let path_part = request.uri().path().trim_start_matches('/');
            let lookup = if path_part.is_empty() {
                key
            } else if key.is_empty() {
                path_part.to_owned()
            } else {
                format!("{key}{path_part}")
            };

            if let Some((file_path, mime)) = artwork_store.resolve_uri(&lookup)
                && let Ok(bytes) = fs::read(&file_path)
            {
                return Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, mime)
                    .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                    .body(bytes)
                    .unwrap_or_else(|_| Response::new(Vec::new()));
            }
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Vec::new())
                .unwrap_or_else(|_| Response::new(Vec::new()))
        })
        .setup(move |app| {
            let recheck_facade = Arc::clone(&bg_facade);
            spawn_event_pump(
                app.handle().clone(),
                bg_facade,
                mpris_rx,
                #[cfg(target_os = "linux")]
                mpris_handle,
            );
            auth::spawn_startup_session_recheck(app.handle().clone(), recheck_facade);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            list_account_sessions,
            logout_source_account,
            auth::start_qr_login,
            auth::cancel_qr_login,
            auth::get_qr_login_state,
            auth::recheck_source_session,
            web_auth::start_web_login,
            web_auth::cancel_web_login,
            library::list_liked_tracks,
            library::list_user_playlists,
            library::get_playlist_detail,
            library::hydrate_playlist_tracks,
            library::list_saved_albums,
            library::list_followed_artists,
            library::get_account_profile,
            library::is_track_liked,
            library::set_track_liked,
            library::is_collection_saved,
            library::set_collection_saved,
            library::create_playlist,
            library::update_playlist,
            library::delete_playlist,
            library::playlist_add_tracks,
            library::playlist_remove_tracks,
            library::playlist_reorder_tracks,
            discovery::get_home_feed,
            discovery::get_discover_feed,
            discovery::get_daily_songs,
            discovery::get_discovery_toplists,
            discovery::get_personal_radio,
            discovery::get_intelligence_tracks,
            discovery::search_catalog,
            discovery::get_search_hot,
            discovery::get_search_suggestions,
            discovery::get_album_detail,
            discovery::get_artist_detail,
            discovery::resolve_share_link,
            discovery::get_recent_songs,
            discovery::get_listening_stats,
            discovery::report_playback_history,
            discovery::get_podcast_home,
            discovery::get_subscribed_podcasts,
            discovery::get_podcast_detail,
            discovery::set_podcast_subscribed,
            discovery::get_track_qualities,
            discovery::get_alternate_versions,
            social::get_comments,
            social::like_comment,
            social::send_comment,
            social::get_private_conversations,
            social::get_private_messages,
            social::send_private_text,
            social::list_cloud_songs,
            social::delete_cloud_song,
            social::get_together_status,
            social::get_security_summary,
            social::get_account_devices,
            get_playback_state,
            scan_local_music,
            list_local_tracks,
            play_tracks,
            toggle_play_pause,
            next_track,
            previous_track,
            seek_track,
            set_volume,
            toggle_shuffle,
            cycle_repeat_mode,
            set_equalizer,
            insert_next_in_queue,
            append_to_queue,
            remove_from_queue,
            reorder_queue,
            clear_queue,
            set_preferred_quality,
            switch_playback_quality,
            list_audio_output_devices,
            select_audio_output_device,
            get_track_lyrics,
            fetch_registry_index,
            ensure_official_source,
            preview_meisource_file,
            commit_staged_source,
            select_source_instance,
            install_registry_source,
            install_meisource_file,
            toggle_source_enabled,
            remove_source,
            search_source,
            get_plugin_config_fields,
            update_plugin_config,
            choose_music_path,
            toggle_desktop_lyrics,
            set_desktop_lyrics_locked,
            focus_main_window,
            toggle_mini_player
        ])
        .run(tauri::generate_context!())
        .expect("error while running MeiloX-Linux desktop shell");
}
