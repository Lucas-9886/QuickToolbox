//! 局域网快传（QuickShare）后端
//!
//! - 在 Tauri 进程内运行一个 axum HTTP 服务（默认 17890 起自动选可用端口）
//! - 手机扫码打开内嵌网页，通过一次性二维码令牌 / 6 位配对码（需 PC 确认）配对
//! - 配对后使用每设备独立 Bearer Token；支持发送链接/文本、流式上传图片/文件、电脑 → 手机发件箱
//! - 收到的内容保存在本机收件箱，可复制（复用剪贴板历史）、存备忘录、灯箱预览、另存、打开

pub mod relay;
pub mod server;

use crate::store::{new_id, now_ms, Note, ShareDevice, ShareItem};
use relay::{RelayRoomState, RelayRoomView};
use crate::{AppState, MAIN_LABEL};
use if_addrs::get_if_addrs;
use mdns_sd::{ServiceDaemon, ServiceInfo};
use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};
use rand::Rng;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Cursor;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::oneshot;

pub const DEFAULT_PORT: u16 = 17890;
pub const PORT_TRIES: u16 = 10;
pub const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;
pub const MAX_TEXT_BYTES: usize = 256 * 1024;
const MAX_INBOX: usize = 200;
const MAX_OUTBOX: usize = 50;
const MOBILE_HTML: &str = include_str!("mobile.html");

/// 固定局域网域名：通过 mDNS 广播，IP 变化后手机收藏的地址仍然有效
pub const MDNS_HOST_URL: &str = "quicktoolbox.local";
const MDNS_HOST_FQDN: &str = "quicktoolbox.local.";
const MDNS_SERVICE_TYPE: &str = "_quicktoolbox._tcp.local.";
const MDNS_INSTANCE: &str = "QuickToolbox";

// ---------------------------------------------------------------------------
// 路径与通用工具
// ---------------------------------------------------------------------------

/// 快传文件保存根目录：优先环境变量；Windows 存在 D:\QuickToolbox 时使用其下 QuickShare（避开 C 盘）；
/// 其它情况回退到应用数据目录下的 quickshare。
pub fn share_root(app: &AppHandle) -> PathBuf {
    if let Ok(custom) = std::env::var("QUICKTOOLBOX_QUICKSHARE_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    #[cfg(windows)]
    {
        let preferred = PathBuf::from("D:\\QuickToolbox");
        if preferred.is_dir() {
            return preferred.join("QuickShare");
        }
    }
    app.path()
        .app_data_dir()
        .map(|d| d.join("quickshare"))
        .unwrap_or_else(|_| std::env::temp_dir().join("quicktoolbox-quickshare"))
}

pub fn files_dir(app: &AppHandle) -> PathBuf {
    share_root(app).join("files")
}

fn computer_name() -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "QuickToolbox".to_string())
}

pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn random_token_hex() -> String {
    format!(
        "{:032x}{:032x}",
        uuid::Uuid::new_v4().as_u128(),
        uuid::Uuid::new_v4().as_u128()
    )
}

fn random_pair_code() -> String {
    let mut rng = rand::rng();
    format!("{:06}", rng.random_range(0..1_000_000u32))
}

pub(crate) fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

pub fn sanitize_file_name(raw: &str) -> String {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches('.');
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        return "file".to_string();
    }
    let limited: String = cleaned.chars().take(120).collect();
    if limited.is_empty() {
        "file".to_string()
    } else {
        limited
    }
}

fn ext_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .filter(|e| !e.is_empty() && e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_default()
}

pub fn infer_mime(name: &str) -> &'static str {
    match ext_of(name).as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "heic" | "heif" => "image/heic",
        "txt" | "md" => "text/plain",
        "pdf" => "application/pdf",
        "mp4" | "mov" | "m4v" => "video/mp4",
        "mp3" | "m4a" => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

fn is_image_name(name: &str, requested_kind: Option<&str>, mime_hint: Option<&str>) -> bool {
    if requested_kind == Some("image") {
        return true;
    }
    if mime_hint.map(|m| m.to_ascii_lowercase().starts_with("image/")).unwrap_or(false) {
        return true;
    }
    matches!(
        ext_of(name).as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "avif" | "heic" | "heif"
    )
}

/// 从文本中提取第一个 http(s) 链接
fn first_url(text: &str) -> Option<String> {
    for raw in text.split_whitespace() {
        let token = raw.trim_matches(|c: char| matches!(c, '"' | '\'' | '<' | '>' | ')' | ']' | '}' | ',' | '。' | '，' | '；'));
        if (token.starts_with("http://") || token.starts_with("https://")) && token.len() <= 4096 {
            if url::Url::parse(token).is_ok() {
                return Some(token.to_string());
            }
        }
    }
    None
}

fn clean_http_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() > 4096 {
        return None;
    }
    let parsed = url::Url::parse(s).ok()?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return None;
    }
    Some(s.to_string())
}

fn title_for_url(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "链接".to_string())
}

/// 将手机提交的文本/链接整理成 ShareItem（纯函数便于单测）
pub fn build_text_item(
    device_id: &str,
    device_name: &str,
    raw_kind: Option<&str>,
    raw_title: &str,
    raw_text: &str,
    raw_url: &str,
) -> Result<ShareItem, String> {
    let text = raw_text.trim();
    let title = raw_title.trim().chars().take(200).collect::<String>();
    if text.len() > MAX_TEXT_BYTES {
        return Err("文本内容过大（上限 256 KB）".into());
    }
    if text.is_empty() && raw_url.trim().is_empty() {
        return Err("内容不能为空".into());
    }
    let explicit_url = clean_http_url(raw_url);
    if !raw_url.trim().is_empty() && explicit_url.is_none() {
        return Err("仅支持 http/https 链接".into());
    }
    let detected = explicit_url.clone().or_else(|| first_url(text));
    let only_url = detected.as_ref().map(|u| text.is_empty() || text == u).unwrap_or(false);
    let kind = if raw_kind == Some("link") || only_url {
        "link"
    } else {
        "text"
    };
    let url = detected.unwrap_or_default();
    let final_title = if !title.is_empty() {
        title
    } else if kind == "link" {
        title_for_url(&url)
    } else {
        text.lines().next().unwrap_or("文本").chars().take(40).collect()
    };
    let final_text = if text.is_empty() && !url.is_empty() { url.clone() } else { text.to_string() };
    Ok(ShareItem {
        id: new_id(),
        direction: "in".to_string(),
        kind: kind.to_string(),
        title: final_title,
        text: final_text,
        url,
        file_name: String::new(),
        file_path: None,
        mime: String::new(),
        size: 0,
        source_device_id: device_id.to_string(),
        source_name: device_name.to_string(),
        created_at: now_ms(),
        read: false,
        pinned: false,
    })
}

