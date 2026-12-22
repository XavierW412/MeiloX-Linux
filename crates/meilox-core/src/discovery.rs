//! Parsers and domain helpers for R2 personal collections (`L11`/`L12`),
//! home/discovery feeds & 4-type search (`D10`/`D11`), and recent songs/stats/podcasts (`D12`).

use std::collections::BTreeMap;

use meilox_model::{
    AccountProfileDetail, AlbumDetailSnapshot, AlbumPage, AlbumSummary, ArtistCredit,
    ArtistDetailSnapshot, ArtistPage, ArtistSummary, DailyRecommendationsPage, FeedCardItem,
    FeedCategory, FeedPage, FeedSection, ListeningStatsSummary, PodcastDetailData, PodcastHomeData,
    PodcastProgramItem, PodcastSummary, RecentSongRecord, ResolvedLinkTarget, SearchResultsPage,
    Track,
};
use serde_json::Value;

use crate::library::{guard_pagination, parse_plugin_playlist, parse_plugin_track};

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

fn opt_str(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for &k in keys {
        if let Some(s) = obj
            .get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            return Some(s.to_owned());
        }
    }
    None
}

fn parse_artists_field(value: Option<&Value>) -> Vec<ArtistCredit> {
    value.and_then(Value::as_array).map_or_default(|arr| {
        arr.iter()
            .filter_map(|item| match item {
                Value::String(s) if !s.trim().is_empty() => Some(ArtistCredit {
                    name: s.trim().to_owned(),
                    artist_id: None,
                }),
                Value::Object(map) => Some(ArtistCredit {
                    name: opt_str(map, &["name"])?,
                    artist_id: opaque_id(map.get("artistId").or_else(|| map.get("id"))),
                }),
                _ => None,
            })
            .collect()
    })
}

pub fn parse_plugin_album(provider_id: &str, value: &Value) -> Option<AlbumSummary> {
    let obj = value.as_object()?;
    let album_id = opaque_id(obj.get("albumId").or_else(|| obj.get("id")))?;
    let title = opt_str(obj, &["title", "name"])?;
    Some(AlbumSummary {
        provider_id: provider_id.to_owned(),
        album_id,
        title,
        artwork_uri: opt_str(obj, &["artworkUrl", "coverUrl", "picUrl"]),
        artists: parse_artists_field(obj.get("artists")),
        track_count: obj.get("trackCount").and_then(Value::as_u64),
        description: opt_str(obj, &["description"]),
        published_at_ms: obj.get("publishedAtMs").and_then(Value::as_i64),
    })
}

pub fn parse_plugin_artist(provider_id: &str, value: &Value) -> Option<ArtistSummary> {
    let obj = value.as_object()?;
    let artist_id = opaque_id(obj.get("artistId").or_else(|| obj.get("id")))?;
    let name = opt_str(obj, &["name", "title"])?;
    Some(ArtistSummary {
        provider_id: provider_id.to_owned(),
        artist_id,
        name,
        artwork_uri: opt_str(obj, &["artworkUrl", "avatarUrl", "picUrl"]),
        description: opt_str(obj, &["description"]),
        track_count: obj.get("trackCount").and_then(Value::as_u64),
        album_count: obj.get("albumCount").and_then(Value::as_u64),
    })
}

pub fn parse_album_page(
    provider_id: &str,
    result: &Value,
    offset: u32,
    prev_cursor: Option<&str>,
) -> AlbumPage {
    let items: Vec<AlbumSummary> = result
        .get("items")
        .or_else(|| result.get("albums"))
        .and_then(Value::as_array)
        .or_else(|| result.as_array())
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|v| parse_plugin_album(provider_id, v))
                .collect()
        });
    let raw_has_more = result
        .get("hasMore")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let raw_next_cursor = result
        .get("nextCursor")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let (has_more, next_cursor, next_offset, warning) = guard_pagination(
        items.len(),
        offset,
        raw_has_more,
        prev_cursor,
        raw_next_cursor,
    );
    AlbumPage {
        items,
        has_more,
        next_cursor,
        next_offset,
        pagination_warning: warning,
    }
}

