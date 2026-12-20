//! 高级截屏插件后端
//!
//! - 原生 GDI 抓取虚拟桌面并按显示器裁切（RGB 物理像素，支持 HiDPI / 多屏）
//! - 冻结帧用「快速 PNG（fdeflate Fast + Up 滤波）」编码驻留内存，由 `qtshot` 协议直接回传
//!   （编码远快于默认 PNG，体积又远小于未压缩位图，避免落盘与传输解码瓶颈）
//! - 枚举顶层窗口，供前端做「指向窗口单击即选中」的智能窗口识别
//! - 为每个显示器创建一个全屏覆盖层窗口（`shot-overlay-<idx>`），前端加载冻结截图并完成框选 / 标注
//! - 延时截屏倒计时小窗（`shot-countdown-<秒>`）
//! - 复制到剪贴板 / 另存为 PNG / 钉在桌面（1:1 原始显示尺寸）/ 打开保存目录
//! - 提供 `start_capture` 给全局快捷键、托盘菜单与前端工作台调用

use crate::store::{new_id, PinEntry};
use crate::AppState;
use arboard::{Clipboard, ImageData};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde::Serialize;
use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindowBuilder,
};

/// 当前一次截屏会话（同一时间只允许一个）
struct ShotSession {
    token: String,
    /// 各显示器的冻结帧（快速 PNG 字节），会话期间常驻内存，避免读写临时文件
    frames: Vec<Vec<u8>>,
    mode: String,
    cursor_monitor: usize,
    monitors: Vec<ShotMonitor>,
    windows: Vec<ShotWindow>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotMonitor {
    index: usize,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
    is_primary: bool,
    is_cursor: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotWindow {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    title: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotOverlayInfo {
    index: usize,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
    is_cursor: bool,
    image_url: String,
    windows: Vec<ShotWindow>,
    mode: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotActionResult {
    canceled: bool,
    path: String,
}

static SESSION: Mutex<Option<ShotSession>> = Mutex::new(None);
static CAPTURING: AtomicBool = AtomicBool::new(false);
static COUNTDOWN_CANCEL: AtomicBool = AtomicBool::new(false);
static SHOT_SEQ: Mutex<u64> = Mutex::new(0);

const COUNTDOWN_PREFIX: &str = "shot-countdown-";
const OVERLAY_PREFIX: &str = "shot-overlay-";

fn overlay_label(index: usize) -> String {
    format!("{OVERLAY_PREFIX}{index}")
}

fn next_token() -> String {
    let mut seq = SHOT_SEQ.lock().unwrap();
    *seq = seq.wrapping_add(1);
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("s{t:032x}_{:04}", *seq)
}

// ---------------------------------------------------------------------------
// 自定义协议：qtshot://<token>/mon<idx>.png
// ---------------------------------------------------------------------------

pub fn protocol_response(
    request: &tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Cow<'static, [u8]>> {
    use tauri::http::{header, Response, StatusCode};
    let path = request.uri().path().trim_start_matches('/');
    let mut frame: Option<Vec<u8>> = None;
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() == 2 {
        let (token, file) = (parts[0], parts[1]);
        let index = file
            .strip_prefix("mon")
            .and_then(|rest| rest.strip_suffix(".png"))
            .and_then(|n| n.parse::<usize>().ok());
        if let Some(index) = index {
            if let Ok(guard) = SESSION.lock() {
                if let Some(s) = guard.as_ref() {
                    if s.token == token {
                        frame = s.frames.get(index).cloned();
                    }
                }
            }
        }
    }
    match frame {
        Some(b) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/png")
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .header(header::CACHE_CONTROL, "no-store")
            .body(Cow::Owned(b))
            .unwrap(),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .body(Cow::Borrowed(&b""[..]))
            .unwrap(),
    }
}

fn image_url(token: &str, index: usize) -> String {
    #[cfg(windows)]
    {
        format!("http://qtshot.localhost/{token}/mon{index}.png")
    }
    #[cfg(not(windows))]
    {
        format!("qtshot://localhost/{token}/mon{index}.png")
    }
}

// ---------------------------------------------------------------------------
// 屏幕捕获 + 窗口枚举
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod native {
    use super::{ShotWindow, ShotMonitor};
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
        DIB_RGB_COLORS, SRCCOPY,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowW, GetCursorPos, GetSystemMetrics, GetWindowLongW, GetWindowRect,
        GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        SetWindowPos, GWL_EXSTYLE, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_TOOLWINDOW,
    };

    pub fn cursor_pos() -> (i32, i32) {
        let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut pt);
        }
        (pt.x, pt.y)
    }

    /// 抓取整个虚拟桌面并裁切成每块显示器对应的 RGBA 图像（物理像素）。
    pub fn capture_desktop(monitors: &[ShotMonitor]) -> Result<Vec<image::RgbaImage>, String> {
        if monitors.is_empty() {
            return Err("未找到显示器".into());
        }
        unsafe {
            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if vw <= 0 || vh <= 0 {
                return Err("无法获取虚拟桌面尺寸".into());
            }
            let screen_dc = GetDC(std::ptr::null_mut());
            if screen_dc.is_null() {
                return Err("无法获取屏幕设备上下文".into());
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                return Err("无法创建内存设备上下文".into());
            }
            let bmp = CreateCompatibleBitmap(screen_dc, vw, vh);
            if bmp.is_null() {
                DeleteDC(mem_dc);
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                return Err("无法创建位图".into());
            }
            let old = SelectObject(mem_dc, bmp);
            let ok = BitBlt(
                mem_dc,
                0,
                0,
                vw,
                vh,
                screen_dc,
                vx,
                vy,
                (SRCCOPY | CAPTUREBLT) as u32,
            );
            if ok == 0 {
                SelectObject(mem_dc, old);
                DeleteObject(bmp);
                DeleteDC(mem_dc);
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                return Err("屏幕捕获失败（BitBlt）".into());
            }
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: vw,
                biHeight: -vh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            };
            let mut buf: Vec<u8> = vec![0u8; (vw as usize) * (vh as usize) * 4];
            let lines = GetDIBits(
                mem_dc,
                bmp,
                0,
                vh as u32,
                buf.as_mut_ptr() as *mut c_void,
                &mut bmi,
                DIB_RGB_COLORS as u32,
            );
            SelectObject(mem_dc, old);
            DeleteObject(bmp);
            DeleteDC(mem_dc);
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            if lines == 0 {
                return Err("读取屏幕位图失败（GetDIBits）".into());
            }
            // BGRA -> RGBA，并强制 alpha = 255
            for px in buf.chunks_exact_mut(4) {
                px.swap(0, 2);
                px[3] = 255;
            }
            let full = image::RgbaImage::from_raw(vw as u32, vh as u32, buf)
                .ok_or_else(|| "屏幕位图尺寸异常".to_string())?;
            // 单屏（或整块虚拟桌面正好由一块屏覆盖）时直接复用，省掉一次 33MB 级拷贝
            if monitors.len() == 1 {
                let m = &monitors[0];
                let ox = (m.x - vx).max(0) as u32;
                let oy = (m.y - vy).max(0) as u32;
                if ox == 0 && oy == 0 && m.width == vw as u32 && m.height == vh as u32 {
                    return Ok(vec![full]);
                }
            }
            let mut out = Vec::with_capacity(monitors.len());
            for m in monitors {
                let ox = (m.x - vx).max(0) as u32;
                let oy = (m.y - vy).max(0) as u32;
                let w = m.width.min(vw as u32 - ox.min(vw as u32));
                let h = m.height.min(vh as u32 - oy.min(vh as u32));
                if w == 0 || h == 0 {
                    out.push(image::RgbaImage::new(1, 1));
                    continue;
                }
                let cropped = image::imageops::crop_imm(&full, ox, oy, w, h).to_image();
                out.push(cropped);
            }
            Ok(out)
        }
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
        let list = &mut *(lparam as *mut Vec<ShotWindow>);
        if hwnd.is_null() {
            return 1;
        }
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return 1;
        }
        // 跳过工具窗口（浮动工具栏、输入法等）
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW as u32) != 0 {
            return 1;
        }
        // 跳过本进程窗口
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() {
            return 1;
        }
        // 跳过 DWM 隐藏（cloaked）的 UWP 后台窗口
        let mut cloaked: u32 = 0;
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        );
        if hr == 0 && cloaked != 0 {
            return 1;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return 1;
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
        if n <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&buf[..n as usize]);
        let title = title.trim().to_string();
        if title.is_empty() || title == "Program Manager" {
            return 1;
        }
        // 优先使用 DWM 可见边框（不含 Win10 不可见阴影边距）
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let mut got = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut rect as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        ) == 0;
        if !got {
            got = GetWindowRect(hwnd, &mut rect) != 0;
        }
        if !got {
            return 1;
        }
        let w = (rect.right - rect.left).max(0) as u32;
        let h = (rect.bottom - rect.top).max(0) as u32;
        if w < 80 || h < 60 {
            return 1;
        }
        list.push(ShotWindow {
            x: rect.left,
            y: rect.top,
            width: w,
            height: h,
            title,
        });
        1
    }

    pub fn enum_windows() -> Vec<ShotWindow> {
        let mut list: Vec<ShotWindow> = Vec::new();
        unsafe {
            EnumWindows(Some(enum_proc), &mut list as *mut Vec<ShotWindow> as LPARAM);
        }
        list
    }

    /// 把标题为 `title` 的系统对话框（#32770）移动到指定屏幕区域的正中央。
    /// rfd 挂到全屏覆盖层后系统会把对话框摆到左上角，这里在对话框出现后做一次居中兜底。
    pub fn center_dialog(title: &str, area_x: i32, area_y: i32, area_w: i32, area_h: i32) -> bool {
        let cls: Vec<u16> = "#32770".encode_utf16().chain(std::iter::once(0)).collect();
        let ttl: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let hwnd = FindWindowW(cls.as_ptr(), ttl.as_ptr());
            if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
                return false;
            }
            let mut r = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(hwnd, &mut r) == 0 {
                return false;
            }
            let w = (r.right - r.left).max(0);
            let h = (r.bottom - r.top).max(0);
            if w <= 0 || h <= 0 {
                return false;
            }
            let x = area_x + ((area_w - w) / 2).max(0);
            let y = area_y + ((area_h - h) / 2).max(0);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            true
        }
    }
}

