//! QuickShare 远程中转（store-and-forward relay）
//!
//! 与局域网直连互补：手机在移动网络 / 外网时，把内容上传到中转站（Cloudflare Worker + R2 参考实现见 `relay/`），
//! 电脑端用一次性 adminToken 轮询下载到本地收件箱并立即从远端删除。
//!
//! 安全模型：
//! - 电脑端创建房间时携带可选的 `RELAY_KEY`；手机只拿到 roomId 与 uploadToken（放在链接 # 片段）
//! - 电脑端轮询 / 下载 / 删除使用独立 adminToken，中转站只保存 token 的 SHA-256
//! - 上传凭证与房间过期时间由中转站校验；单文件 50 MB、文本 256 KB、每房间最多 60 条

use super::{
    build_text_item, content_hash, ext_of, files_dir, infer_mime, is_image_name,
    sanitize_file_name, store_incoming_item, MAX_FILE_BYTES,
};
use crate::store::{new_id, now_ms, ShareItem};
use crate::AppState;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::io::AsyncWriteExt;

pub(super) fn api_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

pub(super) fn stream_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RelayRoomView {
    pub room_id: String,
    pub share_url: String,
    pub qr_svg: String,
    pub expires_at: i64,
    pub created_at: i64,
}

#[derive(Clone, Debug)]
pub struct RelayRoomState {
    pub relay_url: String,
    pub relay_key: String,
    pub room_id: String,
    pub admin_token: String,
    pub share_url: String,
    pub qr_svg: String,
    pub expires_at: i64,
    pub created_at: i64,
}