pub fn parse_artist_page(
    provider_id: &str,
    result: &Value,
    offset: u32,
    prev_cursor: Option<&str>,
) -> ArtistPage {
    let items: Vec<ArtistSummary> = result
        .get("items")
        .or_else(|| result.get("artists"))
        .and_then(Value::as_array)
        .or_else(|| result.as_array())
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|v| parse_plugin_artist(provider_id, v))
                .collect()
        });
    let raw_has_more = result
        .get("hasMore")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let raw_next_cursor = result
        .get("nextCursor")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let (has_more, next_cursor, next_offset, warning) = guard_pagination(
        items.len(),
        offset,
        raw_has_more,
        prev_cursor,
        raw_next_cursor,
    );
    ArtistPage {
        items,
        has_more,
        next_cursor,
        next_offset,
        pagination_warning: warning,
    }
}

pub fn parse_album_detail(
    provider_id: &str,
    album_id: &str,
    album_json: &Value,
    tracks_json: Option<&Value>,
) -> AlbumDetailSnapshot {
    let album = parse_plugin_album(provider_id, album_json).unwrap_or(AlbumSummary {
        provider_id: provider_id.to_owned(),
        album_id: album_id.to_owned(),
        title: "专辑".to_owned(),
        artwork_uri: None,
        artists: Vec::new(),
        track_count: None,
        description: None,
        published_at_ms: None,
    });
    let mut tracks: Vec<Track> = album_json
        .get("tracks")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|v| parse_plugin_track(provider_id, v))
                .collect()
        });
    let mut has_more = false;
    let mut next_cursor = None;
    if tracks.is_empty()
        && let Some(t_val) = tracks_json
    {
        tracks = t_val
            .get("items")
            .or_else(|| t_val.get("tracks"))
            .and_then(Value::as_array)
            .or_else(|| t_val.as_array())
            .map_or_default(|arr| {
                arr.iter()
                    .filter_map(|v| parse_plugin_track(provider_id, v))
                    .collect()
            });
        has_more = t_val
            .get("hasMore")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        next_cursor = t_val
            .get("nextCursor")
            .and_then(Value::as_str)
            .map(str::to_owned);
    }
    AlbumDetailSnapshot {
        album,
        tracks,
        has_more,
        next_cursor,
    }
}

pub fn parse_artist_detail(
    provider_id: &str,
    artist_id: &str,
    artist_json: &Value,
    tracks_json: Option<&Value>,
    albums_json: Option<&Value>,
) -> ArtistDetailSnapshot {
    let artist = parse_plugin_artist(provider_id, artist_json).unwrap_or(ArtistSummary {
        provider_id: provider_id.to_owned(),
        artist_id: artist_id.to_owned(),
        name: "歌手".to_owned(),
        artwork_uri: None,
        description: None,
        track_count: None,
        album_count: None,
    });
    let top_tracks = tracks_json.map_or_default(|v| {
        v.get("items")
            .or_else(|| v.get("tracks"))
            .and_then(Value::as_array)
            .or_else(|| v.as_array())
            .map_or_default(|arr| {
                arr.iter()
                    .filter_map(|item| parse_plugin_track(provider_id, item))
                    .collect()
            })
    });
    let albums = albums_json.map_or_default(|v| {
        v.get("items")
            .or_else(|| v.get("albums"))
            .and_then(Value::as_array)
            .or_else(|| v.as_array())
            .map_or_default(|arr| {
                arr.iter()
                    .filter_map(|item| parse_plugin_album(provider_id, item))
                    .collect()
            })
    });
    ArtistDetailSnapshot {
        artist,
        top_tracks,
        albums,
    }
}

pub fn parse_account_profile_detail(value: &Value) -> Option<AccountProfileDetail> {
    let obj = value.as_object()?;
    let profile = obj.get("profile").and_then(Value::as_object).unwrap_or(obj);
    let account_id = opaque_id(profile.get("id").or_else(|| profile.get("accountId")))?;
    let nickname = opt_str(profile, &["nickname", "displayName"])?;
    Some(AccountProfileDetail {
        account_id,
        nickname,
        avatar_url: opt_str(profile, &["avatarUrl"]),
        signature: opt_str(profile, &["signature"]),
        level: obj
            .get("level")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok()),
        listen_songs: obj.get("listenSongs").and_then(Value::as_u64),
        follows: profile.get("follows").and_then(Value::as_u64),
        followers: profile.get("followers").and_then(Value::as_u64),
        playlist_count: profile.get("playlistCount").and_then(Value::as_u64),
        playlist_subscribed_count: profile
            .get("playlistSubscribedCount")
            .and_then(Value::as_u64),
    })
}