#[cfg(not(windows))]
mod native {
    use super::{ShotMonitor, ShotWindow};
    pub fn cursor_pos() -> (i32, i32) {
        (0, 0)
    }
    pub fn capture_desktop(_monitors: &[ShotMonitor]) -> Result<Vec<image::RgbaImage>, String> {
        Err("当前平台暂不支持截屏".into())
    }
    pub fn enum_windows() -> Vec<ShotWindow> {
        Vec::new()
    }
    pub fn center_dialog(_title: &str, _x: i32, _y: i32, _w: i32, _h: i32) -> bool {
        false
    }
}

fn monitor_cursor_index(monitors: &[ShotMonitor], cx: i32, cy: i32) -> usize {
    monitors
        .iter()
        .position(|m| {
            let x2 = m.x + m.width as i32;
            let y2 = m.y + m.height as i32;
            cx >= m.x && cx < x2 && cy >= m.y && cy < y2
        })
        .unwrap_or(0)
}

fn load_monitors(app: &AppHandle) -> Result<(Vec<ShotMonitor>, usize), String> {
    let primary = app.primary_monitor().ok().flatten();
    let primary_pos = primary.as_ref().map(|m| *m.position());
    let mons = app.available_monitors().map_err(|e| e.to_string())?;
    if mons.is_empty() {
        return Err("未发现可用显示器".into());
    }
    let (cx, cy) = native::cursor_pos();
    let mut list = Vec::with_capacity(mons.len());
    for (i, m) in mons.iter().enumerate() {
        let pos = *m.position();
        let size = *m.size();
        list.push(ShotMonitor {
            index: i,
            x: pos.x,
            y: pos.y,
            width: size.width.max(1),
            height: size.height.max(1),
            scale: m.scale_factor(),
            is_primary: primary_pos.map(|p| p.x == pos.x && p.y == pos.y).unwrap_or(i == 0),
            is_cursor: false,
        });
    }
    let cursor_idx = monitor_cursor_index(&list, cx, cy);
    list[cursor_idx].is_cursor = true;
    Ok((list, cursor_idx))
}

