//! R3 social (`X10`), cloud disk (`X11`), listen-together (`X12`), and read-only account security
//! (`X13`) parsers plus one-shot user-scoped file handle registry.

use std::collections::BTreeMap;
use std::path::PathBuf;

use meilox_model::{
    AccountBindingDto, AccountDeviceDto, AccountSecuritySummaryDto, CloudPageDto, CloudSongDto,
    CommentPageDto, CommentRowDto, PrivateConversationDto, PrivateMessageDto, TogetherRoomDto,
};
use serde_json::Value;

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

/// Restricts plugin file uploads (`X11`) strictly to files explicitly chosen by the user via
/// native picker; handles are single-use and revoked on logout.
#[derive(Debug, Default)]
pub struct ScopedFileHandleStore {
    next_id: u64,
    handles: BTreeMap<String, (u64, PathBuf)>,
}

impl ScopedFileHandleStore {
    pub fn register(&mut self, session_epoch: u64, path: PathBuf) -> String {
        self.next_id = self.next_id.saturating_add(1);
        let handle = format!("fh-{}", self.next_id);
        self.handles.insert(handle.clone(), (session_epoch, path));
        handle
    }

    pub fn consume(&mut self, handle: &str, expected_epoch: u64) -> Option<PathBuf> {
        let (epoch, path) = self.handles.remove(handle)?;
        (epoch == expected_epoch).then_some(path)
    }

    pub fn clear(&mut self) {
        self.handles.clear();
    }
}

pub fn parse_comment_page(value: &Value) -> CommentPageDto {
    let comments = value
        .get("comments")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|c| {
                    let obj = c.as_object()?;
                    let user = obj.get("user").and_then(Value::as_object);
                    let user_id = user
                        .and_then(|u| opaque_id(u.get("id").or_else(|| u.get("userId"))))
                        .unwrap_or_default();
                    let nickname = user
                        .and_then(|u| opt_str(u, &["nickname"]))
                        .unwrap_or_else(|| "用户".to_owned());
                    let avatar_url = user.and_then(|u| opt_str(u, &["avatarUrl"]));
                    Some(CommentRowDto {
                        comment_id: opaque_id(obj.get("commentId").or_else(|| obj.get("id")))?,
                        user_id,
                        nickname,
                        avatar_url,
                        content: opt_str(obj, &["content"]).unwrap_or_default(),
                        time: obj.get("time").and_then(Value::as_i64).unwrap_or(0),
                        time_str: opt_str(obj, &["timeStr"]),
                        liked: obj.get("liked").and_then(Value::as_bool).unwrap_or(false),
                        liked_count: obj.get("likedCount").and_then(Value::as_u64).unwrap_or(0),
                        reply_count: obj
                            .get("replyCount")
                            .and_then(Value::as_u64)
                            .or_else(|| {
                                obj.get("showFloorComment")
                                    .and_then(|f| f.get("replyCount"))
                                    .and_then(Value::as_u64)
                            })
                            .unwrap_or(0),
                    })
                })
                .collect()
        });
    CommentPageDto {
        comments,
        has_more: value
            .get("hasMore")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        cursor: value
            .get("cursor")
            .and_then(Value::as_str)
            .map(str::to_owned),
        total_count: value.get("totalCount").and_then(Value::as_u64).unwrap_or(0),
    }
}