fn parse_source_item_to_card(provider_id: &str, item: &Value) -> Option<FeedCardItem> {
    let obj = item.as_object()?;
    let item_type = obj.get("type").and_then(Value::as_str)?;
    match item_type {
        "track" => {
            let track = parse_plugin_track(provider_id, obj.get("track")?)?;
            Some(FeedCardItem {
                id: format!("track:{}", track.track_id),
                title: track.title.clone(),
                subtitle: Some(track.artist_display()),
                artwork_uri: track.artwork_uri.clone(),
                detail: track.album.as_ref().map(|a| a.title.clone()),
                target_kind: "track".to_owned(),
                provider_id: provider_id.to_owned(),
                content_id: track.track_id.clone(),
                route: None,
                track: Some(track),
            })
        }
        "playlist" => {
            let pl = parse_plugin_playlist(provider_id, obj.get("playlist")?)?;
            Some(FeedCardItem {
                id: format!("playlist:{}", pl.playlist_id),
                title: pl.title,
                subtitle: pl.creator_name,
                artwork_uri: pl.artwork_uri,
                detail: pl.track_count.map(|c| format!("{c} 首")),
                target_kind: "playlist".to_owned(),
                provider_id: provider_id.to_owned(),
                content_id: pl.playlist_id,
                route: None,
                track: None,
            })
        }
        "album" => {
            let alb = parse_plugin_album(provider_id, obj.get("album")?)?;
            let artist_names = alb
                .artists
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Some(FeedCardItem {
                id: format!("album:{}", alb.album_id),
                title: alb.title,
                subtitle: (!artist_names.is_empty()).then_some(artist_names),
                artwork_uri: alb.artwork_uri,
                detail: alb.track_count.map(|c| format!("{c} 首")),
                target_kind: "album".to_owned(),
                provider_id: provider_id.to_owned(),
                content_id: alb.album_id,
                route: None,
                track: None,
            })
        }
        "artist" => {
            let art = parse_plugin_artist(provider_id, obj.get("artist")?)?;
            Some(FeedCardItem {
                id: format!("artist:{}", art.artist_id),
                title: art.name,
                subtitle: None,
                artwork_uri: art.artwork_uri,
                detail: art.album_count.map(|c| format!("{c} 张专辑")),
                target_kind: "artist".to_owned(),
                provider_id: provider_id.to_owned(),
                content_id: art.artist_id,
                route: None,
                track: None,
            })
        }
        _ => None,
    }
}

fn parse_explicit_feed_card(provider_id: &str, card: &Value) -> Option<FeedCardItem> {
    let obj = card.as_object()?;
    let id = opaque_id(obj.get("id"))?;
    let title = opt_str(obj, &["title"])?;
    let target = obj.get("target")?.as_object()?;
    let kind = target
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("route");
    let (target_kind, target_provider, content_id, route) = match kind {
        "content" => {
            let cref = target.get("contentRef")?.as_object()?;
            let ctype = cref
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("playlist")
                .to_owned();
            let cprov = cref
                .get("providerId")
                .and_then(Value::as_str)
                .unwrap_or(provider_id)
                .to_owned();
            let cid = opaque_id(cref.get("contentId"))?;
            (ctype, cprov, cid, None)
        }
        "route" => (
            "route".to_owned(),
            provider_id.to_owned(),
            id.clone(),
            opt_str(target, &["route"]),
        ),
        "radio" => (
            "radio".to_owned(),
            provider_id.to_owned(),
            id.clone(),
            Some("personalRadio".to_owned()),
        ),
        _ => (
            kind.to_owned(),
            provider_id.to_owned(),
            id.clone(),
            opt_str(target, &["action"]),
        ),
    };
    Some(FeedCardItem {
        id,
        title,
        subtitle: opt_str(obj, &["subtitle"]),
        artwork_uri: opt_str(obj, &["artworkUrl", "coverUrl"]),
        detail: opt_str(obj, &["detail"]),
        target_kind,
        provider_id: target_provider,
        content_id,
        route,
        track: None,
    })
}