// ---------------------------------------------------------------------------
// 窗口创建 / 展示
// ---------------------------------------------------------------------------

fn create_overlay_windows(app: &AppHandle, monitors: &[ShotMonitor]) {
    for m in monitors {
        let label = overlay_label(m.index);
        let scale = m.scale.max(1.0);
        let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
            .title("QuickToolbox · 截屏")
            .inner_size(m.width as f64 / scale, m.height as f64 / scale)
            .decorations(false)
            .transparent(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .shadow(false)
            .visible(false);
        match builder.build() {
            Ok(w) => {
                let _ = w.set_position(PhysicalPosition::new(m.x, m.y));
                let _ = w.set_size(PhysicalSize::new(m.width, m.height));
            }
            Err(e) => eprintln!("[QuickToolbox] 创建截屏覆盖层 {} 失败: {e}", m.index),
        }
    }
}

fn create_countdown_window(app: &AppHandle, seconds: u64, cursor_idx: usize) {
    let label = format!("{COUNTDOWN_PREFIX}{seconds}");
    let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title("QuickToolbox · 截屏倒计时")
        .inner_size(260.0, 86.0)
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .shadow(false)
        .visible(true);
    if let Ok(w) = builder.build() {
        let mon = app
            .available_monitors()
            .ok()
            .and_then(|ms| ms.get(cursor_idx).cloned());
        if let Some(m) = mon {
            let s = m.scale_factor().max(1.0);
            let wpx = 260.0 * s;
            let x = m.position().x + (((m.size().width as f64) - wpx) / 2.0).round() as i32;
            let y = m.position().y + (52.0 * s).round() as i32;
            let _ = w.set_position(PhysicalPosition::new(x, y));
            let _ = w.set_focus();
        }
    }
}

// ---------------------------------------------------------------------------
// 截屏流程
// ---------------------------------------------------------------------------

/// 开始一次截屏（可由全局快捷键 / 托盘 / 前端工作台调用）。
/// 立即返回，实际隐藏在后台线程中完成。
pub fn start_capture(app: AppHandle, mode: &str, delay_ms: u64) {
    if CAPTURING.swap(true, Ordering::SeqCst) {
        // 已有截屏会话进行中：倒计时中再次触发 = 取消倒计时；
        // 覆盖层已显示时再次按截屏热键 = 关闭覆盖层、取消本次截屏。
        COUNTDOWN_CANCEL.store(true, Ordering::SeqCst);
        let has_overlay = app
            .webview_windows()
            .keys()
            .any(|l| l.starts_with(OVERLAY_PREFIX));
        if has_overlay {
            cleanup_session(&app, true);
        }
        return;
    }
    COUNTDOWN_CANCEL.store(false, Ordering::SeqCst);
    let mode = if mode == "full" { "full" } else { "region" }.to_string();
    std::thread::spawn(move || {
        // 0) 清理上一次会话的内存缓存（不能走 cleanup_session：那里会把
        //    CAPTURING 复位成 false，导致本次抓屏刚开始就丢失「正在截屏」标记）
        clear_session_cache();

        // 1) 延时倒计时
        if delay_ms > 0 {
            let secs = (delay_ms + 999) / 1000;
            let cursor_idx = app
                .available_monitors()
                .map(|ms| {
                    let (cx, cy) = native::cursor_pos();
                    let tmp: Vec<ShotMonitor> = ms
                        .iter()
                        .enumerate()
                        .map(|(i, m)| ShotMonitor {
                            index: i,
                            x: m.position().x,
                            y: m.position().y,
                            width: m.size().width,
                            height: m.size().height,
                            scale: m.scale_factor(),
                            is_primary: i == 0,
                            is_cursor: false,
                        })
                        .collect();
                    monitor_cursor_index(&tmp, cx, cy)
                })
                .unwrap_or(0);
            create_countdown_window(&app, secs, cursor_idx);
            let mut waited = 0u64;
            while waited < delay_ms {
                if COUNTDOWN_CANCEL.load(Ordering::SeqCst) {
                    close_countdown_windows(&app);
                    CAPTURING.store(false, Ordering::SeqCst);
                    return;
                }
                std::thread::sleep(Duration::from_millis(40));
                waited += 40;
            }
            close_countdown_windows(&app);
            std::thread::sleep(Duration::from_millis(70));
        }

        // 2) 先隐藏主面板，避免把工具箱自身截进画面
        if let Some(w) = app.get_webview_window(crate::MAIN_LABEL) {
            if w.is_visible().unwrap_or(false) {
                let _ = w.hide();
                crate::schedule_release_main(&app);
                // 隐藏后留一帧多一点给 DWM 完成合成，避免残影进入截图
                std::thread::sleep(Duration::from_millis(90));
            }
        }

        // 3) 采集显示器、抓屏、枚举窗口
        let (mut monitors, cursor_idx) = match load_monitors(&app) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("[QuickToolbox] 截屏失败: {e}");
                CAPTURING.store(false, Ordering::SeqCst);
                return;
            }
        };
        for m in monitors.iter_mut() {
            m.is_cursor = m.index == cursor_idx;
        }
        let images = match native::capture_desktop(&monitors) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("[QuickToolbox] 截屏失败: {e}");
                CAPTURING.store(false, Ordering::SeqCst);
                return;
            }
        };
        let token = next_token();
        // 冻结帧用快速 PNG 编码后驻留内存：比默认 PNG 编码快约 4 倍，体积又比 BMP 小，
        // 会话结束（覆盖层关闭）即随 SESSION 一起释放，不再占用 C 盘 TEMP。
        let mut frames = Vec::with_capacity(images.len());
        for img in images.iter() {
            match encode_fast_png(img) {
                Ok(bytes) => frames.push(bytes),
                Err(e) => {
                    eprintln!("[QuickToolbox] 截屏缓存失败: {e}");
                    CAPTURING.store(false, Ordering::SeqCst);
                    return;
                }
            }
        }
        drop(images);
        let windows = native::enum_windows();

        {
            let mut guard = SESSION.lock().unwrap();
            *guard = Some(ShotSession {
                token,
                frames,
                mode,
                cursor_monitor: cursor_idx,
                monitors: monitors.clone(),
                windows,
            });
        }

        // 4) 创建覆盖层窗口（等前端把截图画好后再显示，避免白闪）
        create_overlay_windows(&app, &monitors);
    });
}

