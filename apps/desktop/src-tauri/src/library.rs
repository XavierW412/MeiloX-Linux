//! Lock-free Tauri IPC commands for L10 personal library (`library.likedTracks`,
//! `library.createdPlaylists`, `library.savedPlaylists`, `playlist.get`, `catalog.tracks`,
//! and `playlist.tracks` fallback).

use meilox_core::{
    DEFAULT_LIBRARY_PAGE_SIZE, PreparedPluginInvocation, execute_prepared_invocation,
    hydrate_slice_via_catalog_tracks, parse_liked_tracks_response, parse_playlist_detail,
    parse_playlist_page, parse_playlist_tracks_fallback, plugin_error_to_core_error,
};
use meilox_model::{HydratedTrackSlice, PlaylistDetailSnapshot, PlaylistPage, TrackPage};
use meilox_plugin::InvocationStep;
use serde_json::{Value, json};
use tauri::State;

use crate::{DesktopState, with_facade};

async fn invoke_library_op(
    state: &DesktopState,
    provider_id: &str,
    operation: &str,
    params: Value,
) -> Result<(PreparedPluginInvocation, Value), String> {
    let prov = provider_id.to_owned();
    let op = operation.to_owned();
    let prepared = with_facade(state, move |guard| {
        guard
            .prepare_plugin_invocation(&prov, &op, None)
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
        execute_prepared_invocation(&exec_prepared, &params).map_err(|e| e.to_string())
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
                let commit_prep = prepared.clone();
                with_facade(state, move |guard| {
                    guard
                        .commit_plugin_invocation_storage(&commit_prep, updated_storage.as_ref())
                        .map_err(|e| e.to_string())?;
                    Ok(())
                })
                .await?;
            }
            Ok((prepared, result))
        }
        InvocationStep::PluginError {
            error,
            updated_storage,
            ..
        } => {
            if updated_storage.is_some() {
                let commit_prep = prepared.clone();
                let _ = with_facade(state, move |guard| {
                    guard
                        .commit_plugin_invocation_storage(&commit_prep, updated_storage.as_ref())
                        .map_err(|e| e.to_string())?;
                    Ok(())
                })
                .await;
            }
            Err(plugin_error_to_core_error(&error).to_string())
        }
        InvocationStep::HostEffect { .. } => {
            Err(format!("操作 {operation} 触发了未支持的宿主效果"))
        }
    }
}

#[tauri::command]
pub async fn list_liked_tracks(
    provider_id: String,
    offset: Option<u32>,
    limit: Option<u32>,
    cursor: Option<String>,
    refresh: Option<bool>,
    state: State<'_, DesktopState>,
) -> Result<TrackPage, String> {
    let off = offset.unwrap_or(0);
    let lim = limit.unwrap_or(DEFAULT_LIBRARY_PAGE_SIZE).clamp(1, 200);
    let mut params = json!({
        "offset": off,
        "limit": lim,
        "metadataOnly": true,
        "metadataLimit": lim,
    });
    if let Some(cur) = &cursor
        && !cur.trim().is_empty()
    {
        params["cursor"] = json!(cur);
    }
    if refresh.unwrap_or(false) {
        params["refresh"] = json!(true);
    }

    let (prepared, result) =
        invoke_library_op(&state, &provider_id, "library.likedTracks", params).await?;
    let page = parse_liked_tracks_response(&provider_id, &result, off, cursor.as_deref());

    if off == 0
        && let Ok(payload_json) = serde_json::to_string(&page)
    {
        let pkg = prepared.package_id.clone();
        let epoch = prepared.session_epoch;
        let _ = with_facade(&state, move |guard| {
            let _ = guard.save_scoped_cache(&pkg, epoch, "liked_tracks", "page0", &payload_json);
            Ok(())
        })
        .await;
    }

    Ok(page)
}