pub fn parse_feed_page(provider_id: &str, value: &Value) -> FeedPage {
    let sections = value
        .get("sections")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|sec| {
                    let obj = sec.as_object()?;
                    let id = opaque_id(obj.get("id"))?;
                    let title = opt_str(obj, &["title"]).unwrap_or_default();
                    let layout = opt_str(obj, &["layout"])
                        .unwrap_or_else(|| "grid".to_owned())
                        .to_ascii_lowercase();
                    let mut cards: Vec<FeedCardItem> = obj
                        .get("cards")
                        .and_then(Value::as_array)
                        .map_or_default(|c_arr| {
                            c_arr
                                .iter()
                                .filter_map(|c| parse_explicit_feed_card(provider_id, c))
                                .collect()
                        });
                    if cards.is_empty() {
                        cards =
                            obj.get("items")
                                .and_then(Value::as_array)
                                .map_or_default(|i_arr| {
                                    i_arr
                                        .iter()
                                        .filter_map(|i| parse_source_item_to_card(provider_id, i))
                                        .collect()
                                });
                    }
                    Some(FeedSection {
                        id,
                        title,
                        layout,
                        cards,
                    })
                })
                .collect()
        });
    let categories = value
        .get("categories")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|c| {
                    let obj = c.as_object()?;
                    Some(FeedCategory {
                        id: opaque_id(obj.get("id"))?,
                        title: opt_str(obj, &["title", "name"])?,
                    })
                })
                .collect()
        });
    FeedPage {
        sections,
        categories,
        has_more: value
            .get("hasMore")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        next_cursor: value
            .get("nextCursor")
            .and_then(Value::as_str)
            .map(str::to_owned),
    }
}

pub fn parse_daily_recommendations(provider_id: &str, value: &Value) -> DailyRecommendationsPage {
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .map_or_else(|| "每日推荐".to_owned(), str::to_owned);
    let description = value
        .get("description")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let tracks = value
        .get("tracks")
        .and_then(Value::as_array)
        .or_else(|| value.as_array())
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|v| parse_plugin_track(provider_id, v))
                .collect()
        });
    let mut reasons = BTreeMap::new();
    if let Some(recs) = value.get("recommendations").and_then(Value::as_array) {
        for r in recs {
            if let (Some(tid), Some(reason)) = (
                opaque_id(r.get("trackId")),
                r.get("reason").and_then(Value::as_str),
            ) {
                reasons.insert(tid, reason.to_owned());
            }
        }
    }
    DailyRecommendationsPage {
        title,
        description,
        tracks,
        reasons,
    }
}

pub fn parse_search_results_page(
    provider_id: &str,
    search_type: &str,
    result: &Value,
    offset: u32,
    prev_cursor: Option<&str>,
) -> SearchResultsPage {
    let raw_items = result
        .get("items")
        .and_then(Value::as_array)
        .or_else(|| result.as_array());
    let mut tracks = Vec::new();
    let mut playlists = Vec::new();
    let mut albums = Vec::new();
    let mut artists = Vec::new();

    if let Some(arr) = raw_items {
        for item in arr {
            // 兼容包装型 SourceItem (`{type: 'track', track: ...}`) 与扁平 DTO
            let payload = item
                .get(search_type)
                .filter(|v| v.is_object())
                .unwrap_or(item);
            match search_type {
                "playlist" => {
                    if let Some(pl) = parse_plugin_playlist(provider_id, payload) {
                        playlists.push(pl);
                    }
                }
                "album" => {
                    if let Some(alb) = parse_plugin_album(provider_id, payload) {
                        albums.push(alb);
                    }
                }
                "artist" => {
                    if let Some(art) = parse_plugin_artist(provider_id, payload) {
                        artists.push(art);
                    }
                }
                _ => {
                    if let Some(t) = parse_plugin_track(provider_id, payload) {
                        tracks.push(t);
                    }
                }
            }
        }
    }

    let count = match search_type {
        "playlist" => playlists.len(),
        "album" => albums.len(),
        "artist" => artists.len(),
        _ => tracks.len(),
    };
    let raw_has_more = result
        .get("hasMore")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let raw_next_cursor = result
        .get("nextCursor")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let (has_more, next_cursor, next_offset, warning) =
        guard_pagination(count, offset, raw_has_more, prev_cursor, raw_next_cursor);

    SearchResultsPage {
        search_type: search_type.to_owned(),
        tracks,
        playlists,
        albums,
        artists,
        has_more,
        next_cursor,
        next_offset,
        pagination_warning: warning,
    }
}

pub fn parse_resolved_link(provider_id: &str, value: &Value) -> Option<ResolvedLinkTarget> {
    let obj = value.as_object()?;
    if let Some(cref) = obj.get("contentRef").and_then(Value::as_object) {
        return Some(ResolvedLinkTarget {
            kind: opt_str(cref, &["type"])?,
            provider_id: opt_str(cref, &["providerId"]).unwrap_or_else(|| provider_id.to_owned()),
            content_id: opaque_id(cref.get("contentId"))?,
            route: None,
        });
    }
    if let Some(route) = opt_str(obj, &["featureRoute"]) {
        return Some(ResolvedLinkTarget {
            kind: "route".to_owned(),
            provider_id: provider_id.to_owned(),
            content_id: String::new(),
            route: Some(route),
        });
    }
    None
}