fn close_countdown_windows(app: &AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with(COUNTDOWN_PREFIX) {
            let _ = w.close();
        }
    }
}

fn close_overlay_windows(app: &AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with(OVERLAY_PREFIX) || label.starts_with(COUNTDOWN_PREFIX) {
            let _ = w.close();
        }
    }
}

fn encode_fast_png(img: &image::RgbaImage) -> Result<Vec<u8>, String> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    let (w, h) = img.dimensions();
    let mut out = Vec::with_capacity((w as usize * h as usize) / 3 + 64);
    // 固定 Up 滤波避免逐行自适应筛选的开销；fdeflate 快速压缩兼顾体积与速度
    PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Up)
        .write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn clear_session_cache() {
    let mut guard = SESSION.lock().unwrap();
    guard.take();
}

/// 清理会话：close_windows=true 时同时关闭所有覆盖层 / 倒计时窗口
pub fn cleanup_session(app: &AppHandle, close_windows: bool) {
    if close_windows {
        close_overlay_windows(app);
    }
    clear_session_cache();
    CAPTURING.store(false, Ordering::SeqCst);
}

/// 覆盖层窗口被关闭时调用：若已经没有覆盖层存活则清理会话（避免锁定 CAPTURING）
pub fn on_overlay_destroyed(app: &AppHandle) {
    let any = app
        .webview_windows()
        .keys()
        .any(|l| l.starts_with(OVERLAY_PREFIX));
    if !any {
        let h = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(120));
            let still_any = h
                .webview_windows()
                .keys()
                .any(|l| l.starts_with(OVERLAY_PREFIX));
            if !still_any {
                cleanup_session(&h, false);
            }
        });
    }
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn screenshot_start(app: AppHandle, mode: Option<String>, delay_ms: Option<u64>) -> Result<(), String> {
    start_capture(app, mode.as_deref().unwrap_or("region"), delay_ms.unwrap_or(0));
    Ok(())
}

