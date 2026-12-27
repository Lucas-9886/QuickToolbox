//! QuickShare 的局域网 HTTP 服务（axum 0.8）
//!
//! 路由（全部 /api/v1 前缀，除配对/状态外均需 `Authorization: Bearer <deviceToken>`）：
//! - POST /pair              二维码令牌直接配对，或 6 位码创建待确认请求
//! - GET  /pair/status       手机轮询配对确认结果
//! - GET  /ping              鉴权与连通性检查
//! - POST /items             JSON 发送链接 / 文本
//! - POST /files?name=...    原始二进制流式上传（50 MB 上限，边收边写盘）
//! - GET  /outbox            电脑 → 手机的发件箱
//! - GET  /file/{id}         下载发件箱中的文件（支持 ?token= 与 inline=1）
//! - GET  / 或 /app          内嵌手机网页（单文件，无外部资源）

use super::{
    build_text_item, constant_time_eq, content_hash, ensure_stored_pair_credentials, ext_of,
    files_dir, find_device_by_token, infer_mime, is_image_name, make_device, sanitize_file_name,
    store_incoming_item, MAX_FILE_BYTES, MAX_TEXT_BYTES, MOBILE_HTML,
};
use crate::store::{new_id, now_ms, ShareDevice, ShareItem};
use crate::AppState;
use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

#[derive(Clone)]
pub struct ServerCtx {
    pub app: AppHandle,
}

pub fn router(ctx: ServerCtx) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/app", get(index))
        .route("/manifest.webmanifest", get(manifest))
        .route("/favicon.ico", get(favicon))
        .route("/api/v1/ping", get(ping))
        .route("/api/v1/pair", post(pair))
        .route("/api/v1/pair/status", get(pair_status))
        .route("/api/v1/items", post(post_item))
        .route("/api/v1/files", post(upload_file))
        .route("/api/v1/outbox", get(outbox))
        .route("/api/v1/file/{id}", get(download_file))
        .layer(axum::extract::DefaultBodyLimit::max(512 * 1024))
        .with_state(ctx)
}

// ---------------------------------------------------------------------------
// 通用响应 / 鉴权
// ---------------------------------------------------------------------------

fn with_common_headers(mut res: Response) -> Response {
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    res
}

fn json_res(status: StatusCode, value: &impl Serialize) -> Response {
    let mut res = Json(value).into_response();
    *res.status_mut() = status;
    with_common_headers(res)
}

fn err_res(status: StatusCode, code: &str, message: &str) -> Response {
    json_res(status, &serde_json::json!({ "error": { "code": code, "message": message } }))
}

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?.trim();
    let token = value.strip_prefix("Bearer ").or_else(|| value.strip_prefix("bearer "))?;
    Some(token.trim().to_string())
}

fn auth_device(ctx: &ServerCtx, headers: &HeaderMap, query_token: Option<&str>) -> Result<ShareDevice, Response> {
    let token = bearer_token(headers)
        .or_else(|| query_token.map(|s| s.to_string()))
        .ok_or_else(|| err_res(StatusCode::UNAUTHORIZED, "UNAUTHORIZED", "缺少设备令牌，请先在电脑端扫码配对"))?;
    let state = ctx.app.state::<AppState>();
    find_device_by_token(&state, &token)
        .ok_or_else(|| err_res(StatusCode::UNAUTHORIZED, "UNAUTHORIZED", "配对已失效，请在电脑端重新配对"))
}

fn server_name(_ctx: &ServerCtx) -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "QuickToolbox".into())
}

// ---------------------------------------------------------------------------
// 静态手机页
// ---------------------------------------------------------------------------

async fn index() -> Response {
    let mut res = Html(MOBILE_HTML).into_response();
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    with_common_headers(res)
}

async fn manifest() -> Response {
    let body = serde_json::json!({
        "name": "QuickToolbox 快传",
        "short_name": "快传",
        "start_url": "/",
        "display": "standalone",
        "background_color": "#080b17",
        "theme_color": "#080b17",
        "icons": []
    });
    let mut res = Json(body).into_response();
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/manifest+json"));
    with_common_headers(res)
}

async fn favicon() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