fn trim_share_list(items: &mut Vec<ShareItem>, max: usize) -> Vec<String> {
    let mut keep = Vec::with_capacity(items.len());
    let mut non_pinned = 0usize;
    let mut orphans = Vec::new();
    for it in items.drain(..) {
        if it.pinned {
            keep.push(it);
        } else if non_pinned < max {
            non_pinned += 1;
            keep.push(it);
        } else if let Some(p) = it.file_path.clone() {
            orphans.push(p);
        }
    }
    *items = keep;
    orphans
}

fn remove_files(paths: &[String]) {
    for p in paths {
        let _ = std::fs::remove_file(p);
    }
}

pub(crate) fn content_hash(item: &ShareItem) -> u64 {
    let mut h = DefaultHasher::new();
    item.kind.hash(&mut h);
    item.text.hash(&mut h);
    item.url.hash(&mut h);
    item.file_name.hash(&mut h);
    h.finish()
}

pub(crate) fn make_device(name: &str, platform: &str) -> (ShareDevice, String) {
    let token = random_token_hex();
    let now = now_ms();
    let device = ShareDevice {
        id: new_id(),
        name: sanitize_display_name(name),
        platform: sanitize_platform(platform),
        token_hash: sha256_hex(token.as_bytes()),
        paired_at: now,
        last_seen_at: now,
    };
    (device, token)
}

fn sanitize_platform(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "ios" | "iphone" | "ipad" => "ios".into(),
        "android" => "android".into(),
        _ => "web".into(),
    }
}

// ---------------------------------------------------------------------------
// 运行时状态（配对码、待确认请求、服务句柄）
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct MdnsAdvert {
    daemon: ServiceDaemon,
    fullname: String,
}

/// 停止并释放 mDNS 广播（关闭服务 / 切换端口 / 退出时调用）
fn shutdown_mdns(advert: Option<MdnsAdvert>) {
    if let Some(ad) = advert {
        let _ = ad.daemon.unregister(&ad.fullname);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            let _ = ad.daemon.shutdown();
        });
    }
}

/// 注册固定域名 `quicktoolbox.local` 与 `_quicktoolbox._tcp.local` 服务；失败时返回 None（自动回退到 IP 地址）
fn register_mdns(port: u16) -> Option<MdnsAdvert> {
    let daemon = match ServiceDaemon::new() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("[QuickToolbox] mDNS 启动失败，将回退到 IP 地址: {e}");
            return None;
        }
    };
    let props = [("path", "/"), ("app", "QuickToolbox")];
    let mut info = match ServiceInfo::new(
        MDNS_SERVICE_TYPE,
        MDNS_INSTANCE,
        MDNS_HOST_FQDN,
        "",
        port,
        &props[..],
    ) {
        Ok(info) => info.enable_addr_auto(),
        Err(e) => {
            eprintln!("[QuickToolbox] mDNS 服务信息构建失败: {e}");
            let _ = daemon.shutdown();
            return None;
        }
    };
    // 固定域名不做重命名探测：始终使用 quicktoolbox.local（同网段只应运行一个 QuickToolbox）
    info.set_requires_probe(false);
    let fullname = info.get_fullname().to_string();
    if let Err(e) = daemon.register(info) {
        eprintln!("[QuickToolbox] mDNS 注册失败: {e}");
        let _ = daemon.shutdown();
        return None;
    }
    Some(MdnsAdvert { daemon, fullname })
}

/// 读取（必要时生成并持久化）固定配对凭证，返回 `(6 位配对码, 永久配对密钥)`。
/// 它与设备令牌不同：配对凭证用于新设备首次配对，可长期不变并在界面上手动重置。
pub(crate) fn ensure_stored_pair_credentials(state: &AppState) -> Result<(String, String), String> {
    let mut store = state.store.lock().unwrap();
    let q = &mut store.data.quickshare;
    let mut changed = false;
    if q.pair_secret.len() < 32 || !q.pair_secret.chars().all(|c| c.is_ascii_hexdigit()) {
        q.pair_secret = random_token_hex();
        changed = true;
    }
    if q.pair_code.len() != 6 || !q.pair_code.chars().all(|c| c.is_ascii_digit()) {
        q.pair_code = random_pair_code();
        changed = true;
    }
    let out = (q.pair_code.clone(), q.pair_secret.clone());
    if changed {
        store.save()?;
    }
    Ok(out)
}

#[derive(Clone)]
pub struct PendingPair {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub created_at: i64,
    pub status: String,
    pub token: Option<String>,
    pub device_id: Option<String>,
}

pub struct Service {
    inner: Mutex<Inner>,
}

struct Inner {
    running: bool,
    port: u16,
    urls: Vec<String>,
    mdns: Option<MdnsAdvert>,
    pending: Vec<PendingPair>,
    shutdown: Option<oneshot::Sender<()>>,
    pair_failures: Vec<Instant>,
    generation: u64,
    relay_rooms: Vec<RelayRoomState>,
    relay_error: String,
}

impl Default for Service {
    fn default() -> Self {
        Self::new()
    }
}