#[tauri::command]
pub fn screenshot_cancel_countdown() {
    COUNTDOWN_CANCEL.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub fn screenshot_overlay_info(_app: AppHandle, index: usize) -> Result<ShotOverlayInfo, String> {
    let guard = SESSION.lock().unwrap();
    let s = guard.as_ref().ok_or("截屏会话不存在")?;
    let m = s
        .monitors
        .iter()
        .find(|m| m.index == index)
        .ok_or("显示器不存在")?;
    Ok(ShotOverlayInfo {
        index: m.index,
        x: m.x,
        y: m.y,
        width: m.width,
        height: m.height,
        scale: m.scale,
        is_cursor: m.is_cursor,
        image_url: image_url(&s.token, m.index),
        windows: s.windows.clone(),
        mode: s.mode.clone(),
    })
}

#[tauri::command]
pub fn screenshot_overlay_ready(app: AppHandle, index: usize) {
    let label = overlay_label(index);
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.show();
        let is_cursor = SESSION
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.cursor_monitor == index))
            .unwrap_or(false);
        if is_cursor {
            let _ = w.set_focus();
        }
    }
}

#[tauri::command]
pub async fn screenshot_close_all(app: AppHandle) {
    cleanup_session(&app, true);
}

#[tauri::command]
pub fn screenshot_save_dir(app: AppHandle) -> String {
    screen_dir(&app).to_string_lossy().to_string()
}

