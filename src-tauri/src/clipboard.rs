//! 剪贴板插件后端
//!
//! - 后台线程每 350ms 轮询系统剪贴板（文本优先，其次图片），新内容写入历史并广播 `clipboard-changed`
//! - 提供历史查询 / 复制回写 / 收藏 / 删除 / 清空 命令
//! - 「置顶到桌面」：为条目创建一个无边框、总在最前的便签 WebviewWindow（label = `pin-<id>`）

use crate::store::{insert_clip_item, new_id, now_ms, trim_text_preview, ClipItem, PinEntry};
use crate::AppState;
use arboard::{Clipboard, ImageData};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde::Serialize;
use std::borrow::Cow;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Position, State, WebviewUrl, WebviewWindowBuilder};

const POLL_INTERVAL_MS: u64 = 350;

fn hash_str(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn hash_bytes(b: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    b.hash(&mut h);
    h.finish()
}

/// 启动剪贴板监听线程
pub fn start_monitor(app: AppHandle) {
    std::thread::spawn(move || {
        let mut clipboard: Option<Clipboard> = None;
        loop {
            std::thread::sleep(Duration::from_millis(POLL_INTERVAL_MS));
            if clipboard.is_none() {
                clipboard = Clipboard::new().ok();
            }
            let Some(cb) = clipboard.as_mut() else { continue };

            // 文本优先；剪贴板为空或只有图片时 get_text 会返回错误
            if let Ok(text) = cb.get_text() {
                if !text.trim().is_empty() {
                    record_text(&app, text);
                }
                continue;
            }
            if let Ok(img) = cb.get_image() {
                record_image(&app, img);
            }
        }
    });
}

/// 启动时把当前剪贴板内容记为「已见过」，避免把启动前的内容误记入历史
pub fn prime_hashes(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Ok(mut cb) = Clipboard::new() else { return };
    if let Ok(text) = cb.get_text() {
        if !text.trim().is_empty() {
            *state.last_text_hash.lock().unwrap() = Some(hash_str(&text));
            return;
        }
    }
    if let Ok(img) = cb.get_image() {
        *state.last_image_hash.lock().unwrap() = Some(hash_bytes(&img.bytes));
    }
}

fn record_text(app: &AppHandle, text: String) {
    let state = app.state::<AppState>();
    let h = hash_str(&text);
    {
        let mut last = state.last_text_hash.lock().unwrap();
        if *last == Some(h) {
            return;
        }
        *last = Some(h);
    }
    *state.last_image_hash.lock().unwrap() = None;

    let item = ClipItem {
        id: new_id(),
        kind: "text".to_string(),
        preview: trim_text_preview(&text, 160),
        chars: text.chars().count(),
        text,
        image_path: None,
        created_at: now_ms(),
        pinned: false,
    };

    {
        let mut store = state.store.lock().unwrap();
        let max = store.data.settings.clipboard_max_items;
        let orphans = insert_clip_item(&mut store.data.clipboard, item, max);
        let dir = store.images_dir();
        for p in &orphans {
            let _ = std::fs::remove_file(dir.join(p));
        }
        let _ = store.save();
    }
    let _ = app.emit("clipboard-changed", ());
}

/// 把一张已经编码好的 PNG 写入剪贴板历史（图片条目）。
/// `dedupe_hash` 为 Some 时同步写入系统剪贴板去重哈希（调用方已把同一张图设置到剪贴板）；
/// 仅置顶、不改系统剪贴板时传 None，避免干扰剪贴板监听线程的去重判断。
pub fn insert_png_history(
    app: &AppHandle,
    state: &AppState,
    width: u32,
    height: u32,
    png_bytes: &[u8],
    dedupe_hash: Option<u64>,
) -> Result<String, String> {
    if let Some(h) = dedupe_hash {
        *state.last_image_hash.lock().unwrap() = Some(h);
        *state.last_text_hash.lock().unwrap() = None;
    }
    let id = new_id();
    let file_name = format!("{id}.png");
    let mut store = state.store.lock().unwrap();
    let path = store.images_dir().join(&file_name);
    std::fs::write(&path, png_bytes).map_err(|e| e.to_string())?;
    let item = ClipItem {
        id: id.clone(),
        kind: "image".to_string(),
        text: String::new(),
        image_path: Some(file_name),
        preview: format!("图片 {width}×{height}"),
        created_at: now_ms(),
        pinned: false,
        chars: 0,
    };
    let max = store.data.settings.clipboard_max_items;
    let orphans = insert_clip_item(&mut store.data.clipboard, item, max);
    let dir = store.images_dir();
    for p in &orphans {
        let _ = std::fs::remove_file(dir.join(p));
    }
    let _ = store.save();
    drop(store);
    let _ = app.emit("clipboard-changed", ());
    Ok(id)
}

/// 截屏插件用：把已经解码的 RGBA 图片写入剪贴板历史，并更新去重哈希。
pub fn insert_image_history(
    app: &AppHandle,
    state: &AppState,
    rgba: &image::RgbaImage,
    png_bytes: &[u8],
) -> Result<String, String> {
    let h = hash_bytes(rgba.as_raw());
    let (w, hgt) = rgba.dimensions();
    insert_png_history(app, state, w, hgt, png_bytes, Some(h))
}

/// 主屏缩放比与逻辑可用尺寸（用于把图片物理像素换算成屏幕上的原始显示尺寸）。
fn pin_monitor_box(app: &AppHandle) -> (f64, f64, f64) {
    let (s, mw, mh) = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| {
            let s = m.scale_factor().max(1.0);
            (s, m.size().width as f64 / s, m.size().height as f64 / s)
        })
        .unwrap_or((1.0, 1920.0, 1080.0));
    (s.max(1.0), mw, mh)
}