pub fn parse_podcast_summary(provider_id: &str, value: &Value) -> Option<PodcastSummary> {
    let obj = value.as_object()?;
    let podcast_id = opaque_id(obj.get("id").or_else(|| obj.get("podcastId")))?;
    let name = opt_str(obj, &["name", "title"])?;
    let host_name = obj
        .get("host")
        .and_then(Value::as_object)
        .and_then(|h| opt_str(h, &["nickname", "name"]));
    Some(PodcastSummary {
        provider_id: provider_id.to_owned(),
        podcast_id,
        name,
        artwork_uri: opt_str(obj, &["picUrl", "artworkUrl", "coverUrl"]),
        description: opt_str(obj, &["description", "recommendation"]),
        category: opt_str(obj, &["category", "secondCategory"]),
        host_name,
        program_count: obj.get("programCount").and_then(Value::as_u64).unwrap_or(0),
        subscriber_count: obj
            .get("subscriberCount")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        play_count: obj.get("playCount").and_then(Value::as_u64).unwrap_or(0),
        is_subscribed: obj
            .get("isSubscribed")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

pub fn parse_podcast_program(provider_id: &str, value: &Value) -> Option<PodcastProgramItem> {
    let obj = value.as_object()?;
    let program_id = opaque_id(obj.get("id").or_else(|| obj.get("programId")))?;
    let title = opt_str(obj, &["name", "title"])?;
    Some(PodcastProgramItem {
        provider_id: provider_id.to_owned(),
        program_id,
        podcast_id: opaque_id(obj.get("radioId")).unwrap_or_default(),
        podcast_name: opt_str(obj, &["radioName"]).unwrap_or_default(),
        title,
        artwork_uri: opt_str(obj, &["coverUrl", "artworkUrl"]),
        description: opt_str(obj, &["description"]),
        duration_ms: obj.get("durationMs").and_then(Value::as_u64).unwrap_or(0),
        listener_count: obj
            .get("listenerCount")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        liked_count: obj.get("likedCount").and_then(Value::as_u64).unwrap_or(0),
        main_song_id: opaque_id(obj.get("mainSongId")),
        create_time: obj.get("createTime").and_then(Value::as_i64),
    })
}

pub fn parse_podcast_home(provider_id: &str, value: &Value) -> PodcastHomeData {
    let categories = value
        .get("categories")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|c| {
                    let obj = c.as_object()?;
                    Some(FeedCategory {
                        id: opaque_id(obj.get("id"))?,
                        title: opt_str(obj, &["name", "title"])?,
                    })
                })
                .collect()
        });
    let featured = value
        .get("featured")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|p| parse_podcast_summary(provider_id, p))
                .collect()
        });
    let personalized = value
        .get("personalized")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|p| parse_podcast_summary(provider_id, p))
                .collect()
        });
    PodcastHomeData {
        categories,
        featured,
        personalized,
    }
}

pub fn parse_podcast_detail(
    provider_id: &str,
    podcast_id: &str,
    value: &Value,
) -> PodcastDetailData {
    let podcast = value
        .get("podcast")
        .and_then(|p| parse_podcast_summary(provider_id, p))
        .unwrap_or(PodcastSummary {
            provider_id: provider_id.to_owned(),
            podcast_id: podcast_id.to_owned(),
            name: "播客".to_owned(),
            artwork_uri: None,
            description: None,
            category: None,
            host_name: None,
            program_count: 0,
            subscriber_count: 0,
            play_count: 0,
            is_subscribed: false,
        });
    let programs = value
        .get("programs")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|p| parse_podcast_program(provider_id, p))
                .collect()
        });
    PodcastDetailData {
        podcast,
        programs,
        has_more: value
            .get("hasMore")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        total_count: value.get("totalCount").and_then(Value::as_u64).unwrap_or(0),
        next_offset: value
            .get("nextOffset")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0),
    }
}