#[tauri::command]
pub fn screenshot_open_save_dir(app: AppHandle) -> Result<(), String> {
    let dir = screen_dir(&app);
    let _ = std::fs::create_dir_all(&dir);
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
        let _ = dir;
        Err("当前平台暂不支持打开目录".into())
    }
}

fn screen_dir(app: &AppHandle) -> PathBuf {
    // 自定义目录优先：方便把截图保存到指定磁盘（如专门存放截图的数据盘）。
    if let Ok(custom) = std::env::var("QUICKTOOLBOX_SCREENSHOT_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    // 便携目录约定：存在 D:\QuickToolbox 时，截图保存在其 Screenshots 子目录；
    // 其它环境默认回退到系统「图片」目录下的 QuickToolbox/Screenshots。
    #[cfg(windows)]
    {
        let preferred = PathBuf::from("D:\\QuickToolbox");
        if preferred.is_dir() {
            return preferred.join("Screenshots");
        }
    }
    let base = app
        .path()
        .picture_dir()
        .ok()
        .or_else(|| app.path().home_dir().ok())
        .unwrap_or_else(|| std::env::temp_dir());
    base.join("QuickToolbox").join("Screenshots")
}

fn timestamp_name() -> String {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut st) };
        format!(
            "QuickShot_{:04}{:02}{:02}_{:02}{:02}{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        )
    }
    #[cfg(not(windows))]
    {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("QuickShot_{secs}")
    }
}

fn decode_png_bytes(png_base64: &str) -> Result<Vec<u8>, String> {
    let raw = if let Some(pos) = png_base64.find("base64,") {
        &png_base64[pos + 7..]
    } else {
        png_base64
    };
    B64.decode(raw.trim()).map_err(|e| format!("截图数据解码失败：{e}"))
}

/// 从 PNG 头部（IHDR）直接读取宽高，避免为拿尺寸而解码整张 4K 图。
fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