pub fn parse_private_conversations(value: &Value) -> Vec<PrivateConversationDto> {
    let arr = value
        .as_array()
        .or_else(|| value.get("items").and_then(Value::as_array))
        .or_else(|| value.get("conversations").and_then(Value::as_array));
    arr.map_or_default(|list| {
        list.iter()
            .filter_map(|item| {
                let obj = item.as_object()?;
                let peer = obj
                    .get("fromUser")
                    .or_else(|| obj.get("toUser"))
                    .and_then(Value::as_object);
                Some(PrivateConversationDto {
                    id: opaque_id(obj.get("id"))?,
                    peer_id: peer
                        .and_then(|p| opaque_id(p.get("id")))
                        .unwrap_or_default(),
                    peer_name: peer
                        .and_then(|p| opt_str(p, &["remarkName", "nickname"]))
                        .unwrap_or_else(|| "网易云用户".to_owned()),
                    peer_avatar: peer.and_then(|p| opt_str(p, &["avatarUrl"])),
                    last_message_time: obj
                        .get("lastMessageTime")
                        .and_then(Value::as_i64)
                        .unwrap_or(0),
                    summary: opt_str(obj, &["summary"]).unwrap_or_default(),
                    unread_count: obj.get("unreadCount").and_then(Value::as_u64).unwrap_or(0),
                    is_official_group: obj
                        .get("isOfficialGroup")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                })
            })
            .collect()
    })
}

pub fn parse_private_messages(value: &Value) -> Vec<PrivateMessageDto> {
    let arr = value
        .as_array()
        .or_else(|| value.get("items").and_then(Value::as_array))
        .or_else(|| value.get("messages").and_then(Value::as_array));
    arr.map_or_default(|list| {
        list.iter()
            .filter_map(|item| {
                let obj = item.as_object()?;
                let from = obj.get("fromUser").and_then(Value::as_object);
                let text = obj
                    .get("payload")
                    .and_then(Value::as_object)
                    .and_then(|p| opt_str(p, &["text"]))
                    .or_else(|| opt_str(obj, &["text"]))
                    .unwrap_or_default();
                Some(PrivateMessageDto {
                    id: opaque_id(obj.get("id"))?,
                    from_id: from
                        .and_then(|u| opaque_id(u.get("id")))
                        .unwrap_or_default(),
                    from_name: from
                        .and_then(|u| opt_str(u, &["nickname"]))
                        .unwrap_or_else(|| "用户".to_owned()),
                    time: obj.get("time").and_then(Value::as_i64).unwrap_or(0),
                    text,
                })
            })
            .collect()
    })
}

pub fn parse_cloud_page(value: &Value) -> CloudPageDto {
    let songs = value
        .get("songs")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|s| {
                    let obj = s.as_object()?;
                    Some(CloudSongDto {
                        id: opaque_id(obj.get("id"))?,
                        name: opt_str(obj, &["name"])?,
                        artist: opt_str(obj, &["artist"]).unwrap_or_else(|| "未知歌手".to_owned()),
                        album: opt_str(obj, &["album"]).unwrap_or_else(|| "未知专辑".to_owned()),
                        cover_url: opt_str(obj, &["coverUrl"]),
                        duration_ms: obj.get("durationMs").and_then(Value::as_u64).unwrap_or(0),
                        file_size: obj.get("fileSize").and_then(Value::as_u64).unwrap_or(0),
                        bitrate: obj.get("bitrate").and_then(Value::as_u64).unwrap_or(0),
                        add_time: obj.get("addTime").and_then(Value::as_i64).unwrap_or(0),
                    })
                })
                .collect()
        });
    CloudPageDto {
        songs,
        count: value.get("count").and_then(Value::as_u64).unwrap_or(0),
        used_size: value.get("usedSize").and_then(Value::as_u64).unwrap_or(0),
        max_size: value.get("maxSize").and_then(Value::as_u64).unwrap_or(0),
        has_more: value
            .get("hasMore")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        next_offset: value
            .get("nextOffset")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0),
    }
}

pub fn parse_together_room(value: &Value) -> Option<TogetherRoomDto> {
    let obj = value.as_object()?;
    let id = opaque_id(obj.get("id"))?;
    let creator_id = opaque_id(obj.get("creatorId")).unwrap_or_default();
    let member_names = obj
        .get("users")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|u| u.as_object().and_then(|o| opt_str(o, &["nickname"])))
                .collect()
        });
    Some(TogetherRoomDto {
        id,
        creator_id,
        member_names,
    })
}

