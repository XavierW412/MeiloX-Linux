//! Personal library, playlist detail, batch track hydration, and pagination guards (`L10`).
//!
//! All network/QuickJS execution happens strictly outside `AppFacade` mutex via
//! `PreparedPluginInvocation` + `execute_prepared_invocation`.

use std::collections::{BTreeMap, HashMap, HashSet};

use meilox_model::{
    AlbumCredit, ArtistCredit, HydratedTrackSlice, PlaylistDetailSnapshot, PlaylistPage,
    PlaylistSummary, Track, TrackPage,
};
use meilox_plugin::InvocationStep;
use serde_json::{Value, json};

use crate::{
    AppFacade, CoreError, PreparedPluginInvocation, execute_prepared_invocation,
    plugin_error_to_core_error,
};

pub const DEFAULT_LIBRARY_PAGE_SIZE: u32 = 30;
pub const MAX_CATALOG_BATCH_SIZE: u32 = 1000;

/// Extracts an opaque string ID from either a JSON string or integer without numeric coercion loss.
fn opaque_id(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(s) => {
            let trimmed = s.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        }
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Parses a single `Track` object returned by a `.meisource` plugin.
pub fn parse_plugin_track(provider_id: &str, value: &Value) -> Option<Track> {
    let obj = value.as_object()?;
    let track_id = opaque_id(obj.get("trackId").or_else(|| obj.get("id")))?;
    let title = obj
        .get("title")
        .or_else(|| obj.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_owned();

    let artists = obj
        .get("artists")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|item| match item {
                    Value::String(name) if !name.trim().is_empty() => Some(ArtistCredit {
                        name: name.trim().to_owned(),
                        artist_id: None,
                    }),
                    Value::Object(map) => {
                        let name = map
                            .get("name")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())?
                            .to_owned();
                        Some(ArtistCredit {
                            name,
                            artist_id: opaque_id(map.get("artistId").or_else(|| map.get("id"))),
                        })
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        });

    let album = match obj.get("album") {
        Some(Value::String(title)) if !title.trim().is_empty() => Some(AlbumCredit {
            title: title.trim().to_owned(),
            album_id: None,
        }),
        Some(Value::Object(map)) => map
            .get("title")
            .or_else(|| map.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|t| AlbumCredit {
                title: t.to_owned(),
                album_id: opaque_id(map.get("albumId").or_else(|| map.get("id"))),
            }),
        _ => None,
    };

    let duration_ms = obj.get("durationMs").and_then(Value::as_u64).unwrap_or(0);
    let artwork_uri = obj
        .get("artworkUrl")
        .or_else(|| obj.get("coverUrl"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let explicit = obj
        .get("explicit")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    Some(Track {
        provider_id: provider_id.to_owned(),
        track_id,
        title,
        artists,
        album,
        duration_ms,
        artwork_uri,
        quality_label: None,
        explicit,
        local_path: None,
    })
}

/// Parses a `Playlist` summary returned by `library.createdPlaylists`, `library.savedPlaylists`,
/// or `playlist.get`. Never guesses liked status by localized playlist name.
pub fn parse_plugin_playlist(provider_id: &str, value: &Value) -> Option<PlaylistSummary> {
    let obj = value.as_object()?;
    let playlist_id = opaque_id(obj.get("playlistId").or_else(|| obj.get("id")))?;
    let title = obj
        .get("title")
        .or_else(|| obj.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_owned();
    let artwork_uri = obj
        .get("artworkUrl")
        .or_else(|| obj.get("coverUrl"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let creator_name = obj
        .get("creatorName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let track_count = obj.get("trackCount").and_then(Value::as_u64);
    let description = obj
        .get("description")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let play_count = obj.get("playCount").and_then(Value::as_u64);
    let editable_actions = obj
        .get("editableActions")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        });
    let is_liked_playlist = obj
        .get("isLikedPlaylist")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    Some(PlaylistSummary {
        provider_id: provider_id.to_owned(),
        playlist_id,
        title,
        artwork_uri,
        creator_name,
        track_count,
        description,
        play_count,
        editable_actions,
        is_liked_playlist,
    })
}

fn parse_ordered_track_ids(obj: &serde_json::Map<String, Value>) -> Vec<String> {
    obj.get("trackIds")
        .and_then(Value::as_array)
        .map_or_default(|arr| arr.iter().filter_map(|v| opaque_id(Some(v))).collect())
}

fn normalize_cursor(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Enforces pagination loop guards: duplicate cursor, empty page claiming `hasMore`,
/// or non-advancing offset stop paging cleanly and surface a retryable warning.
pub fn guard_pagination(
    item_count: usize,
    offset: u32,
    raw_has_more: bool,
    prev_cursor: Option<&str>,
    raw_next_cursor: Option<String>,
) -> (bool, Option<String>, u32, Option<String>) {
    let next_offset = offset.saturating_add(u32::try_from(item_count).unwrap_or(u32::MAX));
    if !raw_has_more {
        return (false, None, next_offset, None);
    }
    if item_count == 0 {
        return (
            false,
            None,
            offset,
            Some("服务端返回空页但声称仍有下一页，已停止自动翻页，可重试当前页".to_owned()),
        );
    }
    if let (Some(prev), Some(next)) = (prev_cursor, raw_next_cursor.as_deref())
        && prev == next
    {
        return (
            false,
            None,
            next_offset,
            Some("服务端返回了重复的分页游标，已防止死循环，可重试".to_owned()),
        );
    }
    if raw_next_cursor.is_none() && next_offset <= offset {
        return (
            false,
            None,
            offset,
            Some("分页偏移未推进，已停止翻页，可重试当前页".to_owned()),
        );
    }
    (true, raw_next_cursor, next_offset, None)
}

/// Parses `library.createdPlaylists` or `library.savedPlaylists` page response.
pub fn parse_playlist_page(
    provider_id: &str,
    result: &Value,
    offset: u32,
    prev_cursor: Option<&str>,
) -> PlaylistPage {
    let items_val = result
        .get("items")
        .or_else(|| result.get("playlists"))
        .and_then(Value::as_array)
        .or_else(|| result.as_array());
    let items: Vec<PlaylistSummary> = items_val.map_or_default(|arr| {
        arr.iter()
            .filter_map(|v| parse_plugin_playlist(provider_id, v))
            .collect()
    });
    let raw_has_more = result
        .get("hasMore")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let raw_next_cursor = normalize_cursor(result.get("nextCursor"));
    let (has_more, next_cursor, next_offset, warning) = guard_pagination(
        items.len(),
        offset,
        raw_has_more,
        prev_cursor,
        raw_next_cursor,
    );

    PlaylistPage {
        items,
        has_more,
        next_cursor,
        next_offset,
        pagination_warning: warning,
    }
}

/// Parses `library.likedTracks`, supporting BOTH `Page<Track>` and `PlaylistSnapshot`.
pub fn parse_liked_tracks_response(
    provider_id: &str,
    result: &Value,
    offset: u32,
    prev_cursor: Option<&str>,
) -> TrackPage {
    // 兼容 PlaylistSnapshot（携带完整有序 trackIds 与首批已补全 tracks）
    if let Some(obj) = result.as_object()
        && (obj.contains_key("playlistId") || obj.contains_key("trackIds"))
    {
        let mut playlist = parse_plugin_playlist(provider_id, result);
        if let Some(pl) = &mut playlist {
            pl.is_liked_playlist = true;
        }
        let track_ids = parse_ordered_track_ids(obj);
        let items: Vec<Track> = obj
            .get("tracks")
            .and_then(Value::as_array)
            .map_or_default(|arr| {
                arr.iter()
                    .filter_map(|v| parse_plugin_track(provider_id, v))
                    .collect()
            });
        let total = if track_ids.is_empty() {
            playlist.as_ref().and_then(|p| p.track_count)
        } else {
            Some(u64::try_from(track_ids.len()).unwrap_or(u64::MAX))
        };
        let next_offset = u32::try_from(items.len()).unwrap_or(u32::MAX);
        let has_more = !track_ids.is_empty() && items.len() < track_ids.len();
        return TrackPage {
            items,
            track_ids,
            total_count: total,
            has_more,
            next_cursor: None,
            next_offset,
            playlist,
            pagination_warning: None,
        };
    }

    // 标准 Page<Track> 路径
    let items: Vec<Track> = result
        .get("items")
        .or_else(|| result.get("tracks"))
        .and_then(Value::as_array)
        .or_else(|| result.as_array())
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|v| parse_plugin_track(provider_id, v))
                .collect()
        });
    let raw_has_more = result
        .get("hasMore")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let raw_next_cursor = normalize_cursor(result.get("nextCursor"));
    let (has_more, next_cursor, next_offset, warning) = guard_pagination(
        items.len(),
        offset,
        raw_has_more,
        prev_cursor,
        raw_next_cursor,
    );

    TrackPage {
        items,
        track_ids: Vec::new(),
        total_count: result.get("totalCount").and_then(Value::as_u64),
        has_more,
        next_cursor,
        next_offset,
        playlist: None,
        pagination_warning: warning,
    }
}

/// Parses `playlist.get` into a complete `PlaylistDetailSnapshot` preserving full ordered
/// `trackIds` (including duplicates) and aligning any initial hydrated `tracks` by index.
pub fn parse_playlist_detail(
    provider_id: &str,
    playlist_id: &str,
    result: &Value,
    supports_catalog_batch: bool,
    catalog_batch_size: u32,
) -> Result<PlaylistDetailSnapshot, CoreError> {
    let obj = result
        .as_object()
        .ok_or_else(|| CoreError::Playback("歌单详情返回格式无效".into()))?;
    let mut playlist = parse_plugin_playlist(provider_id, result).unwrap_or(PlaylistSummary {
        provider_id: provider_id.to_owned(),
        playlist_id: playlist_id.to_owned(),
        title: "歌单".to_owned(),
        artwork_uri: None,
        creator_name: None,
        track_count: None,
        description: None,
        play_count: None,
        editable_actions: Vec::new(),
        is_liked_playlist: false,
    });

    let track_ids = parse_ordered_track_ids(obj);
    let initial_tracks: Vec<Track> =
        obj.get("tracks")
            .and_then(Value::as_array)
            .map_or_default(|arr| {
                arr.iter()
                    .filter_map(|v| parse_plugin_track(provider_id, v))
                    .collect()
            });

    let (aligned_tracks, has_more_paged_tracks) = if track_ids.is_empty() {
        let count = initial_tracks.len();
        let total = playlist.track_count.unwrap_or(0);
        let more = total > u64::try_from(count).unwrap_or(u64::MAX);
        (initial_tracks.into_iter().map(Some).collect(), more)
    } else {
        if playlist.track_count.is_none() {
            playlist.track_count = Some(u64::try_from(track_ids.len()).unwrap_or(u64::MAX));
        }
        // 只保留首批索引对应位置的数据，不提前把万首未补全槽位塞满重复对象；
        // 按原索引回填初始已补全歌曲，重复曲目各自保留独立槽位。
        let by_id: HashMap<String, Track> = initial_tracks
            .into_iter()
            .map(|t| (t.track_id.clone(), t))
            .collect();
        let initial_window = track_ids.len().min(DEFAULT_LIBRARY_PAGE_SIZE as usize);
        let mut aligned = Vec::with_capacity(initial_window);
        for id in track_ids.iter().take(initial_window) {
            aligned.push(by_id.get(id).cloned());
        }
        (aligned, false)
    };

    Ok(PlaylistDetailSnapshot {
        playlist,
        track_ids,
        tracks: aligned_tracks,
        unavailable_indices: Vec::new(),
        supports_catalog_batch,
        catalog_batch_size: catalog_batch_size.clamp(1, MAX_CATALOG_BATCH_SIZE),
        has_more_paged_tracks,
        next_cursor: normalize_cursor(obj.get("nextCursor")),
    })
}

/// Extracts tracks from a `catalog.tracks` response (`Track[]`, `{tracks: Track[]}`, or `{items: Track[]}`).
pub fn parse_catalog_tracks_result(provider_id: &str, result: &Value) -> Vec<Track> {
    let arr = result
        .as_array()
        .or_else(|| result.get("tracks").and_then(Value::as_array))
        .or_else(|| result.get("items").and_then(Value::as_array));
    arr.map_or_default(|list| {
        list.iter()
            .filter_map(|v| parse_plugin_track(provider_id, v))
            .collect()
    })
}

/// Hydrates a requested slice of `track_ids[offset..offset+limit]` via lock-free `catalog.tracks`
/// in chunks no larger than `batch_size`. Preserves duplicate positions and reports missing indices.
pub fn hydrate_slice_via_catalog_tracks(
    prepared: &PreparedPluginInvocation,
    track_ids: &[String],
    offset: u32,
    limit: u32,
    batch_size: u32,
) -> Result<(HydratedTrackSlice, Option<BTreeMap<String, String>>), CoreError> {
    let start = usize::try_from(offset).unwrap_or(usize::MAX);
    if start >= track_ids.len() {
        return Ok((
            HydratedTrackSlice {
                offset,
                tracks: Vec::new(),
                unavailable_indices: Vec::new(),
                has_more: false,
                next_cursor: None,
                next_offset: u32::try_from(track_ids.len()).unwrap_or(u32::MAX),
                pagination_warning: None,
            },
            None,
        ));
    }
    let slice_len = usize::try_from(limit.max(1)).unwrap_or(30);
    let end = start.saturating_add(slice_len).min(track_ids.len());
    let target_ids = &track_ids[start..end];

    // 仅对发往后端的查询 ID 去重，回填时严格按 target_ids 原始顺序保留合法重复曲目。
    let mut seen = HashSet::new();
    let unique_ids: Vec<&str> = target_ids
        .iter()
        .map(String::as_str)
        .filter(|id| seen.insert(*id))
        .collect();

    let chunk_size = usize::try_from(batch_size.clamp(1, MAX_CATALOG_BATCH_SIZE)).unwrap_or(30);
    let mut resolved: HashMap<String, Track> = HashMap::new();
    let mut latest_storage: Option<BTreeMap<String, String>> = None;

    for chunk in unique_ids.chunks(chunk_size) {
        let step = execute_prepared_invocation(prepared, &json!({ "trackIds": chunk }))?;
        match step {
            InvocationStep::Completed {
                result,
                updated_storage,
                ..
            } => {
                if updated_storage.is_some() {
                    latest_storage = updated_storage;
                }
                for track in parse_catalog_tracks_result(&prepared.provider_id, &result) {
                    resolved.insert(track.track_id.clone(), track);
                }
            }
            InvocationStep::PluginError { error, .. } => {
                return Err(plugin_error_to_core_error(&error));
            }
            InvocationStep::HostEffect { .. } => {
                return Err(CoreError::Playback(
                    "批量补全歌曲元数据触发了未支持的宿主效果".into(),
                ));
            }
        }
    }

    let mut aligned = Vec::with_capacity(target_ids.len());
    let mut unavailable_indices = Vec::new();
    for (rel_idx, id) in target_ids.iter().enumerate() {
        if let Some(track) = resolved.get(id) {
            aligned.push(Some(track.clone()));
        } else {
            aligned.push(None);
            unavailable_indices.push(start + rel_idx);
        }
    }

    let next_offset = u32::try_from(end).unwrap_or(u32::MAX);
    Ok((
        HydratedTrackSlice {
            offset,
            tracks: aligned,
            unavailable_indices,
            has_more: end < track_ids.len(),
            next_cursor: None,
            next_offset,
            pagination_warning: None,
        },
        latest_storage,
    ))
}

/// Parses a `playlist.tracks` fallback page into a `HydratedTrackSlice`.
pub fn parse_playlist_tracks_fallback(
    provider_id: &str,
    result: &Value,
    offset: u32,
    prev_cursor: Option<&str>,
) -> HydratedTrackSlice {
    let items: Vec<Track> = result
        .get("items")
        .or_else(|| result.get("tracks"))
        .and_then(Value::as_array)
        .or_else(|| result.as_array())
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|v| parse_plugin_track(provider_id, v))
                .collect()
        });
    let raw_has_more = result
        .get("hasMore")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let raw_next_cursor = normalize_cursor(result.get("nextCursor"));
    let (has_more, next_cursor, next_offset, warning) = guard_pagination(
        items.len(),
        offset,
        raw_has_more,
        prev_cursor,
        raw_next_cursor,
    );

    HydratedTrackSlice {
        offset,
        tracks: items.into_iter().map(Some).collect(),
        unavailable_indices: Vec::new(),
        has_more,
        next_cursor,
        next_offset,
        pagination_warning: warning,
    }
}