fn fit_image_pin_size_in(scale: f64, max_w: f64, max_h: f64, pixel_w: u32, pixel_h: u32) -> (u32, u32) {
    let lw = (pixel_w.max(1) as f64 / scale).ceil();
    let lh = (pixel_h.max(1) as f64 / scale).ceil();
    let k = (max_w / lw).min(max_h / lh).min(1.0);
    let w = (lw * k).ceil().max(16.0) as u32;
    let h = (lh * k).ceil().max(16.0) as u32;
    (w, h)
}

/// 图片置顶窗的初始逻辑尺寸：按主屏缩放比换算成屏幕上的原始显示尺寸（截了多大就多大），
/// 超过主屏时等比缩小到屏内，保证窗口不越出屏幕。
pub fn fit_image_pin_size(app: &AppHandle, pixel_w: u32, pixel_h: u32) -> (u32, u32) {
    let (s, max_w, max_h) = pin_monitor_box(app);
    fit_image_pin_size_in(s, max_w, max_h, pixel_w, pixel_h)
}

fn record_image(app: &AppHandle, img: ImageData) {
    let state = app.state::<AppState>();
    let h = hash_bytes(&img.bytes);
    {
        let mut last = state.last_image_hash.lock().unwrap();
        if *last == Some(h) {
            return;
        }
        *last = Some(h);
    }
    *state.last_text_hash.lock().unwrap() = None;

    let Some(rgba) = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.to_vec())
    else {
        return;
    };

    let mut store = state.store.lock().unwrap();
    let id = new_id();
    let file_name = format!("{id}.png");
    let path = store.images_dir().join(&file_name);
    if rgba.save(&path).is_err() {
        return;
    }
    let item = ClipItem {
        id,
        kind: "image".to_string(),
        text: String::new(),
        image_path: Some(file_name),
        preview: format!("图片 {}×{}", img.width, img.height),
        created_at: now_ms(),
        pinned: false,
        chars: 0,
    };
    let max = store.data.settings.clipboard_max_items;
    let orphans = insert_clip_item(&mut store.data.clipboard, item, max);
    let dir = store.images_dir();
    for p in &orphans {
        let _ = std::fs::remove_file(dir.join(p));
    }
    let _ = store.save();
    drop(store);
    let _ = app.emit("clipboard-changed", ());
}

// ---------------------------------------------------------------------------
// 置顶便签窗
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PinData {
    pub entry: PinEntry,
    pub item: Option<ClipItem>,
}

fn pin_label(pin_id: &str) -> String {
    format!("pin-{pin_id}")
}