impl Service {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                running: false,
                port: 0,
                urls: Vec::new(),
                mdns: None,
                pending: Vec::new(),
                shutdown: None,
                pair_failures: Vec::new(),
                generation: 0,
                relay_rooms: Vec::new(),
                relay_error: String::new(),
            }),
        }
    }

    pub fn running(&self) -> bool {
        self.inner.lock().unwrap().running
    }

    pub fn current_generation(&self) -> u64 {
        self.inner.lock().unwrap().generation
    }

    fn set_started(&self, port: u16, urls: Vec<String>, shutdown: oneshot::Sender<()>) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if inner.running {
            return false;
        }
        inner.running = true;
        inner.port = port;
        inner.urls = urls;
        inner.shutdown = Some(shutdown);
        inner.pending.clear();
        inner.pair_failures.clear();
        inner.generation = inner.generation.wrapping_add(1);
        inner.relay_rooms.clear();
        inner.relay_error.clear();
        true
    }

    fn set_mdns(&self, advert: Option<MdnsAdvert>) {
        let old = {
            let mut inner = self.inner.lock().unwrap();
            let old = inner.mdns.take();
            inner.mdns = advert;
            old
        };
        shutdown_mdns(old);
    }

    pub fn mdns_active(&self) -> bool {
        self.inner.lock().unwrap().mdns.is_some()
    }

    pub fn clear_pending(&self) {
        self.inner.lock().unwrap().pending.clear();
    }

    fn stop(&self) -> (bool, Vec<RelayRoomState>) {
        let (was_running, rooms, mdns) = {
            let mut inner = self.inner.lock().unwrap();
            let was_running = inner.running;
            inner.running = false;
            if let Some(tx) = inner.shutdown.take() {
                let _ = tx.send(());
            }
            inner.port = 0;
            inner.urls.clear();
            inner.pending.clear();
            inner.generation = inner.generation.wrapping_add(1);
            let rooms = std::mem::take(&mut inner.relay_rooms);
            inner.relay_error.clear();
            let mdns = inner.mdns.take();
            (was_running, rooms, mdns)
        };
        shutdown_mdns(mdns);
        (was_running, rooms)
    }

    fn on_server_exit(&self) {
        let mdns = {
            let mut inner = self.inner.lock().unwrap();
            inner.running = false;
            inner.port = 0;
            inner.urls.clear();
            inner.pending.clear();
            inner.shutdown = None;
            inner.generation = inner.generation.wrapping_add(1);
            inner.relay_rooms.clear();
            inner.relay_error.clear();
            inner.mdns.take()
        };
        shutdown_mdns(mdns);
    }

    pub fn relay_active(&self, generation: u64) -> bool {
        let inner = self.inner.lock().unwrap();
        inner.running && inner.generation == generation
    }

    pub fn relay_rooms(&self) -> Vec<RelayRoomState> {
        self.inner.lock().unwrap().relay_rooms.clone()
    }

    pub fn relay_room_view(&self) -> Option<RelayRoomView> {
        self.inner.lock().unwrap().relay_rooms.first().map(|r| r.view())
    }

    pub fn has_relay_room(&self, room_id: &str) -> bool {
        self.inner
            .lock()
            .unwrap()
            .relay_rooms
            .iter()
            .any(|r| r.room_id == room_id)
    }

    pub fn replace_relay_room(&self, room: RelayRoomState) -> Vec<RelayRoomState> {
        let mut inner = self.inner.lock().unwrap();
        let old = std::mem::take(&mut inner.relay_rooms);
        inner.relay_rooms.push(room);
        old
    }

    pub fn clear_relay_rooms(&self) -> Vec<RelayRoomState> {
        std::mem::take(&mut self.inner.lock().unwrap().relay_rooms)
    }

    pub fn remove_relay_room(&self, room_id: &str, err: Option<&str>) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let before = inner.relay_rooms.len();
        inner.relay_rooms.retain(|r| r.room_id != room_id);
        let removed = inner.relay_rooms.len() != before;
        if removed {
            if let Some(msg) = err {
                if !msg.is_empty() {
                    inner.relay_error = msg.to_string();
                }
            }
        }
        removed
    }

    pub fn relay_error(&self) -> String {
        self.inner.lock().unwrap().relay_error.clone()
    }

    pub fn set_relay_error(&self, msg: String) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if inner.relay_error != msg {
            inner.relay_error = msg;
            true
        } else {
            false
        }
    }

    fn allow_pair_attempt(&self) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let cutoff = Instant::now() - Duration::from_secs(60);
        inner.pair_failures.retain(|t| *t > cutoff);
        inner.pair_failures.len() < 8
    }

    fn record_pair_failure(&self) {
        self.inner.lock().unwrap().pair_failures.push(Instant::now());
    }

    fn create_pending(&self, name: &str, platform: &str, now: i64) -> Result<String, String> {
        let mut inner = self.inner.lock().unwrap();
        inner.pending.retain(|p| now - p.created_at < 180_000);
        if inner.pending.iter().filter(|p| p.status == "pending").count() >= 5 {
            return Err("待确认的配对请求过多，请先在电脑端处理".into());
        }
        let id = new_id();
        inner.pending.push(PendingPair {
            id: id.clone(),
            name: name.to_string(),
            platform: platform.to_string(),
            created_at: now,
            status: "pending".into(),
            token: None,
            device_id: None,
        });
        Ok(id)
    }

    pub fn pending_views(&self) -> Vec<PendingPairView> {
        let now = now_ms();
        self.inner
            .lock()
            .unwrap()
            .pending
            .iter()
            .filter(|p| p.status == "pending" && now - p.created_at < 180_000)
            .map(|p| PendingPairView {
                id: p.id.clone(),
                name: p.name.clone(),
                platform: p.platform.clone(),
                created_at: p.created_at,
            })
            .collect()
    }

    pub fn pending_info(&self, id: &str) -> Option<PendingPair> {
        let now = now_ms();
        self.inner
            .lock()
            .unwrap()
            .pending
            .iter()
            .find(|p| p.id == id && p.status == "pending" && now - p.created_at < 180_000)
            .cloned()
    }

    pub fn complete_pending(&self, id: &str, token: &str, device_id: &str) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if let Some(p) = inner.pending.iter_mut().find(|p| p.id == id && p.status == "pending") {
            p.status = "approved".into();
            p.token = Some(token.to_string());
            p.device_id = Some(device_id.to_string());
            true
        } else {
            false
        }
    }

    pub fn deny_pending(&self, id: &str) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if let Some(p) = inner.pending.iter_mut().find(|p| p.id == id && p.status == "pending") {
            p.status = "denied".into();
            true
        } else {
            false
        }
    }

    pub fn poll_pending(&self, id: &str) -> Option<PairPoll> {
        let now = now_ms();
        let mut inner = self.inner.lock().unwrap();
        inner.pending.retain(|p| now - p.created_at < 180_000);
        inner.pending.iter().find(|p| p.id == id).map(|p| PairPoll {
            status: if now - p.created_at >= 180_000 { "expired".into() } else { p.status.clone() },
            token: p.token.clone(),
            device_id: p.device_id.clone(),
        })
    }

    pub fn server_meta(&self) -> (bool, u16, Vec<String>) {
        let inner = self.inner.lock().unwrap();
        (inner.running, inner.port, inner.urls.clone())
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PendingPairView {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub created_at: i64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PairPoll {
    pub status: String,
    pub token: Option<String>,
    pub device_id: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ShareStatus {
    pub running: bool,
    pub enabled: bool,
    pub port: u16,
    /// 局域网 IP 访问地址（备用）
    pub urls: Vec<String>,
    /// mDNS 固定域名地址（`http://quicktoolbox.local:<port>`，mDNS 不可用时为空）
    pub stable_url: String,
    /// 优先展示地址：有固定域名时用固定域名，否则回退到首个 IP 地址
    pub primary_url: String,
    /// 长期有效的配对链接（`<primary_url>/#pair=<pair_secret>`），可发给手机自动配对
    pub pair_url: String,
    /// 长期有效的 6 位配对码（新设备输入后仍需电脑端点击「允许」）
    pub pair_code: String,
    /// 0 表示永久有效（保留字段兼容旧前端）
    pub pair_expires_at: i64,
    pub qr_svg: String,
    pub unread: usize,
    pub device_count: usize,
    pub pending_pairs: Vec<PendingPairView>,
    pub computer_name: String,
    pub max_file_mb: u64,
    pub files_dir: String,
    /// 已配置的远程中转站地址（空串表示未配置）
    pub relay_url: String,
    pub relay_key_set: bool,
    pub relay_room: Option<RelayRoomView>,
    pub relay_error: String,
}

/// 固定域名访问地址；mDNS 不可用时返回空串（调用方回退到 IP 地址）
fn stable_url_for(port: u16, mdns_active: bool) -> String {
    if mdns_active && port > 0 {
        format!("http://{MDNS_HOST_URL}:{port}")
    } else {
        String::new()
    }
}

fn status_snapshot(app: &AppHandle, state: &AppState) -> ShareStatus {
    let (enabled, unread, device_count, relay_url, relay_key_set) = {
        let store = state.store.lock().unwrap();
        (
            store.data.quickshare.enabled,
            store.data.quickshare.inbox.iter().filter(|i| !i.read).count(),
            store.data.quickshare.devices.len(),
            store.data.quickshare.relay_url.clone(),
            !store.data.quickshare.relay_key.trim().is_empty(),
        )
    };
    let (running, port, urls) = state.quickshare.server_meta();
    let pending_pairs = state.quickshare.pending_views();
    let (pair_code, pair_secret) = if running {
        ensure_stored_pair_credentials(state).unwrap_or_default()
    } else {
        (String::new(), String::new())
    };
    let stable_url = if running { stable_url_for(port, state.quickshare.mdns_active()) } else { String::new() };
    let ip_url = urls.first().cloned().unwrap_or_default();
    let primary_url = if stable_url.is_empty() { ip_url } else { stable_url.clone() };
    let pair_url = if pair_code.is_empty() || pair_secret.is_empty() || primary_url.is_empty() {
        String::new()
    } else {
        format!("{primary_url}/#pair={pair_secret}")
    };
    let qr_svg = if pair_url.is_empty() { String::new() } else { make_qr_svg(&pair_url) };
    let files = files_dir(app);
    ShareStatus {
        running,
        enabled,
        port,
        urls,
        stable_url,
        primary_url,
        pair_url,
        pair_code,
        pair_expires_at: 0,
        qr_svg,
        unread,
        device_count,
        pending_pairs,
        computer_name: computer_name(),
        max_file_mb: MAX_FILE_BYTES / (1024 * 1024),
        files_dir: files.to_string_lossy().to_string(),
        relay_url,
        relay_key_set,
        relay_room: state.quickshare.relay_room_view(),
        relay_error: state.quickshare.relay_error(),
    }
}

pub(super) fn make_qr_svg(data: &str) -> String {
    let Ok(code) = QrCode::with_error_correction_level(data.as_bytes(), EcLevel::M) else {
        return String::new();
    };
    code.render::<svg::Color>()
        .min_dimensions(220, 220)
        .quiet_zone(true)
        .dark_color(svg::Color("#0b1020"))
        .light_color(svg::Color("#ffffff"))
        .build()
}

fn lan_urls(port: u16) -> Vec<String> {
    let score = |ip: &Ipv4Addr, name_hint: &str| -> i32 {
        let mut s = 0;
        if ip.is_private() {
            s += 50;
        }
        if ip.octets()[0] == 192 && ip.octets()[1] == 168 {
            s += 10;
        }
        let lower = name_hint.to_lowercase();
        if ["wi-fi", "wifi", "wlan", "ethernet", "以太网", "无线", "本地连接"]
            .iter()
            .any(|k| lower.contains(k))
        {
            s += 15;
        }
        if [
            "vethernet", "vmware", "virtualbox", "tailscale", "zerotier", "wsl", "docker",
            "loopback", "hyper-v", "clash", "mihomo", "sing-box", "wireguard", "wintun",
            "tap-windows", "radmin", "hamachi", "bluetooth", "蓝牙", "vpn",
        ]
        .iter()
        .any(|k| lower.contains(k))
        {
            s -= 40;
        }
        s
    };
    let mut named: Vec<(i32, Ipv4Addr)> = Vec::new();
    if let Ok(list) = get_if_addrs() {
        for iface in list {
            if iface.is_loopback() {
                continue;
            }
            if let IpAddr::V4(v4) = iface.addr.ip() {
                // 仅展示可在局域网内互通的私有 IPv4（排除 169.254、198.18 等特殊网段）
                if !v4.is_loopback() && !v4.is_link_local() && !v4.is_unspecified() && v4.is_private() {
                    named.push((score(&v4, &iface.name), v4));
                }
            }
        }
    }
    named.sort_by(|a, b| b.0.cmp(&a.0));
    // 存在物理网卡（评分 >= 50）时，隐藏 VMware / 虚拟网桥等备选地址，避免误导用户
    if named.iter().any(|(s, _)| *s >= 50) {
        named.retain(|(s, _)| *s >= 50);
    }
    let mut urls = Vec::new();
    for (_, ip) in named {
        let u = format!("http://{ip}:{port}");
        if !urls.contains(&u) {
            urls.push(u);
        }
    }
    urls
}

// ---------------------------------------------------------------------------
// 服务生命周期
// ---------------------------------------------------------------------------

async fn bind_listener(preferred: u16) -> Result<(tokio::net::TcpListener, u16), String> {
    for offset in 0..PORT_TRIES {
        let port = preferred.saturating_add(offset);
        if let Ok(listener) = tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
            return Ok((listener, port));
        }
    }
    Err(format!(
        "端口 {}–{} 均被占用，无法启动快传服务",
        preferred,
        preferred.saturating_add(PORT_TRIES - 1)
    ))
}

pub async fn start_server(app: AppHandle) -> Result<ShareStatus, String> {
    let state = app.state::<AppState>();
    if state.quickshare.running() {
        return Ok(status_snapshot(&app, &state));
    }
    let preferred = state.store.lock().unwrap().data.quickshare.port.max(DEFAULT_PORT);
    let (listener, port) = bind_listener(preferred).await?;
    let urls = lan_urls(port);
    let (tx, rx) = oneshot::channel::<()>();
    if !state.quickshare.set_started(port, urls, tx) {
        return Ok(status_snapshot(&app, &state));
    }
    // 广播固定域名 quicktoolbox.local（失败时自动回退到 IP 地址，不影响服务）
    state.quickshare.set_mdns(register_mdns(port));
    let ctx = server::ServerCtx { app: app.clone() };
    let router = server::router(ctx);
    let poll_gen = state.quickshare.current_generation();
    let poll_app = app.clone();
    tauri::async_runtime::spawn(async move {
        relay::poll_loop(poll_app, poll_gen).await;
    });
    let exit_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                let _ = rx.await;
            })
            .await;
        if let Some(st) = exit_handle.try_state::<AppState>() {
            st.quickshare.on_server_exit();
        }
        let _ = exit_handle.emit("quickshare-changed", ());
        if let Err(e) = result {
            eprintln!("[QuickToolbox] QuickShare server stopped: {e}");
        }
    });
    let _ = app.emit("quickshare-changed", ());
    Ok(status_snapshot(&app, &state))
}