pub fn parse_recent_songs(provider_id: &str, value: &Value) -> Vec<RecentSongRecord> {
    let arr = value
        .as_array()
        .or_else(|| value.get("items").and_then(Value::as_array))
        .or_else(|| value.get("records").and_then(Value::as_array))
        .or_else(|| value.get("songs").and_then(Value::as_array));
    arr.map_or_default(|list| {
        list.iter()
            .filter_map(|entry| {
                let song_val = entry.get("song").filter(|v| v.is_object()).unwrap_or(entry);
                let track = parse_plugin_track(provider_id, song_val)?;
                Some(RecentSongRecord {
                    track,
                    played_at_ms: song_val
                        .get("playedAt")
                        .or_else(|| entry.get("playedAt"))
                        .and_then(Value::as_i64),
                    play_count: entry.get("playCount").and_then(Value::as_u64),
                    source_kind: "cloud".to_owned(),
                })
            })
            .collect()
    })
}

pub fn parse_listening_stats_summary(value: &Value) -> Option<ListeningStatsSummary> {
    let obj = value.as_object()?;
    Some(ListeningStatsSummary {
        period: opt_str(obj, &["period"]).unwrap_or_else(|| "Week".to_owned()),
        total_minutes: obj.get("totalMinutes").and_then(Value::as_u64).unwrap_or(0),
        listened_days: obj.get("listenedDays").and_then(Value::as_u64).unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_four_search_types_and_link_resolution() {
        let pl_res = json!({
            "items": [{ "type": "playlist", "playlist": { "playlistId": "p1", "title": "华语精选", "trackCount": 50 } }],
            "hasMore": false
        });
        let page = parse_search_results_page("netease", "playlist", &pl_res, 0, None);
        assert_eq!(page.playlists.len(), 1);
        assert_eq!(page.playlists[0].playlist_id, "p1");

        let alb_res = json!({
            "items": [{ "albumId": "a1", "title": "叶惠美", "artists": ["周杰伦"] }],
            "hasMore": true,
            "nextCursor": "c2"
        });
        let alb_page = parse_search_results_page("netease", "album", &alb_res, 0, None);
        assert_eq!(alb_page.albums.len(), 1);
        assert!(alb_page.has_more);

        let art_res = json!({
            "items": [{ "artistId": "ar1", "name": "周杰伦", "albumCount": 15 }],
            "hasMore": false
        });
        let art_page = parse_search_results_page("netease", "artist", &art_res, 0, None);
        assert_eq!(art_page.artists[0].name, "周杰伦");

        let link = parse_resolved_link(
            "netease",
            &json!({ "contentRef": { "providerId": "netease", "type": "playlist", "contentId": "12345" } }),
        )
        .expect("resolved link");
        assert_eq!(link.kind, "playlist");
        assert_eq!(link.content_id, "12345");
    }

    #[test]
    fn parses_feeds_daily_songs_podcasts_and_recent_records() {
        let feed = parse_feed_page(
            "netease",
            &json!({
                "sections": [{
                    "id": "rec",
                    "title": "推荐歌单",
                    "layout": "HERO",
                    "items": [{ "type": "playlist", "playlist": { "playlistId": "88", "title": "深夜歌单" } }]
                }],
                "categories": [{ "id": "pop", "title": "流行" }],
                "hasMore": false
            }),
        );
        assert_eq!(feed.sections.len(), 1);
        assert_eq!(feed.sections[0].cards[0].content_id, "88");

        let daily = parse_daily_recommendations(
            "netease",
            &json!({
                "title": "每日推荐",
                "tracks": [{ "trackId": "t1", "title": "晴天", "artists": ["周杰伦"], "durationMs": 269_000 }],
                "recommendations": [{ "trackId": "t1", "reason": "超 85% 人播放" }]
            }),
        );
        assert_eq!(daily.tracks.len(), 1);
        assert_eq!(
            daily.reasons.get("t1").map(String::as_str),
            Some("超 85% 人播放")
        );

        let pod_home = parse_podcast_home(
            "netease",
            &json!({
                "categories": [{ "id": "1", "name": "音乐故事" }],
                "featured": [{ "id": "r1", "name": "晚安电台", "programCount": 12, "subscriberCount": 300, "playCount": 9000, "isSubscribed": false }],
                "personalized": []
            }),
        );
        assert_eq!(pod_home.featured[0].name, "晚安电台");

        let recent = parse_recent_songs(
            "netease",
            &json!({
                "records": [{ "song": { "id": "s1", "name": "七里香", "artists": ["周杰伦"], "durationMs": 299_000 }, "playCount": 7 }]
            }),
        );
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].play_count, Some(7));
    }
}