/// 创建（或聚焦）某个置顶便签窗。
///
/// `entry.width / entry.height` 为逻辑像素；`entry.x / entry.y` 为物理像素。
/// 本函数会等待事件循环完成窗口创建/查询，必须从非主线程调用
/// （所以命令声明为 async，`restore_pins` 也放在独立线程里执行）。
pub fn create_pin_window(app: &AppHandle, entry: &PinEntry) -> Result<(), String> {
    let label = pin_label(&entry.id);
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    // 图片置顶窗要求 1:1 纯图展示：不设 220×140 最小尺寸下限，窗口可精确等于小图尺寸；
    // 文字便签仍保留便于阅读的最小尺寸。
    let is_image = app
        .try_state::<AppState>()
        .map(|st| {
            let store = st.store.lock().unwrap();
            store
                .data
                .clipboard
                .iter()
                .any(|it| it.id == entry.item_id && it.kind == "image")
        })
        .unwrap_or(false);
    let (min_w, min_h) = if is_image { (16.0, 16.0) } else { (220.0, 140.0) };
    let w0 = (entry.width as f64).max(min_w);
    let h0 = (entry.height as f64).max(min_h);
    // 便签窗与主面板加载同一份前端；不通过 URL 查询串传参（避免路径解析问题），
    // 前端直接根据窗口 label（"pin-<pinId>"）识别自己是哪个置顶便签。
    let url = WebviewUrl::App("index.html".into());
    let win = WebviewWindowBuilder::new(app, &label, url)
        .title("QuickToolbox · 置顶")
        .inner_size(w0, h0)
        .min_inner_size(min_w, min_h)
        .decorations(false)
        .transparent(true)
        .skip_taskbar(true)
        .always_on_top(entry.always_on_top)
        .resizable(true)
        .visible(true)
        .build()
        .map_err(|e| e.to_string())?;

    let monitor = win.primary_monitor().ok().flatten();
    let scale = monitor
        .as_ref()
        .map(|m| m.scale_factor())
        .unwrap_or(1.0)
        .max(1.0);
    let _ = win.set_size(LogicalSize::new(w0, h0));
    match (entry.x, entry.y) {
        (Some(x), Some(y)) => {
            let _ = win.set_position(Position::Physical(PhysicalPosition::new(x, y)));
        }
        _ => {
            // 显式按主屏物理尺寸居中（win.center() 在无边框透明窗上不一定生效）
            if let Some(m) = monitor {
                let mw = m.size().width as f64;
                let mh = m.size().height as f64;
                let ww = entry.width as f64 * scale;
                let wh = entry.height as f64 * scale;
                let x = m.position().x as f64 + ((mw - ww) / 2.0).max(0.0);
                let y = m.position().y as f64 + ((mh - wh) / 2.0).max(0.0);
                let _ = win.set_position(Position::Physical(PhysicalPosition::new(
                    x.round() as i32,
                    y.round() as i32,
                )));
            }
        }
    }
    Ok(())
}

/// 启动时恢复上次未关闭的置顶便签窗；旧版本留下的图片置顶窗（默认小尺寸）
/// 自动迁移为 1:1 原始显示尺寸。
pub fn restore_pins(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (mon_scale, max_w, max_h) = pin_monitor_box(app);
    let (pins, migrated) = {
        let store = state.store.lock().unwrap();
        let dir = store.images_dir();
        let mut pins = store.data.pins.clone();
        let mut migrated = false;
        for p in pins.iter_mut() {
            // 仅迁移旧默认尺寸区间（≤420×340），保留用户手动放大后的尺寸
            if p.width > 420 || p.height > 340 {
                continue;
            }
            let Some(file) = store
                .data
                .clipboard
                .iter()
                .find(|it| it.id == p.item_id && it.kind == "image")
                .and_then(|it| it.image_path.clone())
            else {
                continue;
            };
            if let Ok((w, h)) = image::image_dimensions(dir.join(file)) {
                let (lw, lh) = fit_image_pin_size_in(mon_scale, max_w, max_h, w, h);
                if lw != p.width || lh != p.height {
                    p.width = lw;
                    p.height = lh;
                    migrated = true;
                }
            }
        }
        (pins, migrated)
    };
    if migrated {
        let mut store = state.store.lock().unwrap();
        store.data.pins = pins.clone();
        let _ = store.save();
    }
    for p in pins {
        let _ = create_pin_window(app, &p);
    }
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn clipboard_list(state: State<AppState>, query: Option<String>, kind: Option<String>) -> Vec<ClipItem> {
    let store = state.store.lock().unwrap();
    let q = query.unwrap_or_default().trim().to_lowercase();
    let kind = kind.unwrap_or_else(|| "all".to_string());
    store
        .data
        .clipboard
        .iter()
        .filter(|it| match kind.as_str() {
            "text" => it.kind == "text",
            "image" => it.kind == "image",
            "pinned" => it.pinned,
            _ => true,
        })
        .filter(|it| q.is_empty() || it.text.to_lowercase().contains(&q))
        .cloned()
        .collect()
}

#[tauri::command]
pub fn clipboard_copy(state: State<AppState>, id: String) -> Result<(), String> {
    let item = {
        let store = state.store.lock().unwrap();
        store.data.clipboard.iter().find(|it| it.id == id).cloned().ok_or("条目不存在")?
    };
    let mut cb = Clipboard::new().map_err(|e| e.to_string())?;
    if item.kind == "image" {
        let file = item.image_path.clone().ok_or("图片文件缺失")?;
        let dir = state.store.lock().unwrap().images_dir();
        let img = image::open(dir.join(file)).map_err(|e| e.to_string())?.to_rgba8();
        let (w, h) = img.dimensions();
        let bytes = img.into_raw();
        *state.last_image_hash.lock().unwrap() = Some(hash_bytes(&bytes));
        *state.last_text_hash.lock().unwrap() = None;
        cb.set_image(ImageData {
            width: w as usize,
            height: h as usize,
            bytes: Cow::Owned(bytes),
        })
        .map_err(|e| e.to_string())
    } else {
        *state.last_text_hash.lock().unwrap() = Some(hash_str(&item.text));
        *state.last_image_hash.lock().unwrap() = None;
        cb.set_text(item.text).map_err(|e| e.to_string())
    }
}

/// 把一段文本写入系统剪贴板（翻译结果、便签复制等用）。
/// 不改动去重哈希，因此这次复制也会被剪贴板历史正常记录。
#[tauri::command]
pub fn copy_text(text: String) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_text(text).map_err(|e| e.to_string())
}