impl AppFacade {
    /// Returns catalog batch metadata capabilities for an enabled provider.
    pub fn provider_catalog_batch_info(&self, provider_id: &str) -> Result<(bool, u32), CoreError> {
        let summary = self.resolve_enabled_source(provider_id)?;
        let pkg = meilox_plugin::load_installed_package(&self.plugins_dir(), &summary.package_id)?;
        let supports_batch = pkg
            .manifest
            .capabilities
            .iter()
            .any(|c| c == "catalog.tracks");
        let batch_size = pkg
            .manifest
            .catalog_batch_size
            .unwrap_or(DEFAULT_LIBRARY_PAGE_SIZE)
            .clamp(1, MAX_CATALOG_BATCH_SIZE);
        Ok((supports_batch, batch_size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meilox_plugin::{InvocationContext, inspect_meisource_bytes, pack_meisource_bytes};

    #[test]
    fn guards_pagination_empty_page_duplicate_cursor_and_clean_end() {
        let (more, _, _, warn) = guard_pagination(0, 30, true, None, None);
        assert!(!more);
        assert!(warn.is_some());

        let (more2, _, _, warn2) =
            guard_pagination(10, 30, true, Some("cur-1"), Some("cur-1".into()));
        assert!(!more2);
        assert!(warn2.is_some());

        let (more3, cur3, next3, warn3) = guard_pagination(30, 0, true, None, Some("cur-2".into()));
        assert!(more3);
        assert_eq!(cur3.as_deref(), Some("cur-2"));
        assert_eq!(next3, 30);
        assert!(warn3.is_none());

        let (more4, cur4, next4, warn4) = guard_pagination(12, 30, false, Some("cur-2"), None);
        assert!(!more4);
        assert!(cur4.is_none());
        assert_eq!(next4, 42);
        assert!(warn4.is_none());
    }

    #[test]
    fn parses_liked_tracks_as_both_page_and_playlist_snapshot() {
        let snapshot_json = json!({
            "playlistId": "0012345",
            "title": "My Favorites",
            "trackIds": ["001", "002", "001"],
            "tracks": [
                { "trackId": "001", "title": "Song A", "artists": ["Artist A"], "durationMs": 180_000 }
            ]
        });
        let parsed = parse_liked_tracks_response("netease", &snapshot_json, 0, None);
        assert_eq!(parsed.track_ids, vec!["001", "002", "001"]);
        assert_eq!(parsed.items.len(), 1);
        assert!(parsed.has_more);
        assert_eq!(parsed.playlist.as_ref().unwrap().playlist_id, "0012345");
        assert!(parsed.playlist.as_ref().unwrap().is_liked_playlist);

        let page_json = json!({
            "items": [
                { "trackId": "99", "title": "Song B", "artists": [{"name": "B", "artistId": "a1"}], "album": {"title": "Alb", "albumId": "al1"}, "durationMs": 200_000 }
            ],
            "hasMore": true,
            "nextCursor": "c2"
        });
        let parsed_page = parse_liked_tracks_response("netease", &page_json, 0, None);
        assert_eq!(parsed_page.track_ids.len(), 0);
        assert_eq!(parsed_page.items.len(), 1);
        assert_eq!(parsed_page.items[0].track_id, "99");
        assert!(parsed_page.has_more);
        assert_eq!(parsed_page.next_cursor.as_deref(), Some("c2"));
    }

    #[test]
    fn hydrates_10000_track_playlist_tail_preserving_duplicates_and_marking_unavailable() {
        let manifest = json!({
            "id": "org.example.bigpl",
            "providerId": "bigpl",
            "name": "Big Playlist Mock",
            "author": "Test",
            "version": "1.0.0",
            "apiVersion": 2,
            "entry": "index.js",
            "capabilities": ["playlist.get", "catalog.tracks"],
            "catalogBatchSize": 10,
            "permissions": { "network": [], "storage": false }
        })
        .to_string();
        let script = r"
globalThis.sourcePlugin = {
  'catalog.tracks': function(params) {
    var ids = params.trackIds || [];
    var out = [];
    for (var i = 0; i < ids.length; i++) {
      if (ids[i] === 'missing-9998') continue;
      out.push({
        trackId: ids[i],
        title: 'Track ' + ids[i],
        artists: ['Artist'],
        durationMs: 120000
      });
    }
    return { result: out };
  }
};
";
        let bytes = pack_meisource_bytes(&manifest, script).expect("pack");
        let pkg = inspect_meisource_bytes(&bytes).expect("inspect");

        // 10,000-track synthetic playlist with duplicate ID at 9995 & 9996 and missing ID at 9998.
        let mut ids: Vec<String> = (0..10_000).map(|i| format!("t-{i:05}")).collect();
        ids[9996] = ids[9995].clone();
        ids[9998] = "missing-9998".to_owned();

        let detail_json = json!({
            "playlistId": "pl-big",
            "title": "10K Playlist",
            "creatorName": "Tester",
            "trackIds": ids,
            "tracks": [{ "trackId": "t-00000", "title": "Track t-00000", "artists": ["Artist"], "durationMs": 120_000 }]
        });
        let detail = parse_playlist_detail("bigpl", "pl-big", &detail_json, true, 10).unwrap();
        assert_eq!(detail.track_ids.len(), 10_000);
        assert_eq!(detail.tracks.len(), 30);
        assert!(detail.tracks[0].is_some());

        let prepared = PreparedPluginInvocation {
            package_id: "org.example.bigpl".into(),
            provider_id: "bigpl".into(),
            source_revision: 1,
            session_epoch: 1,
            account_scope: "acct:1".into(),
            operation: "catalog.tracks".into(),
            is_read_only: true,
            package: pkg,
            context: InvocationContext {
                config: BTreeMap::new(),
                storage: BTreeMap::new(),
                read_only_storage: true,
                account_user_id: Some("1".into()),
            },
        };

        let (slice, _) =
            hydrate_slice_via_catalog_tracks(&prepared, &detail.track_ids, 9975, 25, 10)
                .expect("hydrate tail");
        assert_eq!(slice.tracks.len(), 25);
        assert!(!slice.has_more);
        assert_eq!(slice.next_offset, 10_000);
        // Duplicate at 9995 (rel 20) and 9996 (rel 21) both hydrated!
        assert_eq!(
            slice.tracks[20].as_ref().unwrap().track_id,
            slice.tracks[21].as_ref().unwrap().track_id
        );
        // Missing at 9998 (rel 23) marked unavailable!
        assert!(slice.tracks[23].is_none());
        assert_eq!(slice.unavailable_indices, vec![9998]);
    }
}