/// 重置固定配对凭证：旧二维码 / 配对链接 / 配对码立即失效（已配对设备的令牌保持不变）
#[tauri::command]
pub fn quickshare_reset_pair(app: AppHandle, state: State<AppState>) -> Result<ShareStatus, String> {
    {
        let mut store = state.store.lock().unwrap();
        let q = &mut store.data.quickshare;
        q.pair_secret = random_token_hex();
        q.pair_code = random_pair_code();
        store.save()?;
    }
    state.quickshare.clear_pending();
    let _ = app.emit("quickshare-changed", ());
    Ok(status_snapshot(&app, &state))
}

pub fn stop_server(app: &AppHandle) {
    if let Some(st) = app.try_state::<AppState>() {
        let (was_running, rooms) = st.quickshare.stop();
        for room in rooms {
            tauri::async_runtime::spawn(async move {
                relay::delete_room(&room).await;
            });
        }
        if was_running {
            let _ = app.emit("quickshare-changed", ());
        }
    }
}

/// 从 Service 移除一个远程房间并记录错误（供轮询任务调用），返回是否确实移除了房间
pub(super) fn relay_remove_room(app: &AppHandle, room_id: &str, err: Option<&str>) -> bool {
    if let Some(st) = app.try_state::<AppState>() {
        if st.quickshare.remove_relay_room(room_id, err) {
            let _ = app.emit("quickshare-changed", ());
            return true;
        }
    }
    false
}