fn decode_png_rgba(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| format!("截图图片解析失败：{e}"))
        .map(|img| img.to_rgba8())
}

#[tauri::command]
pub async fn screenshot_action(
    app: AppHandle,
    state: State<'_, AppState>,
    action: String,
    png_base64: String,
) -> Result<ShotActionResult, String> {
    let bytes = decode_png_bytes(&png_base64)?;
    match action.as_str() {
        "copy" => {
            let rgba = decode_png_rgba(&bytes)?;
            {
                let mut cb = Clipboard::new().map_err(|e| format!("无法访问剪贴板：{e}"))?;
                let (w, h) = rgba.dimensions();
                cb.set_image(ImageData {
                    width: w as usize,
                    height: h as usize,
                    bytes: Cow::Owned(rgba.as_raw().clone()),
                })
                .map_err(|e| format!("写入剪贴板失败：{e}"))?;
            }
            crate::clipboard::insert_image_history(&app, &state, &rgba, &bytes)?;
            Ok(ShotActionResult {
                canceled: false,
                path: String::new(),
            })
        }
        "pin" => {
            // 仅从 PNG 头读宽高：不解码整图、不反复压缩，置顶窗按截屏原显示尺寸 1:1 创建
            let (pw, ph) = match png_dimensions(&bytes) {
                Some(d) => d,
                None => decode_png_rgba(&bytes)?.dimensions(),
            };
            let id = crate::clipboard::insert_png_history(&app, &state, pw, ph, &bytes, None)?;
            let (width, height) = crate::clipboard::fit_image_pin_size(&app, pw, ph);
            let entry = {
                let mut store = state.store.lock().unwrap();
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
            crate::clipboard::create_pin_window(&app, &entry)?;
            Ok(ShotActionResult {
                canceled: false,
                path: String::new(),
            })
        }
        "save" => {
            let dir = screen_dir(&app);
            let _ = std::fs::create_dir_all(&dir);
            let name = format!("{}.png", timestamp_name());
            // 覆盖层是 always-on-top 全屏窗口：把保存对话框挂到当前覆盖层下面当 owned window，
            // 否则普通的系统对话框会被覆盖层挡住（只能看到「处理中…」）。
            let overlay_idx = SESSION
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|s| s.cursor_monitor))
                .unwrap_or(0);
            let parent = app.get_webview_window(&overlay_label(overlay_idx));
            let mut dialog = rfd::FileDialog::new()
                .set_title("保存截屏")
                .set_directory(&dir)
                .set_file_name(&name)
                .add_filter("PNG 图片", &["png"]);
            if let Some(w) = parent.as_ref() {
                dialog = dialog.set_parent(w);
            }
            // 覆盖层铺满整块屏幕且位于 (0,0)，部分 DPI 组合下系统会把对话框摆到左上角；
            // 另起一条轻量线程等对话框可见后把它摆回屏幕中央（不抢焦点、不改尺寸）。
            let (ax, ay, aw, ah) = SESSION
                .lock()
                .ok()
                .and_then(|g| {
                    g.as_ref().and_then(|s| {
                        s.monitors
                            .iter()
                            .find(|m| m.index == s.cursor_monitor)
                            .map(|m| (m.x, m.y, m.width as i32, m.height as i32))
                    })
                })
                .unwrap_or((0, 0, 1920, 1080));
            std::thread::spawn(move || {
                for _ in 0..100 {
                    std::thread::sleep(Duration::from_millis(40));
                    if native::center_dialog("保存截屏", ax, ay, aw, ah) {
                        break;
                    }
                }
            });
            let picked = dialog.save_file();
            let Some(mut path) = picked else {
                return Ok(ShotActionResult {
                    canceled: true,
                    path: String::new(),
                });
            };
            if path.extension().is_none() {
                path.set_extension("png");
            }
            std::fs::write(&path, &bytes).map_err(|e| format!("保存截图失败：{e}"))?;
            Ok(ShotActionResult {
                canceled: false,
                path: path.to_string_lossy().to_string(),
            })
        }
        _ => Err("未知的截屏操作".into()),
    }
}