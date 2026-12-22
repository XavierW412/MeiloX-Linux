//! Thin Tauri v2 desktop adapter bridging `meilox-core` to the Liquid Glass UI,
//! custom `meilox-art://` streaming protocol, and Linux MPRIS2 D-Bus.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::needless_pass_by_value)]

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use meilox_audio::{EqualizerState, PlaybackEngineState};
use meilox_core::AppFacade;
use meilox_model::{InstalledSourceSummary, LyricsDocument, Track};
use meilox_platform::{MprisCommand, PlatformEnvironment};
use serde::Serialize;
use tauri::http::{Response, StatusCode, header};
use tauri::{Emitter, State};

struct DesktopState {
    facade: Arc<Mutex<AppFacade>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BootstrapPayload {
    platform: PlatformEnvironment,
    playback: PlaybackEngineState,
    local_folders: Vec<String>,
    local_tracks: Vec<Track>,
    installed_sources: Vec<InstalledSourceSummary>,
}

#[tauri::command]
fn get_bootstrap_state(state: State<'_, DesktopState>) -> Result<BootstrapPayload, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    let playback = guard.poll_playback_state();
    Ok(BootstrapPayload {
        platform: guard.platform().clone(),
        playback,
        local_folders: guard.list_local_folders().map_err(|e| e.to_string())?,
        local_tracks: guard.list_local_tracks().map_err(|e| e.to_string())?,
        installed_sources: guard.list_installed_sources().map_err(|e| e.to_string())?,
    })
}

#[tauri::command]
fn get_playback_state(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    Ok(guard.poll_playback_state())
}

#[tauri::command]
fn scan_local_music(folder: String, state: State<'_, DesktopState>) -> Result<Vec<Track>, String> {
    let guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard
        .scan_local_folder(&PathBuf::from(folder))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_local_tracks(state: State<'_, DesktopState>) -> Result<Vec<Track>, String> {
    let guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.list_local_tracks().map_err(|e| e.to_string())
}

#[tauri::command]
fn play_tracks(
    tracks: Vec<Track>,
    start_index: usize,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard
        .play_tracks(tracks, start_index)
        .map_err(|e| e.to_string())?;
    Ok(guard.playback_state().clone())
}

#[tauri::command]
fn toggle_play_pause(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.toggle_play_pause().map_err(|e| e.to_string())?;
    Ok(guard.playback_state().clone())
}

#[tauri::command]
fn next_track(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.next_track().map_err(|e| e.to_string())?;
    Ok(guard.playback_state().clone())
}

#[tauri::command]
fn previous_track(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.previous_track().map_err(|e| e.to_string())?;
    Ok(guard.playback_state().clone())
}

#[tauri::command]
fn seek_track(
    position_ms: u64,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.seek(position_ms).map_err(|e| e.to_string())?;
    Ok(guard.playback_state().clone())
}

#[tauri::command]
fn set_volume(volume: f32, state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.set_volume(volume).map_err(|e| e.to_string())?;
    Ok(guard.playback_state().clone())
}

#[tauri::command]
fn toggle_shuffle(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.toggle_shuffle().map_err(|e| e.to_string())?;
    Ok(guard.playback_state().clone())
}

#[tauri::command]
fn cycle_repeat_mode(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.cycle_repeat_mode().map_err(|e| e.to_string())?;
    Ok(guard.playback_state().clone())
}

#[tauri::command]
fn set_equalizer(
    eq: EqualizerState,
    state: State<'_, DesktopState>,
) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.set_equalizer(eq);
    Ok(guard.playback_state().clone())
}

#[tauri::command]
fn get_track_lyrics(
    track: Track,
    state: State<'_, DesktopState>,
) -> Result<Option<LyricsDocument>, String> {
    let guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard
        .resolve_lyrics_for_track(&track)
        .map_err(|e| e.to_string())
}

fn apply_mpris_command(facade: &mut AppFacade, cmd: MprisCommand) {
    match cmd {
        MprisCommand::Play => {
            let _ = facade.play();
        }
        MprisCommand::Pause => {
            let _ = facade.pause();
        }
        MprisCommand::PlayPause => {
            let _ = facade.toggle_play_pause();
        }
        MprisCommand::Stop => {
            let _ = facade.stop();
        }
        MprisCommand::Next => {
            let _ = facade.next_track();
        }
        MprisCommand::Previous => {
            let _ = facade.previous_track();
        }
        MprisCommand::SeekOffsetUs(offset_us) => {
            let current = i64::try_from(facade.playback_state().position_ms).unwrap_or(0);
            let target = current.saturating_add(offset_us / 1_000).max(0);
            let _ = facade.seek(u64::try_from(target).unwrap_or(0));
        }
        MprisCommand::SetVolume(vol) => {
            #[allow(clippy::cast_possible_truncation)]
            let _ = facade.set_volume(vol as f32);
        }
    }
}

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
            let handle = app.handle().clone();
            let _ = thread::Builder::new()
                .name("meilox-event-pump".to_owned())
                .spawn(move || {
                    let mut last_emitted_pos = u64::MAX;
                    let mut last_status = None;
                    let mut last_index = None;
                    loop {
                        let mut changed = false;
                        if let Ok(mut guard) = bg_facade.lock() {
                            while let Ok(cmd) = mpris_rx.try_recv() {
                                apply_mpris_command(&mut guard, cmd);
                                changed = true;
                            }
                            let state = guard.poll_playback_state();
                            #[cfg(target_os = "linux")]
                            mpris_handle.update(guard.mpris_projection());

                            if changed
                                || last_status != Some(state.status)
                                || last_index != state.current_index
                                || state.position_ms.abs_diff(last_emitted_pos) >= 120
                            {
                                last_emitted_pos = state.position_ms;
                                last_status = Some(state.status);
                                last_index = state.current_index;
                                let _ = handle.emit("playback-state-changed", &state);
                            }
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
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
            get_track_lyrics
        ])
        .run(tauri::generate_context!())
        .expect("error while running MeiloX-Linux desktop shell");
}