/// 启动时若用户上次开启了快传，则自动恢复局域网服务
pub fn autostart_if_enabled(app: AppHandle) {
    let enabled = app
        .try_state::<AppState>()
        .map(|st| st.store.lock().unwrap().data.quickshare.enabled)
        .unwrap_or(false);
    if enabled {
        tauri::async_runtime::spawn(async move {
            if let Err(e) = start_server(app.clone()).await {
                eprintln!("[QuickToolbox] QuickShare autostart failed: {e}");
            }
        });
    }
}

// ---------------------------------------------------------------------------
// 存储辅助：接收 / 发送 / 清理 / 鉴权
// ---------------------------------------------------------------------------

pub fn find_device_by_token(state: &AppState, token: &str) -> Option<ShareDevice> {
    if token.len() < 32 || token.len() > 128 {
        return None;
    }
    let hash = sha256_hex(token.as_bytes());
    let store = state.store.lock().unwrap();
    store
        .data
        .quickshare
        .devices
        .iter()
        .find(|d| constant_time_eq(&d.token_hash, &hash))
        .cloned()
}


fn notify_incoming(app: &AppHandle, item: &ShareItem) {
    let _ = app.emit("quickshare-changed", ());
    let _ = app.emit("quickshare-incoming", item);
    let visible = app
        .get_webview_window(MAIN_LABEL)
        .map(|w| w.is_visible().unwrap_or(false))
        .unwrap_or(false);
    if !visible {
        crate::navigate(app, "quickshare");
    }
}

/// 写入收件箱（去重 + 裁剪 + 事件通知），返回 (最终条目, 是否重复)
pub fn store_incoming_item(
    app: &AppHandle,
    item: ShareItem,
    dedupe_hash: Option<u64>,
) -> Result<(ShareItem, bool), String> {
    let state = app.state::<AppState>();
    let mut orphan_paths: Vec<String> = Vec::new();
    let result_item;
    let duplicate;
    {
        let mut store = state.store.lock().unwrap();
        let now = now_ms();
        if !item.source_device_id.is_empty() {
            if let Some(d) = store
                .data
                .quickshare
                .devices
                .iter_mut()
                .find(|d| d.id == item.source_device_id)
            {
                d.last_seen_at = now;
            }
        }
        let dup = dedupe_hash.and_then(|h| {
            store
                .data
                .quickshare
                .inbox
                .iter()
                .find(|it| now - it.created_at < 60_000 && content_hash(it) == h)
                .cloned()
        });
        if let Some(existing) = dup {
            result_item = existing;
            duplicate = true;
        } else {
            store.data.quickshare.inbox.insert(0, item.clone());
            orphan_paths = trim_share_list(&mut store.data.quickshare.inbox, MAX_INBOX);
            store.save()?;
            result_item = item;
            duplicate = false;
        }
    }
    remove_files(&orphan_paths);
    refresh_protocol_files(app);
    if !duplicate {
        notify_incoming(app, &result_item);
    }
    Ok((result_item, duplicate))
}

fn store_outbox_item(app: &AppHandle, item: ShareItem) -> Result<ShareItem, String> {
    let state = app.state::<AppState>();
    let orphans = {
        let mut store = state.store.lock().unwrap();
        store.data.quickshare.outbox.insert(0, item.clone());
        let orphans = trim_share_list(&mut store.data.quickshare.outbox, MAX_OUTBOX);
        store.save()?;
        orphans
    };
    remove_files(&orphans);
    refresh_protocol_files(app);
    let _ = app.emit("quickshare-changed", ());
    Ok(item)
}

// ---------------------------------------------------------------------------
// Tauri 命令
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn quickshare_status(app: AppHandle, state: State<AppState>) -> ShareStatus {
    refresh_protocol_files(&app);
    status_snapshot(&app, &state)
}

#[tauri::command]
pub async fn quickshare_set_enabled(app: AppHandle, enabled: bool) -> Result<ShareStatus, String> {
    if enabled {
        let res = start_server(app.clone()).await;
        let ok = res.is_ok();
        if let Some(st) = app.try_state::<AppState>() {
            let mut store = st.store.lock().unwrap();
            store.data.quickshare.enabled = ok;
            let _ = store.save();
        }
        res
    } else {
        stop_server(&app);
        let state = app.state::<AppState>();
        {
            let mut store = state.store.lock().unwrap();
            store.data.quickshare.enabled = false;
            let _ = store.save();
        }
        let _ = app.emit("quickshare-changed", ());
        Ok(status_snapshot(&app, &state))
    }
}

#[tauri::command]
pub fn quickshare_set_relay(
    app: AppHandle,
    state: State<AppState>,
    url: String,
    key: Option<String>,
    clear_key: Option<bool>,
) -> Result<ShareStatus, String> {
    let normalized = relay::normalize_relay_url(&url)?;
    let url_changed = {
        let mut store = state.store.lock().unwrap();
        let q = &mut store.data.quickshare;
        let changed = q.relay_url != normalized;
        q.relay_url = normalized;
        if clear_key.unwrap_or(false) {
            q.relay_key.clear();
        } else if let Some(k) = key {
            let k = k.trim();
            if !k.is_empty() {
                q.relay_key = k.to_string();
            }
        }
        store.save()?;
        changed
    };
    if url_changed {
        state.quickshare.set_relay_error(String::new());
        for room in state.quickshare.clear_relay_rooms() {
            tauri::async_runtime::spawn(async move {
                relay::delete_room(&room).await;
            });
        }
    }
    let _ = app.emit("quickshare-changed", ());
    Ok(status_snapshot(&app, &state))
}

