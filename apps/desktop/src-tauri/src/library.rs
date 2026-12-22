//! Lock-free Tauri IPC commands for L10 personal library (`library.likedTracks`,
//! `library.createdPlaylists`, `library.savedPlaylists`, `playlist.get`, `catalog.tracks`,
//! and `playlist.tracks` fallback).

use meilox_core::{
    DEFAULT_LIBRARY_PAGE_SIZE, PreparedPluginInvocation, execute_prepared_invocation,
    hydrate_slice_via_catalog_tracks, parse_account_profile_detail, parse_album_page,
    parse_artist_page, parse_liked_tracks_response, parse_playlist_detail, parse_playlist_page,
    parse_playlist_tracks_fallback, parse_plugin_playlist, plugin_error_to_core_error,
};
use meilox_model::{
    AccountProfileDetail, AlbumPage, ArtistPage, HydratedTrackSlice, PlaylistDetailSnapshot,
    PlaylistPage, PlaylistSummary, TrackPage,
};
use meilox_plugin::InvocationStep;
use serde_json::{Value, json};
use tauri::State;

use crate::{DesktopState, with_facade};

pub(crate) async fn invoke_library_op(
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

pub(crate) async fn invoke_feature_op(
    state: &DesktopState,
    provider_id: &str,
    feature: &str,
    action: &str,
    parameters: Value,
) -> Result<(PreparedPluginInvocation, Value), String> {
    let prov = provider_id.to_owned();
    let feat = feature.to_owned();
    let act = action.to_owned();
    let prepared = with_facade(state, move |guard| {
        guard
            .prepare_plugin_invocation(&prov, "feature.invoke", Some((&feat, &act)))
            .map_err(|e| e.to_string())
    })
    .await?;

    let write_lock = if prepared.is_read_only {
        None
    } else {
        Some(state.write_lock_for(&prepared.package_id))
    };
    let exec_prepared = prepared.clone();
    let payload = json!({
        "feature": feature,
        "action": action,
        "parameters": parameters,
    });
    let step = tauri::async_runtime::spawn_blocking(move || {
        let _write_guard = write_lock.as_ref().map(|lock| {
            lock.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        });
        execute_prepared_invocation(&exec_prepared, &payload).map_err(|e| e.to_string())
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
        InvocationStep::HostEffect { .. } => Err(format!(
            "扩展操作 {feature}.{action} 触发了未支持的宿主效果"
        )),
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

#[tauri::command]
pub async fn list_saved_albums(
    provider_id: String,
    offset: Option<u32>,
    limit: Option<u32>,
    cursor: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<AlbumPage, String> {
    let off = offset.unwrap_or(0);
    let lim = limit.unwrap_or(DEFAULT_LIBRARY_PAGE_SIZE).clamp(1, 100);
    let mut params = json!({ "offset": off, "limit": lim });
    if let Some(cur) = &cursor
        && !cur.trim().is_empty()
    {
        params["cursor"] = json!(cur);
    }
    let (_, result) =
        invoke_library_op(&state, &provider_id, "library.savedAlbums", params).await?;
    Ok(parse_album_page(
        &provider_id,
        &result,
        off,
        cursor.as_deref(),
    ))
}

#[tauri::command]
pub async fn list_followed_artists(
    provider_id: String,
    offset: Option<u32>,
    limit: Option<u32>,
    cursor: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<ArtistPage, String> {
    let off = offset.unwrap_or(0);
    let lim = limit.unwrap_or(DEFAULT_LIBRARY_PAGE_SIZE).clamp(1, 100);
    let mut params = json!({ "offset": off, "limit": lim });
    if let Some(cur) = &cursor
        && !cur.trim().is_empty()
    {
        params["cursor"] = json!(cur);
    }
    let (_, result) =
        invoke_library_op(&state, &provider_id, "library.followedArtists", params).await?;
    Ok(parse_artist_page(
        &provider_id,
        &result,
        off,
        cursor.as_deref(),
    ))
}

#[tauri::command]
pub async fn get_account_profile(
    provider_id: String,
    account_id: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<Option<AccountProfileDetail>, String> {
    let params = match account_id {
        Some(id) if !id.trim().is_empty() => json!({ "userId": id }),
        _ => json!({}),
    };
    let (_, result) =
        invoke_feature_op(&state, &provider_id, "account", "accountDetail", params).await?;
    Ok(parse_account_profile_detail(&result))
}

#[tauri::command]
pub async fn is_track_liked(
    provider_id: String,
    track_id: String,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, result) = invoke_library_op(
        &state,
        &provider_id,
        "track.liked",
        json!({ "trackId": track_id }),
    )
    .await?;
    Ok(result
        .as_bool()
        .or_else(|| result.get("liked").and_then(Value::as_bool))
        .unwrap_or(false))
}

#[tauri::command]
pub async fn set_track_liked(
    provider_id: String,
    track_id: String,
    liked: bool,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, result) = invoke_library_op(
        &state,
        &provider_id,
        "track.like",
        json!({ "trackId": track_id, "liked": liked }),
    )
    .await?;
    Ok(result
        .as_bool()
        .or_else(|| result.get("liked").and_then(Value::as_bool))
        .unwrap_or(liked))
}

#[tauri::command]
pub async fn is_collection_saved(
    provider_id: String,
    collection_type: String,
    content_id: String,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, result) = invoke_library_op(
        &state,
        &provider_id,
        "collection.saved",
        json!({ "type": collection_type, "id": content_id }),
    )
    .await?;
    Ok(result
        .as_bool()
        .or_else(|| result.get("saved").and_then(Value::as_bool))
        .unwrap_or(false))
}

#[tauri::command]
pub async fn set_collection_saved(
    provider_id: String,
    collection_type: String,
    content_id: String,
    saved: bool,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, result) = invoke_library_op(
        &state,
        &provider_id,
        "collection.save",
        json!({ "type": collection_type, "id": content_id, "saved": saved }),
    )
    .await?;
    Ok(result
        .as_bool()
        .or_else(|| result.get("saved").and_then(Value::as_bool))
        .unwrap_or(saved))
}

#[tauri::command]
pub async fn create_playlist(
    provider_id: String,
    title: String,
    description: Option<String>,
    private: Option<bool>,
    state: State<'_, DesktopState>,
) -> Result<PlaylistSummary, String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err("歌单名称不能为空".to_owned());
    }
    let mut params = json!({
        "title": trimmed,
        "private": private.unwrap_or(false),
    });
    if let Some(desc) = description
        && !desc.trim().is_empty()
    {
        params["description"] = json!(desc.trim());
    }
    let (_, result) = invoke_library_op(&state, &provider_id, "playlist.create", params).await?;
    parse_plugin_playlist(&provider_id, &result)
        .ok_or_else(|| "服务端未返回新建歌单的有效标识".to_owned())
}

#[tauri::command]
pub async fn update_playlist(
    provider_id: String,
    playlist_id: String,
    title: String,
    description: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err("歌单名称不能为空".to_owned());
    }
    let (_, _) = invoke_library_op(
        &state,
        &provider_id,
        "playlist.update",
        json!({
            "playlistId": playlist_id,
            "title": trimmed,
            "description": description.unwrap_or_default(),
        }),
    )
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn delete_playlist(
    provider_id: String,
    playlist_id: String,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, _) = invoke_library_op(
        &state,
        &provider_id,
        "playlist.delete",
        json!({ "playlistId": playlist_id }),
    )
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn playlist_add_tracks(
    provider_id: String,
    playlist_id: String,
    track_ids: Vec<String>,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, _) = invoke_library_op(
        &state,
        &provider_id,
        "playlist.addTracks",
        json!({ "playlistId": playlist_id, "trackIds": track_ids }),
    )
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn playlist_remove_tracks(
    provider_id: String,
    playlist_id: String,
    track_ids: Vec<String>,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, _) = invoke_library_op(
        &state,
        &provider_id,
        "playlist.removeTracks",
        json!({ "playlistId": playlist_id, "trackIds": track_ids }),
    )
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn playlist_reorder_tracks(
    provider_id: String,
    playlist_id: String,
    track_ids: Vec<String>,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, _) = invoke_library_op(
        &state,
        &provider_id,
        "playlist.reorderTracks",
        json!({ "playlistId": playlist_id, "trackIds": track_ids }),
    )
    .await?;
    Ok(true)
}