fn close_pin_windows(app: &AppHandle, pins: &[PinEntry]) {
    for p in pins {
        if let Some(w) = app.get_webview_window(&pin_label(&p.id)) {
            let _ = w.close();
        }
    }
}

#[tauri::command]
pub fn clipboard_delete(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let (orphan, dead_pins) = {
        let mut store = state.store.lock().unwrap();
        let Some(pos) = store.data.clipboard.iter().position(|it| it.id == id) else {
            return Ok(());
        };
        let removed = store.data.clipboard.remove(pos);
        let dead: Vec<PinEntry> = store.data.pins.iter().filter(|p| p.item_id == id).cloned().collect();
        store.data.pins.retain(|p| p.item_id != id);
        let _ = store.save();
        (removed.image_path, dead)
    };
    if let Some(file) = orphan {
        let dir = state.store.lock().unwrap().images_dir();
        let _ = std::fs::remove_file(dir.join(file));
    }
    close_pin_windows(&app, &dead_pins);
    let _ = app.emit("clipboard-changed", ());
    Ok(())
}

#[tauri::command]
pub fn clipboard_clear(app: AppHandle, state: State<AppState>, keep_pinned: bool) -> Result<usize, String> {
    let (removed_count, orphans, dead_pins) = {
        let mut store = state.store.lock().unwrap();
        let mut kept = Vec::new();
        let mut orphans = Vec::new();
        let mut removed = 0usize;
        let mut removed_ids = Vec::new();
        for it in store.data.clipboard.drain(..) {
            if keep_pinned && it.pinned {
                kept.push(it);
            } else {
                removed += 1;
                removed_ids.push(it.id.clone());
                if let Some(p) = it.image_path {
                    orphans.push(p);
                }
            }
        }
        store.data.clipboard = kept;
        let dead: Vec<PinEntry> = store
            .data
            .pins
            .iter()
            .filter(|p| removed_ids.contains(&p.item_id))
            .cloned()
            .collect();
        store.data.pins.retain(|p| !removed_ids.contains(&p.item_id));
        let _ = store.save();
        (removed, orphans, dead)
    };
    let dir = state.store.lock().unwrap().images_dir();
    for f in &orphans {
        let _ = std::fs::remove_file(dir.join(f));
    }
    close_pin_windows(&app, &dead_pins);
    let _ = app.emit("clipboard-changed", ());
    Ok(removed_count)
}

#[tauri::command]
pub fn clipboard_set_pinned(state: State<AppState>, id: String, pinned: bool) -> Result<(), String> {
    let mut store = state.store.lock().unwrap();
    if let Some(it) = store.data.clipboard.iter_mut().find(|it| it.id == id) {
        it.pinned = pinned;
        store.save()?;
    }
    Ok(())
}

#[tauri::command]
pub fn get_image_data_url(state: State<AppState>, item_id: String) -> Result<String, String> {
    let path = {
        let store = state.store.lock().unwrap();
        let it = store.data.clipboard.iter().find(|i| i.id == item_id).ok_or("条目不存在")?;
        let file = it.image_path.clone().ok_or("不是图片条目")?;
        store.images_dir().join(file)
    };
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    Ok(format!("data:image/png;base64,{}", B64.encode(bytes)))
}