#[tauri::command]
pub async fn quickshare_create_relay_room(app: AppHandle) -> Result<ShareStatus, String> {
    let (running, url, key) = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        (
            state.quickshare.running(),
            store.data.quickshare.relay_url.clone(),
            store.data.quickshare.relay_key.clone(),
        )
    };
    if !running {
        return Err("请先开启快传，再创建远程收件二维码".into());
    }
    if url.trim().is_empty() {
        return Err("请先填写并保存中转站地址".into());
    }
    let created = relay::create_room(&url, &key).await?;
    let share_url = format!("{}/r/{}#{}", url, created.room_id, created.upload_token);
    let qr_svg = make_qr_svg(&share_url);
    let room = RelayRoomState {
        relay_url: url,
        relay_key: key,
        room_id: created.room_id,
        admin_token: created.admin_token,
        share_url,
        qr_svg,
        expires_at: created.expires_at,
        created_at: now_ms(),
    };
    let state = app.state::<AppState>();
    let old_rooms = state.quickshare.replace_relay_room(room);
    state.quickshare.set_relay_error(String::new());
    for old in old_rooms {
        tauri::async_runtime::spawn(async move {
            relay::delete_room(&old).await;
        });
    }
    let _ = app.emit("quickshare-changed", ());
    Ok(status_snapshot(&app, &state))
}

#[tauri::command]
pub fn quickshare_drop_relay_room(app: AppHandle, state: State<AppState>) -> Result<ShareStatus, String> {
    state.quickshare.set_relay_error(String::new());
    for room in state.quickshare.clear_relay_rooms() {
        tauri::async_runtime::spawn(async move {
            relay::delete_room(&room).await;
        });
    }
    let _ = app.emit("quickshare-changed", ());
    Ok(status_snapshot(&app, &state))
}

#[tauri::command]
pub fn quickshare_pair_decision(
    app: AppHandle,
    request_id: String,
    approve: bool,
) -> Result<ShareStatus, String> {
    let state = app.state::<AppState>();
    if !approve {
        state.quickshare.deny_pending(&request_id);
        let _ = app.emit("quickshare-changed", ());
        return Ok(status_snapshot(&app, &state));
    }
    let Some(req) = state.quickshare.pending_info(&request_id) else {
        return Err("配对请求已过期或不存在".into());
    };
    let (device, token) = make_device(&req.name, &req.platform);
    {
        let mut store = state.store.lock().unwrap();
        store.data.quickshare.devices.push(device.clone());
        store.save()?;
    }
    state.quickshare.complete_pending(&request_id, &token, &device.id);
    let _ = app.emit("quickshare-changed", ());
    Ok(status_snapshot(&app, &state))
}

pub(crate) fn sanitize_display_name(raw: &str) -> String {
    let s: String = raw.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    if s.is_empty() { "手机".into() } else { s }
}

#[tauri::command]
pub fn quickshare_inbox(state: State<AppState>) -> Vec<ShareItem> {
    state.store.lock().unwrap().data.quickshare.inbox.clone()
}

#[tauri::command]
pub fn quickshare_outbox(state: State<AppState>) -> Vec<ShareItem> {
    state.store.lock().unwrap().data.quickshare.outbox.clone()
}

#[tauri::command]
pub fn quickshare_devices(state: State<AppState>) -> Vec<ShareDevice> {
    state.store.lock().unwrap().data.quickshare.devices.clone()
}

#[tauri::command]
pub fn quickshare_mark_read(state: State<AppState>, id: Option<String>) -> Result<(), String> {
    let mut store = state.store.lock().unwrap();
    match id {
        Some(id) => {
            if let Some(it) = store.data.quickshare.inbox.iter_mut().find(|i| i.id == id) {
                it.read = true;
            }
        }
        None => {
            for it in store.data.quickshare.inbox.iter_mut() {
                it.read = true;
            }
        }
    }
    store.save()
}

#[tauri::command]
pub fn quickshare_toggle_pin(state: State<AppState>, id: String) -> Result<bool, String> {
    let mut store = state.store.lock().unwrap();
    let Some(it) = store.data.quickshare.inbox.iter_mut().find(|i| i.id == id) else {
        return Err("条目不存在".into());
    };
    it.pinned = !it.pinned;
    let pinned = it.pinned;
    store.save()?;
    Ok(pinned)
}

#[tauri::command]
pub fn quickshare_delete_item(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let removed = {
        let mut store = state.store.lock().unwrap();
        let mut removed: Option<ShareItem> = None;
        if let Some(pos) = store.data.quickshare.inbox.iter().position(|i| i.id == id) {
            removed = Some(store.data.quickshare.inbox.remove(pos));
        } else if let Some(pos) = store.data.quickshare.outbox.iter().position(|i| i.id == id) {
            removed = Some(store.data.quickshare.outbox.remove(pos));
        }
        if removed.is_some() {
            store.save()?;
        }
        removed
    };
    if let Some(item) = removed {
        if let Some(path) = item.file_path {
            let _ = std::fs::remove_file(path);
        }
    }
    refresh_protocol_files(&app);
    let _ = app.emit("quickshare-changed", ());
    Ok(())
}

#[tauri::command]
pub fn quickshare_clear_inbox(app: AppHandle, state: State<AppState>) -> Result<usize, String> {
    let (count, removed) = {
        let mut store = state.store.lock().unwrap();
        let before = store.data.quickshare.inbox.len();
        let mut removed = Vec::new();
        store.data.quickshare.inbox.retain(|it| {
            if it.read && !it.pinned {
                if let Some(p) = &it.file_path {
                    removed.push(p.clone());
                }
                false
            } else {
                true
            }
        });
        let count = before - store.data.quickshare.inbox.len();
        if count > 0 {
            store.save()?;
        }
        (count, removed)
    };
    remove_files(&removed);
    refresh_protocol_files(&app);
    let _ = app.emit("quickshare-changed", ());
    Ok(count)
}

#[tauri::command]
pub fn quickshare_clear_outbox(app: AppHandle, state: State<AppState>) -> Result<usize, String> {
    let (count, removed) = {
        let mut store = state.store.lock().unwrap();
        let count = store.data.quickshare.outbox.len();
        let removed: Vec<String> = store
            .data
            .quickshare
            .outbox
            .iter()
            .filter_map(|i| i.file_path.clone())
            .collect();
        store.data.quickshare.outbox.clear();
        if count > 0 {
            store.save()?;
        }
        (count, removed)
    };
    remove_files(&removed);
    refresh_protocol_files(&app);
    let _ = app.emit("quickshare-changed", ());
    Ok(count)
}

