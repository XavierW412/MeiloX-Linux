//! Lock-free Tauri IPC commands for R2 Home/Discovery (`D10`), 4-Type Search & Details (`D11`),
//! Recent Songs/Stats/Podcasts (`D12`), and Track Qualities/Alternate Versions (`P11`).

use meilox_core::{
    DEFAULT_LIBRARY_PAGE_SIZE, parse_album_detail, parse_artist_detail,
    parse_daily_recommendations, parse_feed_page, parse_listening_stats_summary,
    parse_plugin_playlist, parse_plugin_track, parse_podcast_detail, parse_podcast_home,
    parse_podcast_summary, parse_recent_songs, parse_resolved_link, parse_search_results_page,
};
use meilox_model::{
    AlbumDetailSnapshot, ArtistDetailSnapshot, DailyRecommendationsPage, FeedPage,
    ListeningStatsSummary, PlaylistSummary, PodcastDetailData, PodcastHomeData, PodcastSummary,
    RecentSongRecord, ResolvedLinkTarget, SearchResultsPage, Track,
};
use serde_json::{Value, json};
use tauri::State;

use crate::DesktopState;
use crate::library::{invoke_feature_op, invoke_library_op};

#[tauri::command]
pub async fn get_home_feed(
    provider_id: String,
    refresh: Option<bool>,
    state: State<'_, DesktopState>,
) -> Result<FeedPage, String> {
    let (_, result) = invoke_library_op(
        &state,
        &provider_id,
        "feed.home",
        json!({ "refresh": refresh.unwrap_or(false) }),
    )
    .await?;
    Ok(parse_feed_page(&provider_id, &result))
}