#[tauri::command]
pub async fn list_user_playlists(
    provider_id: String,
    kind: String,
    offset: Option<u32>,
    limit: Option<u32>,
    cursor: Option<String>,
    refresh: Option<bool>,
    state: State<'_, DesktopState>,
) -> Result<PlaylistPage, String> {
    let operation = match kind.as_str() {
        "created" => "library.createdPlaylists",
        "saved" => "library.savedPlaylists",
        other => return Err(format!("未知歌单分组类型：{other}")),
    };
    let off = offset.unwrap_or(0);
    let lim = limit.unwrap_or(DEFAULT_LIBRARY_PAGE_SIZE).clamp(1, 100);
    let mut params = json!({ "offset": off, "limit": lim });
    if let Some(cur) = &cursor
        && !cur.trim().is_empty()
    {
        params["cursor"] = json!(cur);
    }
    if refresh.unwrap_or(false) {
        params["refresh"] = json!(true);
    }

    let (prepared, result) = invoke_library_op(&state, &provider_id, operation, params).await?;
    let page = parse_playlist_page(&provider_id, &result, off, cursor.as_deref());

    if off == 0
        && let Ok(payload_json) = serde_json::to_string(&page)
    {
        let pkg = prepared.package_id.clone();
        let epoch = prepared.session_epoch;
        let cache_kind = format!("playlists_{kind}");
        let _ = with_facade(&state, move |guard| {
            let _ = guard.save_scoped_cache(&pkg, epoch, &cache_kind, "page0", &payload_json);
            Ok(())
        })
        .await;
    }

    Ok(page)
}

#[tauri::command]
pub async fn get_playlist_detail(
    provider_id: String,
    playlist_id: String,
    metadata_limit: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<PlaylistDetailSnapshot, String> {
    let lim = metadata_limit
        .unwrap_or(DEFAULT_LIBRARY_PAGE_SIZE)
        .clamp(1, 200);
    let prov = provider_id.clone();
    let (supports_batch, batch_size) = with_facade(&state, move |guard| {
        guard
            .provider_catalog_batch_info(&prov)
            .map_err(|e| e.to_string())
    })
    .await?;

    let (_, result) = invoke_library_op(
        &state,
        &provider_id,
        "playlist.get",
        json!({ "playlistId": playlist_id, "metadataLimit": lim }),
    )
    .await?;

    parse_playlist_detail(
        &provider_id,
        &playlist_id,
        &result,
        supports_batch,
        batch_size,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn hydrate_playlist_tracks(
    provider_id: String,
    playlist_id: Option<String>,
    track_ids: Vec<String>,
    offset: u32,
    limit: Option<u32>,
    cursor: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<HydratedTrackSlice, String> {
    let lim = limit.unwrap_or(DEFAULT_LIBRARY_PAGE_SIZE).clamp(1, 200);
    let prov = provider_id.clone();
    let (supports_batch, batch_size) = with_facade(&state, move |guard| {
        guard
            .provider_catalog_batch_info(&prov)
            .map_err(|e| e.to_string())
    })
    .await?;

    if !track_ids.is_empty() && supports_batch {
        let prep_prov = provider_id.clone();
        let prepared = with_facade(&state, move |guard| {
            guard
                .prepare_plugin_invocation(&prep_prov, "catalog.tracks", None)
                .map_err(|e| e.to_string())
        })
        .await?;
        let exec_prep = prepared.clone();
        let (slice, updated_storage) = tauri::async_runtime::spawn_blocking(move || {
            hydrate_slice_via_catalog_tracks(&exec_prep, &track_ids, offset, lim, batch_size)
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())??;
        if updated_storage.is_some() {
            let _ = with_facade(&state, move |guard| {
                guard
                    .commit_plugin_invocation_storage(&prepared, updated_storage.as_ref())
                    .map_err(|e| e.to_string())?;
                Ok(())
            })
            .await;
        }
        return Ok(slice);
    }

    let pid = playlist_id
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "缺少歌单 ID，无法按 playlist.tracks 翻页".to_owned())?;
    let mut params = json!({
        "playlistId": pid,
        "offset": offset,
        "limit": lim,
    });
    if let Some(cur) = &cursor
        && !cur.trim().is_empty()
    {
        params["cursor"] = json!(cur);
    }
    let (_, result) = invoke_library_op(&state, &provider_id, "playlist.tracks", params).await?;
    Ok(parse_playlist_tracks_fallback(
        &provider_id,
        &result,
        offset,
        cursor.as_deref(),
    ))
}