#[tauri::command]
pub fn quickshare_remove_device(app: AppHandle, state: State<AppState>, device_id: String) -> Result<(), String> {
    let mut store = state.store.lock().unwrap();
    store.data.quickshare.devices.retain(|d| d.id != device_id);
    store.save()?;
    drop(store);
    let _ = app.emit("quickshare-changed", ());
    Ok(())
}

fn find_item(state: &AppState, id: &str) -> Option<ShareItem> {
    let store = state.store.lock().unwrap();
    store
        .data
        .quickshare
        .inbox
        .iter()
        .chain(store.data.quickshare.outbox.iter())
        .find(|i| i.id == id)
        .cloned()
}

fn mark_item_read(state: &AppState, id: &str) {
    let mut store = state.store.lock().unwrap();
    if let Some(it) = store.data.quickshare.inbox.iter_mut().find(|i| i.id == id) {
        if !it.read {
            it.read = true;
            let _ = store.save();
        }
    }
}

#[tauri::command]
pub fn quickshare_copy_item(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let item = find_item(&state, &id).ok_or("条目不存在")?;
    mark_item_read(&state, &id);
    if item.kind == "image" {
        let path = item.file_path.clone().ok_or("图片文件缺失")?;
        let bytes = std::fs::read(&path).map_err(|e| format!("读取图片失败：{e}"))?;
        let img = image::load_from_memory(&bytes)
            .map_err(|_| "该图片格式暂不支持复制（如 HEIC），可先另存为或打开查看".to_string())?
            .to_rgba8();
        let (w, h) = img.dimensions();
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img.clone())
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        {
            let mut cb = arboard::Clipboard::new().map_err(|e| format!("无法访问剪贴板：{e}"))?;
            cb.set_image(arboard::ImageData {
                width: w as usize,
                height: h as usize,
                bytes: std::borrow::Cow::Owned(img.as_raw().clone()),
            })
            .map_err(|e| format!("写入剪贴板失败：{e}"))?;
        }
        crate::clipboard::insert_image_history(&app, &state, &img, &png)?;
        return Ok(());
    }
    let text = if !item.url.is_empty() { item.url } else { item.text };
    crate::clipboard::copy_text(text)
}

fn open_external(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let cmd = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(cmd)
            .arg(target)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub fn quickshare_open_item(state: State<AppState>, id: String) -> Result<(), String> {
    let item = find_item(&state, &id).ok_or("条目不存在")?;
    mark_item_read(&state, &id);
    if !item.url.is_empty() {
        let _ = clean_http_url(&item.url).ok_or("仅支持打开 http/https 链接")?;
        return open_external(&item.url);
    }
    let path = item.file_path.ok_or("没有可打开的文件")?;
    if !Path::new(&path).exists() {
        return Err("文件已不存在".into());
    }
    open_external(&path)
}

#[tauri::command]
pub fn quickshare_save_to_note(state: State<AppState>, id: String) -> Result<String, String> {
    let item = find_item(&state, &id).ok_or("条目不存在")?;
    mark_item_read(&state, &id);
    let now = now_ms();
    let title: String = if !item.title.is_empty() {
        item.title.chars().take(60).collect()
    } else if !item.file_name.is_empty() {
        item.file_name.clone()
    } else {
        "快传内容".into()
    };
    let content = match item.kind.as_str() {
        "link" => {
            if item.text.is_empty() || item.text == item.url {
                item.url.clone()
            } else {
                format!("{}\n{}", item.text, item.url)
            }
        }
        "image" | "file" => {
            let mut s = String::new();
            if !item.url.is_empty() {
                s.push_str(&item.url);
                s.push('\n');
            }
            if let Some(p) = &item.file_path {
                s.push_str(p);
            }
            s
        }
        _ => item.text.clone(),
    };
    let note = Note {
        id: new_id(),
        title,
        content,
        pinned: false,
        created_at: now,
        updated_at: now,
    };
    let mut store = state.store.lock().unwrap();
    store.data.notes.insert(0, note.clone());
    store.save()?;
    Ok(note.id)
}

#[tauri::command]
pub async fn quickshare_save_as(app: AppHandle, id: String) -> Result<Option<String>, String> {
    let item = {
        let state = app.state::<AppState>();
        find_item(&state, &id).ok_or("条目不存在")?
    };
    let src = item.file_path.clone().ok_or("该条目没有可保存的文件")?;
    let default_name = if item.file_name.is_empty() { "quick-share-file".to_string() } else { item.file_name.clone() };
    let result = tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>, String> {
        let Some(dest) = rfd::FileDialog::new().set_title("保存快传文件").set_file_name(&default_name).save_file() else {
            return Ok(None);
        };
        std::fs::copy(&src, &dest).map_err(|e| format!("保存失败：{e}"))?;
        Ok(Some(dest.to_string_lossy().to_string()))
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(result)
}

#[tauri::command]
pub fn quickshare_send_text(
    app: AppHandle,
    text: String,
    title: Option<String>,
) -> Result<ShareItem, String> {
    let mut item = build_text_item("", "电脑", Some("text"), title.as_deref().unwrap_or(""), &text, "")?;
    item.direction = "out".into();
    item.read = true;
    item.source_name = computer_name();
    store_outbox_item(&app, item)
}

#[tauri::command]
pub async fn quickshare_send_files_dialog(app: AppHandle) -> Result<usize, String> {
    let files = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new().set_title("选择要发送到手机的文件").pick_files()
    })
    .await
    .map_err(|e| e.to_string())?
    .unwrap_or_default();
    if files.is_empty() {
        return Ok(0);
    }
    let dir = files_dir(&app);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let state = app.state::<AppState>();
    let mut added = 0usize;
    let mut new_items = Vec::new();
    for path in files {
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        if meta.len() > MAX_FILE_BYTES {
            return Err(format!(
                "文件「{}」超过 {} MB 上限",
                path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
                MAX_FILE_BYTES / (1024 * 1024)
            ));
        }
        let original = path.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
        let name = sanitize_file_name(&original);
        let id = new_id();
        let ext = ext_of(&name);
        let dest = dir.join(if ext.is_empty() { id.clone() } else { format!("{id}.{ext}") });
        std::fs::copy(&path, &dest).map_err(|e| format!("复制文件失败：{e}"))?;
        let is_image = is_image_name(&name, None, None);
        let item = ShareItem {
            id,
            direction: "out".into(),
            kind: if is_image { "image".into() } else { "file".into() },
            title: name.clone(),
            text: String::new(),
            url: String::new(),
            file_name: name.clone(),
            file_path: Some(dest.to_string_lossy().to_string()),
            mime: infer_mime(&name).into(),
            size: meta.len(),
            source_device_id: String::new(),
            source_name: computer_name(),
            created_at: now_ms(),
            read: true,
            pinned: false,
        };
        new_items.push(item);
        added += 1;
    }
    // 一次性写入，保持顺序
    let orphans = {
        let mut store = state.store.lock().unwrap();
        for item in new_items.into_iter().rev() {
            store.data.quickshare.outbox.insert(0, item);
        }
        let orphans = trim_share_list(&mut store.data.quickshare.outbox, MAX_OUTBOX);
        store.save()?;
        orphans
    };
    remove_files(&orphans);
    refresh_protocol_files(&app);
    let _ = app.emit("quickshare-changed", ());
    Ok(added)
}