impl RelayRoomState {
    pub fn view(&self) -> RelayRoomView {
        RelayRoomView {
            room_id: self.room_id.clone(),
            share_url: self.share_url.clone(),
            qr_svg: self.qr_svg.clone(),
            expires_at: self.expires_at,
            created_at: self.created_at,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoomResp {
    pub room_id: String,
    pub upload_token: String,
    pub admin_token: String,
    pub expires_at: i64,
}

#[derive(Deserialize)]
struct ItemsResp {
    items: Vec<RelayItem>,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RelayItem {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub mime: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub has_blob: bool,
}

pub enum PollError {
    /// 房间已过期 / 不存在 / 凭证失效：本地应移除该房间
    Gone(String),
    /// 网络或临时错误：下一轮重试
    Other(String),
}

/// 规范化中转站地址：只接受 http/https，去掉末尾斜杠与片段/查询，避免拼接路径出错。
pub fn normalize_relay_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("请填写中转站地址（例如 https://qt-relay.example.workers.dev）".into());
    }
    if trimmed.len() > 300 {
        return Err("中转站地址过长".into());
    }
    let mut parsed = url::Url::parse(trimmed)
        .map_err(|_| "中转站地址格式不正确，需要 http(s):// 开头".to_string())?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("中转站地址只支持 http / https".into());
    }
    if parsed.host_str().map(|h| h.is_empty()).unwrap_or(true) {
        return Err("中转站地址缺少主机名".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("中转站地址不要包含用户名或密码".into());
    }
    parsed.set_query(None);
    parsed.set_fragment(None);
    let mut out = parsed.to_string();
    while out.ends_with('/') {
        out.pop();
    }
    Ok(out)
}

async fn response_error(resp: reqwest::Response) -> String {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
        if let Some(msg) = v.pointer("/error/message").and_then(|m| m.as_str()) {
            if !msg.trim().is_empty() {
                return msg.trim().to_string();
            }
        }
    }
    format!("中转站返回 HTTP {status}")
}

fn with_auth(mut req: reqwest::RequestBuilder, relay_key: &str) -> reqwest::RequestBuilder {
    if !relay_key.trim().is_empty() {
        req = req.bearer_auth(relay_key.trim());
    }
    req
}

pub async fn create_room(relay_url: &str, relay_key: &str) -> Result<CreateRoomResp, String> {
    let url = format!("{relay_url}/api/v1/rooms");
    let req = api_client()
        .post(&url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(serde_json::json!({ "ttlHours": 24 }).to_string());
    let resp = with_auth(req, relay_key)
        .send()
        .await
        .map_err(|e| format!("无法连接中转站：{e}"))?;
    if !resp.status().is_success() {
        return Err(response_error(resp).await);
    }
    resp.json::<CreateRoomResp>()
        .await
        .map_err(|e| format!("中转站响应格式异常：{e}"))
}

async fn list_items(room: &RelayRoomState) -> Result<Vec<RelayItem>, PollError> {
    let url = format!("{}/api/v1/rooms/{}/items", room.relay_url, room.room_id);
    let req = api_client()
        .get(&url)
        .header("x-admin-token", &room.admin_token);
    let resp = with_auth(req, &room.relay_key)
        .send()
        .await
        .map_err(|e| PollError::Other(format!("连接中转站失败：{e}")))?;
    let status = resp.status();
    if status == reqwest::StatusCode::GONE || status == reqwest::StatusCode::NOT_FOUND {
        return Err(PollError::Gone(response_error(resp).await));
    }
    if status == reqwest::StatusCode::UNAUTHORIZED {
        let _ = resp.bytes().await;
        return Err(PollError::Gone(
            "远程中转凭证已失效，请重新生成二维码".into(),
        ));
    }
    if !status.is_success() {
        return Err(PollError::Other(response_error(resp).await));
    }
    let data = resp
        .json::<ItemsResp>()
        .await
        .map_err(|e| PollError::Other(format!("解析中转站响应失败：{e}")))?;
    Ok(data.items)
}

async fn delete_item(room: &RelayRoomState, item_id: &str) {
    let url = format!(
        "{}/api/v1/rooms/{}/items/{}",
        room.relay_url, room.room_id, item_id
    );
    let req = api_client()
        .delete(&url)
        .header("x-admin-token", &room.admin_token);
    let _ = with_auth(req, &room.relay_key).send().await;
}

pub async fn delete_room(room: &RelayRoomState) {
    let url = format!("{}/api/v1/rooms/{}", room.relay_url, room.room_id);
    let req = api_client()
        .delete(&url)
        .header("x-admin-token", &room.admin_token);
    let _ = with_auth(req, &room.relay_key).send().await;
}

async fn download_blob(
    room: &RelayRoomState,
    item: &RelayItem,
    part_path: &Path,
) -> Result<u64, String> {
    let url = format!(
        "{}/api/v1/rooms/{}/items/{}/blob",
        room.relay_url, room.room_id, item.id
    );
    let req = stream_client()
        .get(&url)
        .header("x-admin-token", &room.admin_token);
    let mut resp = with_auth(req, &room.relay_key)
        .send()
        .await
        .map_err(|e| format!("下载中转文件失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(response_error(resp).await);
    }
    let mut file = tokio::fs::File::create(part_path)
        .await
        .map_err(|e| format!("无法写入本地文件：{e}"))?;
    let mut total = 0u64;
    while let Some(chunk) = resp.chunk().await.map_err(|e| format!("下载中断：{e}"))? {
        total += chunk.len() as u64;
        if total > MAX_FILE_BYTES {
            return Err("文件超过 50 MB 上限".into());
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("写入本地文件失败：{e}"))?;
    }
    file.flush()
        .await
        .map_err(|e| format!("写入本地文件失败：{e}"))?;
    Ok(total)
}

async fn process_one(
    app: &AppHandle,
    room: &RelayRoomState,
    item: &RelayItem,
) -> Result<(), PollError> {
    if item.kind == "link" || item.kind == "text" {
        let raw_text = if item.text.trim().is_empty() {
            item.url.as_str()
        } else {
            item.text.as_str()
        };
        match build_text_item(
            "",
            "远程中转",
            Some(item.kind.as_str()),
            &item.title,
            raw_text,
            &item.url,
        ) {
            Ok(share_item) => {
                let hash = content_hash(&share_item);
                store_incoming_item(app, share_item, Some(hash)).map_err(PollError::Other)?;
            }
            Err(_) => {
                // 非法内容直接丢弃，避免卡住后续条目
            }
        }
        delete_item(room, &item.id).await;
        return Ok(());
    }

    // 文件 / 图片：流式落盘到 files_dir/<id>.<ext>，再进入收件箱
    let safe_name = sanitize_file_name(if item.file_name.trim().is_empty() {
        if item.title.trim().is_empty() {
            "file"
        } else {
            item.title.as_str()
        }
    } else {
        item.file_name.as_str()
    });
    let is_image = item.kind == "image"
        || is_image_name(
            &safe_name,
            Some(item.kind.as_str()),
            Some(item.mime.as_str()),
        );
    let dir = files_dir(app);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| PollError::Other(format!("无法创建快传目录：{e}")))?;
    let id = new_id();
    let ext = ext_of(&safe_name);
    let final_name = if ext.is_empty() {
        id.clone()
    } else {
        format!("{id}.{ext}")
    };
    let final_path = dir.join(&final_name);
    let part_path = dir.join(format!("{id}.part"));

    let total = match download_blob(room, item, &part_path).await {
        Ok(total) => total,
        Err(e) => {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(PollError::Other(e));
        }
    };
    if total == 0 || (item.size > 0 && total != item.size) {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(PollError::Other("下载文件不完整，稍后重试".into()));
    }
    if let Err(e) = tokio::fs::rename(&part_path, &final_path).await {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(PollError::Other(format!("保存中转文件失败：{e}")));
    }
    let share_item = ShareItem {
        id,
        direction: "in".into(),
        kind: if is_image { "image" } else { "file" }.into(),
        title: safe_name.clone(),
        text: String::new(),
        url: String::new(),
        file_name: safe_name.clone(),
        file_path: Some(final_path.to_string_lossy().to_string()),
        mime: infer_mime(&safe_name).into(),
        size: total,
        source_device_id: String::new(),
        source_name: "远程中转".into(),
        created_at: now_ms(),
        read: false,
        pinned: false,
    };
    if let Err(e) = store_incoming_item(app, share_item, None) {
        let _ = tokio::fs::remove_file(&final_path).await;
        return Err(PollError::Other(e));
    }
    delete_item(room, &item.id).await;
    Ok(())
}

/// 轮询所有已创建房间；由 `start_server` 启动，随 `Service` generation 退出。
pub async fn poll_loop(app: AppHandle, generation: u64) {
    loop {
        let (active, rooms) = {
            let Some(state) = app.try_state::<AppState>() else {
                return;
            };
            (
                state.quickshare.relay_active(generation),
                state.quickshare.relay_rooms(),
            )
        };
        if !active {
            return;
        }
        let mut last_error: Option<String> = None;
        let mut removed_room = false;
        for room in &rooms {
            if now_ms() > room.expires_at + 30_000 {
                if super::relay_remove_room(
                    &app,
                    &room.room_id,
                    Some("远程中转房间已过期，请重新生成二维码"),
                ) {
                    removed_room = true;
                }
                continue;
            }
            match list_items(room).await {
                Ok(items) => {
                    for item in &items {
                        let (still_active, exists) = {
                            let Some(state) = app.try_state::<AppState>() else {
                                return;
                            };
                            (
                                state.quickshare.relay_active(generation),
                                state.quickshare.has_relay_room(&room.room_id),
                            )
                        };
                        if !still_active {
                            return;
                        }
                        // 房间已被用户刷新 / 停用替换：停止处理旧房间，下一轮读取新房间
                        if !exists {
                            break;
                        }
                        match process_one(&app, room, item).await {
                            Ok(()) => {}
                            Err(PollError::Gone(msg)) => {
                                if super::relay_remove_room(&app, &room.room_id, Some(&msg)) {
                                    removed_room = true;
                                }
                                break;
                            }
                            Err(PollError::Other(msg)) => {
                                last_error = Some(msg);
                                break;
                            }
                        }
                    }
                }
                Err(PollError::Gone(msg)) => {
                    if super::relay_remove_room(&app, &room.room_id, Some(&msg)) {
                        removed_room = true;
                    }
                    break;
                }
                Err(PollError::Other(msg)) => {
                    last_error = Some(msg);
                    break;
                }
            }
        }
        if let Some(state) = app.try_state::<AppState>() {
            // 房间被移除时保留 relay_remove_room 写入的原因（过期 / 凭证失效），不要被空错误覆盖
            if !removed_room || last_error.is_some() {
                let changed = state
                    .quickshare
                    .set_relay_error(last_error.unwrap_or_default());
                if changed {
                    let _ = tauri::Emitter::emit(&app, "quickshare-changed", ());
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(if rooms.is_empty() {
            1500
        } else {
            1200
        }))
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_relay_url;

    #[test]
    fn relay_url_normalization() {
        assert_eq!(
            normalize_relay_url("  https://qt-relay.example.workers.dev/  ").unwrap(),
            "https://qt-relay.example.workers.dev"
        );
        assert_eq!(
            normalize_relay_url("http://127.0.0.1:17999/base/?x=1#frag").unwrap(),
            "http://127.0.0.1:17999/base"
        );
        assert!(normalize_relay_url("").is_err());
        assert!(normalize_relay_url("ftp://example.com").is_err());
        assert!(normalize_relay_url("https://user:pass@example.com").is_err());
    }
}
