//! Thin Tauri v2 desktop adapter bridging `meilox-core` to the Liquid Glass UI.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::needless_pass_by_value)]

use std::path::PathBuf;
use std::sync::Mutex;

use meilox_audio::PlaybackEngineState;
use meilox_core::AppFacade;
use meilox_model::{InstalledSourceSummary, Track};
use meilox_platform::PlatformEnvironment;
use tauri::State;

struct DesktopState {
    facade: Mutex<AppFacade>,
}

#[tauri::command]
fn get_platform_info(state: State<'_, DesktopState>) -> Result<PlatformEnvironment, String> {
    let guard = state.facade.lock().map_err(|e| e.to_string())?;
    Ok(guard.platform().clone())
}

#[tauri::command]
fn get_playback_state(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    let guard = state.facade.lock().map_err(|e| e.to_string())?;
    Ok(guard.playback_state().clone())
}

#[tauri::command]
fn list_installed_sources(
    state: State<'_, DesktopState>,
) -> Result<Vec<InstalledSourceSummary>, String> {
    let guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.list_installed_sources().map_err(|e| e.to_string())
}

#[tauri::command]
fn scan_local_music(folder: String, state: State<'_, DesktopState>) -> Result<Vec<Track>, String> {
    let guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard
        .scan_local_folder(&PathBuf::from(folder))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_play_pause(state: State<'_, DesktopState>) -> Result<PlaybackEngineState, String> {
    let mut guard = state.facade.lock().map_err(|e| e.to_string())?;
    guard.toggle_play_pause().map_err(|e| e.to_string())?;
    Ok(guard.playback_state().clone())
}

fn main() {
    let facade = AppFacade::open(None).expect("failed to initialize MeiloX core facade");

    tauri::Builder::default()
        .manage(DesktopState {
            facade: Mutex::new(facade),
        })
        .invoke_handler(tauri::generate_handler![
            get_platform_info,
            get_playback_state,
            list_installed_sources,
            scan_local_music,
            toggle_play_pause
        ])
        .run(tauri::generate_context!())
        .expect("error while running MeiloX-Linux desktop shell");
}