// ---------------------------------------------------------------------------
// 配对
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairBody {
    mode: String,
    token: Option<String>,
    code: Option<String>,
    name: Option<String>,
    platform: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PairedResponse {
    token: String,
    device_id: String,
    device_name: String,
    server_name: String,
    protocol: u32,
}

fn default_phone_name(platform: &str) -> String {
    match platform {
        "ios" => "iPhone".into(),
        "android" => "Android 手机".into(),
        _ => "手机".into(),
    }
}

async fn pair(State(ctx): State<ServerCtx>, Json(body): Json<PairBody>) -> Response {
    let state = ctx.app.state::<AppState>();
    if !state.quickshare.running() {
        return err_res(StatusCode::SERVICE_UNAVAILABLE, "NOT_RUNNING", "电脑端快传服务未启动");
    }
    if !state.quickshare.allow_pair_attempt() {
        return err_res(StatusCode::TOO_MANY_REQUESTS, "TOO_MANY_ATTEMPTS", "尝试次数过多，请稍后再试");
    }
    let platform = body.platform.as_deref().unwrap_or("web");
    let raw_name = body.name.unwrap_or_default();
    let name = if raw_name.trim().is_empty() {
        default_phone_name(match platform.to_ascii_lowercase().as_str() {
            "ios" | "iphone" | "ipad" => "ios",
            "android" => "android",
            _ => "web",
        })
    } else {
        raw_name
    };
    let now = now_ms();
    let (expected_code, expected_secret) = match ensure_stored_pair_credentials(&state) {
        Ok(creds) => creds,
        Err(e) => return err_res(StatusCode::INTERNAL_SERVER_ERROR, "SAVE_FAILED", &e),
    };
    match body.mode.as_str() {
        "qr" => {
            let token_in = body.token.unwrap_or_default();
            if token_in.trim().is_empty() || !constant_time_eq(&expected_secret, token_in.trim()) {
                state.quickshare.record_pair_failure();
                return err_res(
                    StatusCode::UNAUTHORIZED,
                    "PAIR_TOKEN_INVALID",
                    "配对链接无效或已在电脑端重置，请重新扫码",
                );
            }
            let (device, token) = make_device(&name, platform);
            {
                let mut store = state.store.lock().unwrap();
                store.data.quickshare.devices.push(device.clone());
                if let Err(e) = store.save() {
                    return err_res(StatusCode::INTERNAL_SERVER_ERROR, "SAVE_FAILED", &e);
                }
            }
            let _ = ctx.app.emit("quickshare-changed", ());
            json_res(
                StatusCode::OK,
                &PairedResponse {
                    token,
                    device_id: device.id,
                    device_name: device.name,
                    server_name: server_name(&ctx),
                    protocol: 2,
                },
            )
        }
        "code" => {
            let code = body.code.unwrap_or_default();
            if code.trim().is_empty() || !constant_time_eq(&expected_code, code.trim()) {
                state.quickshare.record_pair_failure();
                return err_res(StatusCode::UNAUTHORIZED, "PAIR_CODE_INVALID", "配对码不正确，请查看电脑端当前配对码");
            }
            match state.quickshare.create_pending(&name, platform, now) {
                Ok(request_id) => {
                    let _ = ctx.app.emit("quickshare-changed", ());
                    json_res(StatusCode::ACCEPTED, &serde_json::json!({ "requestId": request_id }))
                }
                Err(e) => err_res(StatusCode::TOO_MANY_REQUESTS, "TOO_MANY_PENDING", &e),
            }
        }
        _ => err_res(StatusCode::BAD_REQUEST, "BAD_MODE", "不支持的配对方式"),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairStatusQuery {
    request_id: String,
}

async fn pair_status(State(ctx): State<ServerCtx>, Query(q): Query<PairStatusQuery>) -> Response {
    let state = ctx.app.state::<AppState>();
    let Some(poll) = state.quickshare.poll_pending(&q.request_id) else {
        return json_res(StatusCode::OK, &serde_json::json!({ "status": "expired" }));
    };
    json_res(
        StatusCode::OK,
        &serde_json::json!({
            "status": poll.status,
            "token": poll.token,
            "deviceId": poll.device_id,
            "serverName": server_name(&ctx),
        }),
    )
}

// ---------------------------------------------------------------------------
// 鉴权接口
// ---------------------------------------------------------------------------

async fn ping(State(ctx): State<ServerCtx>, headers: HeaderMap) -> Response {
    let device = match auth_device(&ctx, &headers, None) {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    json_res(
        StatusCode::OK,
        &serde_json::json!({
            "ok": true,
            "protocol": 2,
            "serverName": server_name(&ctx),
            "deviceName": device.name,
        }),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IncomingItem {
    kind: Option<String>,
    title: Option<String>,
    text: Option<String>,
    url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicItem {
    id: String,
    kind: String,
    title: String,
    text: String,
    url: String,
    file_name: String,
    mime: String,
    size: u64,
    source_name: String,
    created_at: i64,
}

impl From<&ShareItem> for PublicItem {
    fn from(it: &ShareItem) -> Self {
        Self {
            id: it.id.clone(),
            kind: it.kind.clone(),
            title: it.title.clone(),
            text: it.text.clone(),
            url: it.url.clone(),
            file_name: it.file_name.clone(),
            mime: it.mime.clone(),
            size: it.size,
            source_name: it.source_name.clone(),
            created_at: it.created_at,
        }
    }
}

async fn post_item(State(ctx): State<ServerCtx>, headers: HeaderMap, Json(body): Json<IncomingItem>) -> Response {
    let device = match auth_device(&ctx, &headers, None) {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let raw_text = body.text.unwrap_or_default();
    if raw_text.len() > MAX_TEXT_BYTES {
        return err_res(StatusCode::PAYLOAD_TOO_LARGE, "TEXT_TOO_LARGE", "文本内容过大（上限 256 KB）");
    }
    let item = match build_text_item(
        &device.id,
        &device.name,
        body.kind.as_deref(),
        body.title.as_deref().unwrap_or(""),
        &raw_text,
        body.url.as_deref().unwrap_or(""),
    ) {
        Ok(it) => it,
        Err(e) => return err_res(StatusCode::BAD_REQUEST, "INVALID_ITEM", &e),
    };
    let hash = content_hash(&item);
    match store_incoming_item(&ctx.app, item, Some(hash)) {
        Ok((saved, duplicate)) => json_res(
            StatusCode::OK,
            &serde_json::json!({ "ok": true, "duplicate": duplicate, "item": PublicItem::from(&saved) }),
        ),
        Err(e) => err_res(StatusCode::INTERNAL_SERVER_ERROR, "SAVE_FAILED", &e),
    }
}

#[derive(Deserialize)]
struct UploadQuery {
    name: Option<String>,
    kind: Option<String>,
}

async fn upload_file(
    State(ctx): State<ServerCtx>,
    headers: HeaderMap,
    Query(q): Query<UploadQuery>,
    request: Request,
) -> Response {
    let device = match auth_device(&ctx, &headers, None) {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let safe_name = sanitize_file_name(q.name.as_deref().unwrap_or("file"));
    let mime_hint = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok());
    let is_image = is_image_name(&safe_name, q.kind.as_deref(), mime_hint.filter(|m| *m != "application/octet-stream"));
    let kind = if is_image { "image" } else { "file" };

    // 先看 Content-Length，能早早拒绝超大请求
    if let Some(len) = headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()) {
        if len > MAX_FILE_BYTES {
            return err_res(StatusCode::PAYLOAD_TOO_LARGE, "FILE_TOO_LARGE", "文件超过 50 MB 上限");
        }
    }

    let dir = files_dir(&ctx.app);
    if let Err(e) = tokio::fs::create_dir_all(&dir).await {
        return err_res(StatusCode::INTERNAL_SERVER_ERROR, "IO_ERROR", &format!("无法创建保存目录：{e}"));
    }
    let id = new_id();
    let ext = ext_of(&safe_name);
    let final_name = if ext.is_empty() { id.clone() } else { format!("{id}.{ext}") };
    let final_path = dir.join(&final_name);
    let part_path = dir.join(format!("{id}.part"));
    let mut file = match tokio::fs::File::create(&part_path).await {
        Ok(f) => f,
        Err(e) => return err_res(StatusCode::INTERNAL_SERVER_ERROR, "IO_ERROR", &format!("无法写入文件：{e}")),
    };
    let mut total = 0u64;
    let mut body = request.into_body();
    while let Some(frame) = body.frame().await {
        let frame = match frame {
            Ok(f) => f,
            Err(_) => {
                let _ = tokio::fs::remove_file(&part_path).await;
                return err_res(StatusCode::BAD_REQUEST, "UPLOAD_INTERRUPTED", "上传中断");
            }
        };
        let Ok(data) = frame.into_data() else { continue };
        if data.is_empty() {
            continue;
        }
        total += data.len() as u64;
        if total > MAX_FILE_BYTES {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return err_res(StatusCode::PAYLOAD_TOO_LARGE, "FILE_TOO_LARGE", "文件超过 50 MB 上限");
        }
        if let Err(e) = file.write_all(&data).await {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return err_res(StatusCode::INTERNAL_SERVER_ERROR, "IO_ERROR", &format!("写入失败：{e}"));
        }
    }
    if let Err(e) = file.flush().await {
        drop(file);
        let _ = tokio::fs::remove_file(&part_path).await;
        return err_res(StatusCode::INTERNAL_SERVER_ERROR, "IO_ERROR", &format!("写入失败：{e}"));
    }
    drop(file);
    if let Err(e) = tokio::fs::rename(&part_path, &final_path).await {
        let _ = tokio::fs::remove_file(&part_path).await;
        return err_res(StatusCode::INTERNAL_SERVER_ERROR, "IO_ERROR", &format!("保存失败：{e}"));
    }
    let item = ShareItem {
        id,
        direction: "in".into(),
        kind: kind.into(),
        title: safe_name.clone(),
        text: String::new(),
        url: String::new(),
        file_name: safe_name.clone(),
        file_path: Some(final_path.to_string_lossy().to_string()),
        mime: infer_mime(&safe_name).into(),
        size: total,
        source_device_id: device.id,
        source_name: device.name,
        created_at: now_ms(),
        read: false,
        pinned: false,
    };
    match store_incoming_item(&ctx.app, item, None) {
        Ok((saved, _)) => json_res(StatusCode::OK, &serde_json::json!({ "ok": true, "item": PublicItem::from(&saved) })),
        Err(e) => err_res(StatusCode::INTERNAL_SERVER_ERROR, "SAVE_FAILED", &e),
    }
}

async fn outbox(State(ctx): State<ServerCtx>, headers: HeaderMap) -> Response {
    if let Err(resp) = auth_device(&ctx, &headers, None) {
        return resp;
    }
    let items: Vec<PublicItem> = {
        let state = ctx.app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store.data.quickshare.outbox.iter().map(PublicItem::from).collect()
    };
    json_res(StatusCode::OK, &serde_json::json!({ "items": items }))
}

#[derive(Deserialize)]
struct DownloadQuery {
    token: Option<String>,
    inline: Option<String>,
}

fn percent_encode_rfc5987(input: &str) -> String {
    let mut out = String::new();
    for b in input.as_bytes() {
        let c = *b as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~') {
            out.push(c);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

async fn download_file(
    State(ctx): State<ServerCtx>,
    Path(id): Path<String>,
    Query(q): Query<DownloadQuery>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = auth_device(&ctx, &headers, q.token.as_deref()) {
        return resp;
    }
    let item = {
        let state = ctx.app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store.data.quickshare.outbox.iter().find(|i| i.id == id).cloned()
    };
    let Some(item) = item else {
        return err_res(StatusCode::NOT_FOUND, "NOT_FOUND", "文件不存在或已清理");
    };
    let Some(path) = item.file_path else {
        return err_res(StatusCode::NOT_FOUND, "NO_FILE", "该条目没有文件");
    };
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return err_res(StatusCode::NOT_FOUND, "NOT_FOUND", "文件已不存在");
    };
    let inline = q.inline.as_deref() == Some("1") && item.kind == "image";
    let mime = if item.mime.is_empty() { infer_mime(&item.file_name).to_string() } else { item.mime.clone() };
    let safe_ascii: String = item
        .file_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    let disposition = format!(
        "{}; filename=\"{}\"; filename*=UTF-8''{}",
        if inline { "inline" } else { "attachment" },
        if safe_ascii.is_empty() { "file".into() } else { safe_ascii },
        percent_encode_rfc5987(&item.file_name)
    );
    let mut res = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, if inline { mime } else { "application/octet-stream".to_string() })
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CONTENT_LENGTH, bytes.len().to_string())
        .body(Body::from(bytes))
        .unwrap();
    res = with_common_headers(res);
    res
}