pub fn parse_security_summary(value: &Value) -> AccountSecuritySummaryDto {
    let bindings = value
        .get("bindings")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(|b| {
                    let obj = b.as_object()?;
                    Some(AccountBindingDto {
                        binding_type: obj.get("type").and_then(Value::as_i64).unwrap_or(0),
                        bound: obj.get("bound").and_then(Value::as_bool).unwrap_or(false),
                        display_name: opt_str(obj, &["displayName"])
                            .unwrap_or_else(|| "绑定项".to_owned()),
                    })
                })
                .collect()
        });
    let errors = value
        .get("errors")
        .and_then(Value::as_array)
        .map_or_default(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        });
    AccountSecuritySummaryDto {
        phone_masked: value
            .get("phone")
            .and_then(Value::as_str)
            .map(str::to_owned),
        phone_bound: value
            .get("phoneBound")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        protection_enabled: value.get("protectionEnabled").and_then(Value::as_bool),
        device_count: value.get("deviceCount").and_then(Value::as_u64),
        bindings,
        errors,
    }
}

pub fn parse_account_devices(value: &Value) -> Vec<AccountDeviceDto> {
    let arr = value
        .as_array()
        .or_else(|| value.get("devices").and_then(Value::as_array))
        .or_else(|| value.get("items").and_then(Value::as_array));
    arr.map_or_default(|list| {
        list.iter()
            .filter_map(|d| {
                let obj = d.as_object()?;
                Some(AccountDeviceDto {
                    key: opt_str(obj, &["key"])?,
                    name: opt_str(obj, &["name"]).unwrap_or_else(|| "设备".to_owned()),
                    region: opt_str(obj, &["region"]).unwrap_or_default(),
                    last_active_time: obj
                        .get("lastActiveTime")
                        .and_then(Value::as_i64)
                        .unwrap_or(0),
                    current: obj.get("current").and_then(Value::as_bool).unwrap_or(false),
                    os: opt_str(obj, &["os"]).unwrap_or_default(),
                })
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_comments_cloud_security_and_enforces_single_use_file_handles() {
        let page = parse_comment_page(&json!({
            "comments": [{
                "commentId": "c1",
                "user": { "id": "u1", "nickname": "听众A" },
                "content": "好听",
                "time": 1_700_000_000,
                "liked": false,
                "likedCount": 12,
                "replyCount": 3
            }],
            "hasMore": true,
            "cursor": "cur-1",
            "totalCount": 99
        }));
        assert_eq!(page.comments.len(), 1);
        assert_eq!(page.comments[0].nickname, "听众A");
        assert!(page.has_more);

        let cloud = parse_cloud_page(&json!({
            "songs": [{
                "id": "cs1", "name": "Demo.flac", "artist": "Art", "album": "Alb",
                "durationMs": 200_000, "fileSize": 1024, "bitrate": 999, "addTime": 100
            }],
            "count": 1, "usedSize": 1024, "maxSize": 1_000_000, "hasMore": false, "nextOffset": 1
        }));
        assert_eq!(cloud.songs.len(), 1);
        assert_eq!(cloud.used_size, 1024);

        let sec = parse_security_summary(&json!({
            "phone": "138****0000", "phoneBound": true, "protectionEnabled": true, "deviceCount": 2,
            "bindings": [{ "type": 1, "bound": true, "displayName": "手机号" }],
            "errors": []
        }));
        assert!(sec.phone_bound);
        assert_eq!(sec.bindings.len(), 1);

        let mut store = ScopedFileHandleStore::default();
        let h = store.register(2, PathBuf::from("/tmp/selected.flac"));
        // Wrong epoch rejects & burns handle!
        assert!(store.consume(&h, 1).is_none());
        let h2 = store.register(2, PathBuf::from("/tmp/selected.flac"));
        assert_eq!(
            store.consume(&h2, 2),
            Some(PathBuf::from("/tmp/selected.flac"))
        );
        assert!(store.consume(&h2, 2).is_none());
    }
}