#[tauri::command]
pub fn quickshare_open_dir(app: AppHandle) -> Result<(), String> {
    let dir = files_dir(&app);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        open_external(&dir.to_string_lossy())
    }
}

// ---------------------------------------------------------------------------
// 自定义协议：http://qtfile.localhost/<itemId> → 快传图片原图
// ---------------------------------------------------------------------------

pub fn protocol_response(request: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<std::borrow::Cow<'static, [u8]>> {
    use std::borrow::Cow;
    use tauri::http::{header, Response, StatusCode};
    let bad = |code: StatusCode| {
        Response::builder()
            .status(code)
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .body(Cow::Borrowed(&b""[..]))
            .unwrap()
    };
    let path = request.uri().path().trim_start_matches('/');
    let id = path.split('/').next().unwrap_or("");
    if id.is_empty() {
        return bad(StatusCode::NOT_FOUND);
    }
    // 通过全局 AppHandle? 协议回调没有 AppHandle，使用 tauri 全局状态不可得；
    // 因此改为协议路径携带文件 id，由 server 模块外部注入 store 快照。
    // 这里调用本模块的只读查询（见 set_protocol_store_paths）。
    let Some(path_str) = protocol_lookup_file(id) else {
        return bad(StatusCode::NOT_FOUND);
    };
    let Ok(bytes) = std::fs::read(&path_str) else {
        return bad(StatusCode::NOT_FOUND);
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, infer_mime(&path_str))
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(Cow::Owned(bytes))
        .unwrap()
}

// 供 lib.rs 在每次状态变化时刷新：id -> 文件绝对路径（仅图片）
static PROTOCOL_FILES: std::sync::OnceLock<Mutex<std::collections::HashMap<String, String>>> = std::sync::OnceLock::new();

fn protocol_map() -> &'static Mutex<std::collections::HashMap<String, String>> {
    PROTOCOL_FILES.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

fn protocol_lookup_file(id: &str) -> Option<String> {
    protocol_map().lock().ok()?.get(id).cloned()
}

/// 刷新自定义协议可读取的图片清单（只暴露 image 条目，绝不暴露任意文件）
pub fn refresh_protocol_files(app: &AppHandle) {
    let mut map = std::collections::HashMap::new();
    if let Some(st) = app.try_state::<AppState>() {
        if let Ok(store) = st.store.lock() {
            for it in store
                .data
                .quickshare
                .inbox
                .iter()
                .chain(store.data.quickshare.outbox.iter())
            {
                if it.kind == "image" {
                    if let Some(p) = &it.file_path {
                        map.insert(it.id.clone(), p.clone());
                    }
                }
            }
        }
    }
    if let Ok(mut guard) = protocol_map().lock() {
        *guard = map;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_names_blocks_traversal_and_illegal_chars() {
        assert_eq!(sanitize_file_name("../../evil.exe"), "evil.exe");
        assert_eq!(sanitize_file_name("a<b>:c?.png"), "abc.png");
        assert_eq!(sanitize_file_name("   "), "file");
        assert_eq!(sanitize_file_name(".hidden"), "hidden");
        assert_eq!(sanitize_file_name("照片.JPG"), "照片.JPG");
    }

    #[test]
    fn mime_and_image_detection() {
        assert_eq!(infer_mime("a.PNG"), "image/png");
        assert_eq!(infer_mime("a.heic"), "image/heic");
        assert_eq!(infer_mime("noext"), "application/octet-stream");
        assert!(is_image_name("x.webp", None, None));
        assert!(is_image_name("x", Some("image"), None));
        assert!(!is_image_name("x.txt", Some("file"), Some("text/plain")));
    }

    #[test]
    fn classify_link_and_text() {
        let link = build_text_item("d1", "iPhone", None, "示例文章", "https://example.com/a", "").unwrap();
        assert_eq!(link.kind, "link");
        assert_eq!(link.url, "https://example.com/a");
        assert_eq!(link.title, "示例文章");
        let bare = build_text_item("d1", "iPhone", None, "", "https://example.com/a", "").unwrap();
        assert_eq!(bare.kind, "link");
        assert_eq!(bare.title, "example.com");
        let text = build_text_item("d1", "iPhone", None, "", "看这个 https://example.com/a 很赞", "").unwrap();
        assert_eq!(text.kind, "text");
        assert_eq!(text.url, "https://example.com/a");
        let explicit = build_text_item("d1", "iPhone", Some("link"), "", "https://example.com/b", "").unwrap();
        assert_eq!(explicit.kind, "link");
        assert!(build_text_item("d1", "iPhone", None, "", "javascript:alert(1)", "").is_err() == false);
        assert!(build_text_item("d1", "iPhone", Some("link"), "", "", "javascript:alert(1)").is_err());
        assert!(build_text_item("d1", "iPhone", None, "", "", "").is_err());
    }

    #[test]
    fn trim_keeps_pinned_and_collects_orphans() {
        let mk = |id: &str, pinned: bool, file: Option<&str>| ShareItem {
            id: id.into(),
            pinned,
            file_path: file.map(|s| s.to_string()),
            ..Default::default()
        };
        let mut items = vec![
            mk("a", true, Some("a.png")),
            mk("b", false, Some("b.png")),
            mk("c", false, Some("c.png")),
            mk("d", false, Some("d.png")),
        ];
        let orphans = trim_share_list(&mut items, 2);
        assert_eq!(orphans, vec!["d.png".to_string()]);
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "b", "c"]);
    }

    #[test]
    fn token_hash_constant_time_and_device_lookup() {
        let token = random_token_hex();
        assert_eq!(token.len(), 64);
        assert_eq!(stable_url_for(17890, true), "http://quicktoolbox.local:17890");
        assert_eq!(stable_url_for(17890, false), "");
        assert_eq!(stable_url_for(0, true), "");
        assert_eq!(random_pair_code().len(), 6);
        let hash = sha256_hex(token.as_bytes());
        assert_eq!(hash.len(), 64);
        assert!(constant_time_eq(&hash, &sha256_hex(token.as_bytes())));
        assert!(!constant_time_eq(&hash, "deadbeef"));
        assert_ne!(random_token_hex(), token);
        let code = random_pair_code();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
    }
}