#[tauri::command]
pub async fn get_discover_feed(
    provider_id: String,
    category_id: Option<String>,
    cursor: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<FeedPage, String> {
    let mut params = json!({});
    if let Some(cat) = category_id
        && !cat.trim().is_empty()
    {
        params["categoryId"] = json!(cat);
    }
    if let Some(cur) = cursor
        && !cur.trim().is_empty()
    {
        params["cursor"] = json!(cur);
    }
    let (_, result) = invoke_library_op(&state, &provider_id, "feed.discover", params).await?;
    Ok(parse_feed_page(&provider_id, &result))
}

#[tauri::command]
pub async fn get_daily_songs(
    provider_id: String,
    state: State<'_, DesktopState>,
) -> Result<DailyRecommendationsPage, String> {
    let (_, result) =
        invoke_feature_op(&state, &provider_id, "discovery", "dailySongs", json!({})).await?;
    Ok(parse_daily_recommendations(&provider_id, &result))
}

#[tauri::command]
pub async fn get_discovery_toplists(
    provider_id: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<PlaylistSummary>, String> {
    let (_, result) =
        invoke_feature_op(&state, &provider_id, "discovery", "topLists", json!({})).await?;
    let arr = result
        .as_array()
        .or_else(|| result.get("items").and_then(Value::as_array))
        .or_else(|| result.get("playlists").and_then(Value::as_array));
    Ok(arr.map_or_default(|list| {
        list.iter()
            .filter_map(|v| parse_plugin_playlist(&provider_id, v))
            .collect()
    }))
}

#[tauri::command]
pub async fn get_personal_radio(
    provider_id: String,
    mode: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<Vec<Track>, String> {
    let mut params = json!({});
    if let Some(m) = mode
        && !m.trim().is_empty()
    {
        params["mode"] = json!(m);
    }
    let (_, result) =
        invoke_feature_op(&state, &provider_id, "discovery", "personalRadio", params).await?;
    let arr = result
        .as_array()
        .or_else(|| result.get("tracks").and_then(Value::as_array))
        .or_else(|| result.get("items").and_then(Value::as_array));
    Ok(arr.map_or_default(|list| {
        list.iter()
            .filter_map(|v| parse_plugin_track(&provider_id, v))
            .collect()
    }))
}

#[tauri::command]
pub async fn get_intelligence_tracks(
    provider_id: String,
    track_id: String,
    playlist_id: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<Track>, String> {
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "discovery",
        "intelligence",
        json!({ "trackId": track_id, "playlistId": playlist_id }),
    )
    .await?;
    let arr = result
        .as_array()
        .or_else(|| result.get("tracks").and_then(Value::as_array))
        .or_else(|| result.get("items").and_then(Value::as_array));
    Ok(arr.map_or_default(|list| {
        list.iter()
            .filter_map(|v| parse_plugin_track(&provider_id, v))
            .collect()
    }))
}

#[tauri::command]
pub async fn search_catalog(
    provider_id: String,
    query: String,
    search_type: Option<String>,
    offset: Option<u32>,
    limit: Option<u32>,
    cursor: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<SearchResultsPage, String> {
    let stype = search_type
        .as_deref()
        .filter(|s| matches!(*s, "track" | "playlist" | "album" | "artist"))
        .unwrap_or("track")
        .to_owned();
    let trimmed = query.trim();
    let off = offset.unwrap_or(0);
    let lim = limit.unwrap_or(DEFAULT_LIBRARY_PAGE_SIZE).clamp(1, 100);
    if trimmed.is_empty() {
        return Ok(SearchResultsPage {
            search_type: stype,
            tracks: Vec::new(),
            playlists: Vec::new(),
            albums: Vec::new(),
            artists: Vec::new(),
            has_more: false,
            next_cursor: None,
            next_offset: 0,
            pagination_warning: None,
        });
    }
    if provider_id == "local" {
        let q = trimmed.to_owned();
        let tracks = crate::with_facade(&state, move |guard| {
            guard
                .search_source("local", &q, off, lim)
                .map_err(|e| e.to_string())
        })
        .await?;
        let next_offset = off.saturating_add(u32::try_from(tracks.len()).unwrap_or(0));
        return Ok(SearchResultsPage {
            search_type: "track".to_owned(),
            tracks,
            playlists: Vec::new(),
            albums: Vec::new(),
            artists: Vec::new(),
            has_more: false,
            next_cursor: None,
            next_offset,
            pagination_warning: None,
        });
    }

    let mut params = json!({
        "query": trimmed,
        "type": stype,
        "offset": off,
        "limit": lim,
    });
    if let Some(cur) = &cursor
        && !cur.trim().is_empty()
    {
        params["cursor"] = json!(cur);
    }
    let (_, result) = invoke_library_op(&state, &provider_id, "catalog.search", params).await?;
    Ok(parse_search_results_page(
        &provider_id,
        &stype,
        &result,
        off,
        cursor.as_deref(),
    ))
}

#[tauri::command]
pub async fn get_search_hot(
    provider_id: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<String>, String> {
    let (_, result) =
        invoke_feature_op(&state, &provider_id, "discovery", "searchHot", json!({})).await?;
    let arr = result
        .as_array()
        .or_else(|| result.get("items").and_then(Value::as_array));
    Ok(arr.map_or_default(|list| {
        list.iter()
            .filter_map(|v| {
                v.as_str()
                    .or_else(|| v.get("word").and_then(Value::as_str))
                    .or_else(|| v.get("searchWord").and_then(Value::as_str))
                    .or_else(|| v.get("keyword").and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .collect()
    }))
}

#[tauri::command]
pub async fn get_search_suggestions(
    provider_id: String,
    query: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<String>, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "discovery",
        "searchSuggestions",
        json!({ "query": trimmed }),
    )
    .await?;
    let arr = result
        .as_array()
        .or_else(|| result.get("items").and_then(Value::as_array))
        .or_else(|| result.get("suggestions").and_then(Value::as_array));
    Ok(arr.map_or_default(|list| {
        list.iter()
            .filter_map(|v| {
                v.as_str()
                    .or_else(|| v.get("keyword").and_then(Value::as_str))
                    .or_else(|| v.get("text").and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .collect()
    }))
}

#[tauri::command]
pub async fn get_album_detail(
    provider_id: String,
    album_id: String,
    state: State<'_, DesktopState>,
) -> Result<AlbumDetailSnapshot, String> {
    let (_, album_val) = invoke_library_op(
        &state,
        &provider_id,
        "album.get",
        json!({ "albumId": album_id }),
    )
    .await?;
    let has_embedded = album_val
        .get("tracks")
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty());
    let tracks_val = if has_embedded {
        None
    } else {
        invoke_library_op(
            &state,
            &provider_id,
            "album.tracks",
            json!({ "albumId": album_id, "offset": 0, "limit": 100 }),
        )
        .await
        .ok()
        .map(|(_, v)| v)
    };
    Ok(parse_album_detail(
        &provider_id,
        &album_id,
        &album_val,
        tracks_val.as_ref(),
    ))
}

#[tauri::command]
pub async fn get_artist_detail(
    provider_id: String,
    artist_id: String,
    state: State<'_, DesktopState>,
) -> Result<ArtistDetailSnapshot, String> {
    let (_, artist_val) = invoke_library_op(
        &state,
        &provider_id,
        "artist.get",
        json!({ "artistId": artist_id }),
    )
    .await?;
    let tracks_val = invoke_library_op(
        &state,
        &provider_id,
        "artist.tracks",
        json!({ "artistId": artist_id, "offset": 0, "limit": 30 }),
    )
    .await
    .ok()
    .map(|(_, v)| v);
    let albums_val = invoke_library_op(
        &state,
        &provider_id,
        "artist.albums",
        json!({ "artistId": artist_id, "offset": 0, "limit": 30 }),
    )
    .await
    .ok()
    .map(|(_, v)| v);
    Ok(parse_artist_detail(
        &provider_id,
        &artist_id,
        &artist_val,
        tracks_val.as_ref(),
        albums_val.as_ref(),
    ))
}

#[tauri::command]
pub async fn resolve_share_link(
    provider_id: String,
    url: String,
    state: State<'_, DesktopState>,
) -> Result<Option<ResolvedLinkTarget>, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let (_, result) = invoke_library_op(
        &state,
        &provider_id,
        "links.resolve",
        json!({ "url": trimmed }),
    )
    .await?;
    Ok(parse_resolved_link(&provider_id, &result))
}

#[tauri::command]
pub async fn get_recent_songs(
    provider_id: String,
    limit: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<Vec<RecentSongRecord>, String> {
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "stats",
        "recentSongs",
        json!({ "limit": limit.unwrap_or(50).clamp(1, 200) }),
    )
    .await?;
    Ok(parse_recent_songs(&provider_id, &result))
}

#[tauri::command]
pub async fn get_listening_stats(
    provider_id: String,
    period: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<Option<ListeningStatsSummary>, String> {
    let p = period.unwrap_or_else(|| "Week".to_owned());
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "stats",
        "listeningStatsReport",
        json!({ "period": p }),
    )
    .await?;
    Ok(parse_listening_stats_summary(&result))
}

#[tauri::command]
pub async fn report_playback_history(
    provider_id: String,
    track_id: String,
    duration_sec: u64,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    // 历史记录上报仅在用户开启偏好时触发，失败绝不阻断听歌。
    let _ = invoke_feature_op(
        &state,
        &provider_id,
        "history",
        "recordPlaybackDuration",
        json!({ "trackId": track_id, "durationSeconds": duration_sec }),
    )
    .await;
    Ok(true)
}

#[tauri::command]
pub async fn get_podcast_home(
    provider_id: String,
    state: State<'_, DesktopState>,
) -> Result<PodcastHomeData, String> {
    let (_, result) =
        invoke_feature_op(&state, &provider_id, "podcasts", "podcastHome", json!({})).await?;
    Ok(parse_podcast_home(&provider_id, &result))
}

#[tauri::command]
pub async fn get_subscribed_podcasts(
    provider_id: String,
    offset: Option<u32>,
    limit: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<Vec<PodcastSummary>, String> {
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "podcasts",
        "subscribedPodcasts",
        json!({ "offset": offset.unwrap_or(0), "limit": limit.unwrap_or(30) }),
    )
    .await?;
    let arr = result
        .get("podcasts")
        .or_else(|| result.get("items"))
        .and_then(Value::as_array)
        .or_else(|| result.as_array());
    Ok(arr.map_or_default(|list| {
        list.iter()
            .filter_map(|p| parse_podcast_summary(&provider_id, p))
            .collect()
    }))
}

#[tauri::command]
pub async fn get_podcast_detail(
    provider_id: String,
    podcast_id: String,
    offset: Option<u32>,
    limit: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<PodcastDetailData, String> {
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "podcasts",
        "podcastDetail",
        json!({ "id": podcast_id, "offset": offset.unwrap_or(0), "limit": limit.unwrap_or(30) }),
    )
    .await?;
    Ok(parse_podcast_detail(&provider_id, &podcast_id, &result))
}

#[tauri::command]
pub async fn set_podcast_subscribed(
    provider_id: String,
    podcast_id: String,
    subscribed: bool,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, _) = invoke_feature_op(
        &state,
        &provider_id,
        "podcasts",
        "setPodcastSubscribed",
        json!({ "id": podcast_id, "subscribed": subscribed }),
    )
    .await?;
    Ok(subscribed)
}

#[tauri::command]
pub async fn get_track_qualities(
    provider_id: String,
    track_id: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<String>, String> {
    let (_, result) = invoke_library_op(
        &state,
        &provider_id,
        "playback.qualities",
        json!({ "trackId": track_id }),
    )
    .await?;
    let arr = result
        .get("items")
        .and_then(Value::as_array)
        .or_else(|| result.as_array());
    Ok(arr.map_or_default(|list| {
        list.iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    }))
}

#[tauri::command]
pub async fn get_alternate_versions(
    provider_id: String,
    track_id: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<Track>, String> {
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "playback",
        "alternateVersion",
        json!({ "trackId": track_id }),
    )
    .await?;
    let arr = result
        .as_array()
        .or_else(|| result.get("items").and_then(Value::as_array))
        .or_else(|| result.get("tracks").and_then(Value::as_array));
    Ok(arr.map_or_default(|list| {
        list.iter()
            .filter_map(|v| parse_plugin_track(&provider_id, v))
            .collect()
    }))
}
