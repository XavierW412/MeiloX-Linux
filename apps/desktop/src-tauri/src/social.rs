//! Lock-free Tauri IPC commands for R3 Social (`X10`), Cloud Disk (`X11`),
//! Listen Together (`X12`), and read-only Account Security inspection (`X13`).

use meilox_core::{
    parse_account_devices, parse_cloud_page, parse_comment_page, parse_private_conversations,
    parse_private_messages, parse_security_summary, parse_together_room,
};
use meilox_model::{
    AccountDeviceDto, AccountSecuritySummaryDto, CloudPageDto, CommentPageDto,
    PrivateConversationDto, PrivateMessageDto, TogetherRoomDto,
};
use serde_json::json;
use tauri::State;

use crate::DesktopState;
use crate::library::invoke_feature_op;

#[tauri::command]
pub async fn get_comments(
    provider_id: String,
    content_type: String,
    content_id: String,
    sort: Option<String>,
    cursor: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<CommentPageDto, String> {
    let mut params = json!({
        "type": content_type,
        "id": content_id,
        "sort": sort.unwrap_or_else(|| "recommended".to_owned()),
    });
    if let Some(cur) = cursor
        && !cur.trim().is_empty()
    {
        params["cursor"] = json!(cur);
    }
    let (_, result) = invoke_feature_op(&state, &provider_id, "social", "comments", params).await?;
    Ok(parse_comment_page(&result))
}

#[tauri::command]
pub async fn like_comment(
    provider_id: String,
    content_type: String,
    content_id: String,
    comment_id: String,
    liked: bool,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, _) = invoke_feature_op(
        &state,
        &provider_id,
        "social",
        "likeComment",
        json!({
            "type": content_type,
            "id": content_id,
            "commentId": comment_id,
            "liked": liked,
        }),
    )
    .await?;
    Ok(liked)
}

#[tauri::command]
pub async fn send_comment(
    provider_id: String,
    content_type: String,
    content_id: String,
    content: String,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err("评论内容不能为空".to_owned());
    }
    let (_, _) = invoke_feature_op(
        &state,
        &provider_id,
        "social",
        "sendComment",
        json!({
            "type": content_type,
            "id": content_id,
            "content": trimmed,
        }),
    )
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn get_private_conversations(
    provider_id: String,
    offset: Option<u32>,
    limit: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<Vec<PrivateConversationDto>, String> {
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "messages",
        "privateConversations",
        json!({ "offset": offset.unwrap_or(0), "limit": limit.unwrap_or(30) }),
    )
    .await?;
    Ok(parse_private_conversations(&result))
}

#[tauri::command]
pub async fn get_private_messages(
    provider_id: String,
    user_id: String,
    limit: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<Vec<PrivateMessageDto>, String> {
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "messages",
        "privateMessages",
        json!({ "userId": user_id, "limit": limit.unwrap_or(30) }),
    )
    .await?;
    Ok(parse_private_messages(&result))
}

#[tauri::command]
pub async fn send_private_text(
    provider_id: String,
    user_id: String,
    text: String,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("私信内容不能为空".to_owned());
    }
    let (_, _) = invoke_feature_op(
        &state,
        &provider_id,
        "messages",
        "sendPrivateText",
        json!({ "userId": user_id, "text": trimmed }),
    )
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn list_cloud_songs(
    provider_id: String,
    offset: Option<u32>,
    limit: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<CloudPageDto, String> {
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "cloud",
        "cloudSongs",
        json!({ "offset": offset.unwrap_or(0), "limit": limit.unwrap_or(30) }),
    )
    .await?;
    Ok(parse_cloud_page(&result))
}

#[tauri::command]
pub async fn delete_cloud_song(
    provider_id: String,
    song_id: String,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    let (_, _) = invoke_feature_op(
        &state,
        &provider_id,
        "cloud",
        "deleteCloudSong",
        json!({ "songId": song_id }),
    )
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn get_together_status(
    provider_id: String,
    state: State<'_, DesktopState>,
) -> Result<Option<TogetherRoomDto>, String> {
    let (_, result) = invoke_feature_op(
        &state,
        &provider_id,
        "together",
        "listenTogetherStatus",
        json!({}),
    )
    .await?;
    Ok(parse_together_room(&result))
}

#[tauri::command]
pub async fn get_security_summary(
    provider_id: String,
    state: State<'_, DesktopState>,
) -> Result<AccountSecuritySummaryDto, String> {
    let (_, result) =
        invoke_feature_op(&state, &provider_id, "security", "summary", json!({})).await?;
    Ok(parse_security_summary(&result))
}

#[tauri::command]
pub async fn get_account_devices(
    provider_id: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<AccountDeviceDto>, String> {
    let (_, result) =
        invoke_feature_op(&state, &provider_id, "security", "devices", json!({})).await?;
    Ok(parse_account_devices(&result))
}