// 注意：涉及窗口创建/关闭等异步窗口操作的命令必须是 async，
// 否则在主线程同步执行时等待事件循环响应会死锁（窗口只剩空壳）。
#[tauri::command]
pub async fn clipboard_pin_to_desktop(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<PinEntry, String> {
    // 同一条目已置顶则直接聚焦
    let existing: Option<PinEntry> = {
        let store = state.store.lock().unwrap();
        store.data.pins.iter().find(|p| p.item_id == id).cloned()
    };
    if let Some(p) = existing {
        let _ = create_pin_window(&app, &p);
        return Ok(p);
    }

    let (mon_scale, max_w, max_h) = pin_monitor_box(&app);
    let entry = {
        let mut store = state.store.lock().unwrap();
        let (is_image, image_file) = store
            .data
            .clipboard
            .iter()
            .find(|i| i.id == id)
            .map(|i| (i.kind == "image", i.image_path.clone()))
            .ok_or("条目不存在")?;
        let (width, height) = if is_image {
            let dir = store.images_dir();
            match image_file
                .as_ref()
                .and_then(|f| image::image_dimensions(dir.join(f)).ok())
            {
                Some((w, h)) => fit_image_pin_size_in(mon_scale, max_w, max_h, w, h),
                None => (360, 260),
            }
        } else {
            (360, 260)
        };
        let entry = PinEntry {
            id: new_id(),
            item_id: id,
            x: None,
            y: None,
            width,
            height,
            always_on_top: true,
        };
        store.data.pins.push(entry.clone());
        store.save()?;
        entry
    };
    create_pin_window(&app, &entry)?;
    Ok(entry)
}

#[tauri::command]
pub fn pin_get(state: State<AppState>, pin_id: String) -> Result<PinData, String> {
    let store = state.store.lock().unwrap();
    let entry = store.data.pins.iter().find(|p| p.id == pin_id).cloned().ok_or("置顶条目不存在")?;
    let item = store.data.clipboard.iter().find(|i| i.id == entry.item_id).cloned();
    Ok(PinData { entry, item })
}

#[tauri::command]
pub async fn pin_close(app: AppHandle, state: State<'_, AppState>, pin_id: String) -> Result<(), String> {
    {
        let mut store = state.store.lock().unwrap();
        store.data.pins.retain(|p| p.id != pin_id);
        let _ = store.save();
    }
    if let Some(w) = app.get_webview_window(&pin_label(&pin_id)) {
        let _ = w.close();
    }
    Ok(())
}

#[tauri::command]
pub async fn pin_set_always_on_top(app: AppHandle, state: State<'_, AppState>, pin_id: String, value: bool) -> Result<(), String> {
    {
        let mut store = state.store.lock().unwrap();
        if let Some(p) = store.data.pins.iter_mut().find(|p| p.id == pin_id) {
            p.always_on_top = value;
        }
        let _ = store.save();
    }
    if let Some(w) = app.get_webview_window(&pin_label(&pin_id)) {
        let _ = w.set_always_on_top(value);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::fit_image_pin_size_in;

    #[test]
    fn image_pin_size_matches_original_screen_size() {
        // 200% 缩放：1000×600 物理像素 → 500×300 逻辑像素（与原选区在屏幕上逐像素同大）
        assert_eq!(fit_image_pin_size_in(2.0, 1920.0, 1080.0, 1000, 600), (500, 300));
        // 100% 缩放保持原始像素尺寸
        assert_eq!(fit_image_pin_size_in(1.0, 1920.0, 1080.0, 800, 600), (800, 600));
        // 非整数缩放比向上取整，避免窗口比图片小 1px 导致初始 fit 被缩小
        assert_eq!(fit_image_pin_size_in(1.25, 1920.0, 1080.0, 500, 300), (400, 240));
        // 超过主屏的图片等比缩进屏内（保持宽高比，不越界）
        let (w, h) = fit_image_pin_size_in(2.0, 1920.0, 1080.0, 7680, 4320);
        assert_eq!((w, h), (1920, 1080));
        let (w, h) = fit_image_pin_size_in(1.0, 1000.0, 500.0, 2000, 500);
        assert_eq!((w, h), (1000, 250));
        // 极小图保底 16×16，避免 0 尺寸窗口
        assert_eq!(fit_image_pin_size_in(2.0, 1920.0, 1080.0, 10, 10), (16, 16));
    }
}