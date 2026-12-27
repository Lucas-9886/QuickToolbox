//! QuickToolbox 主进程：窗口 / 托盘 / 全局快捷键 / 状态管理 / 命令注册

pub mod clipboard;
pub mod currency;
pub mod notes;
pub mod quickshare;
pub mod screenshot;
pub mod store;
pub mod translate;

use store::{trim_clip_items, Settings, Store};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// 主窗口 label（首次呼出时按需创建，启动时不加载 WebView2）
pub(crate) const MAIN_LABEL: &str = "main";
/// 开机自启参数：通过注册表 Run 项以该参数启动时静默驻留托盘；手动双击启动则直接弹出主窗口
pub(crate) const AUTOSTART_ARG: &str = "--autostart";
/// 低内存模式：主面板隐藏后延迟多久释放界面（毫秒）
const RELEASE_AFTER_HIDE_MS: u64 = 3200;

/// 判断当前进程是否由开机自启拉起（命令行包含 `--autostart`）
fn launched_by_autostart<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().any(|a| a.as_ref() == AUTOSTART_ARG)
}

pub struct AppState {
    pub store: Mutex<Store>,
    /// 最近一次已处理（或由本应用写入）的剪贴板文本哈希，用于去重
    pub last_text_hash: Mutex<Option<u64>>,
    /// 最近一次已处理（或由本应用写入）的剪贴板图片哈希，用于去重
    pub last_image_hash: Mutex<Option<u64>>,
    /// 当前已注册的全局快捷键（双击修饰键模式下为 None）
    pub hotkey: Mutex<Option<Shortcut>>,
    /// 当前实际生效的呼出方式（可能是冲突回退后的快捷键）
    pub active_hotkey: Mutex<String>,
    /// 主窗口是否正在创建中（防止并发重复创建）
    pub main_creating: Mutex<bool>,
    /// 当前已注册的截屏全局快捷键（未启用时为 None）
    pub screenshot_hotkey: Mutex<Option<Shortcut>>,
    /// 当前实际生效的截屏快捷键（空串表示未启用 / 全部被占用）
    pub active_screenshot_hotkey: Mutex<String>,
    /// 局域网快传服务状态（配对码、待确认请求、HTTP 服务句柄）
    pub quickshare: quickshare::Service,
}

// ---------------------------------------------------------------------------
// 双击修饰键触发（轮询 GetAsyncKeyState，不占用系统热键、不安装键盘钩子）
// ---------------------------------------------------------------------------

const DOUBLE_NONE: u8 = 0;
const DOUBLE_CTRL: u8 = 1;
const DOUBLE_ALT: u8 = 2;
const DOUBLE_SHIFT: u8 = 3;

static DOUBLE_MODE: AtomicU8 = AtomicU8::new(DOUBLE_NONE);
static TRIGGER_TX: OnceLock<std::sync::mpsc::SyncSender<()>> = OnceLock::new();
/// 最近一次显示主窗口的时间戳：刚显示后的 600ms 内忽略失焦隐藏，
/// 避免「呼出瞬间前台焦点尚未转移」导致窗口被立刻藏起来
static LAST_SHOW_MS: AtomicU64 = AtomicU64::new(0);

fn double_mode_of(hotkey: &str) -> Option<u8> {
    match hotkey {
        "DoubleCtrl" => Some(DOUBLE_CTRL),
        "DoubleAlt" => Some(DOUBLE_ALT),
        "DoubleShift" => Some(DOUBLE_SHIFT),
        _ => None,
    }
}

#[cfg(windows)]
mod double_tap {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

    const VK_LSHIFT: i32 = 0xA0;
    const VK_RSHIFT: i32 = 0xA1;
    const VK_LCONTROL: i32 = 0xA2;
    const VK_RCONTROL: i32 = 0xA3;
    const VK_LMENU: i32 = 0xA4;
    const VK_RMENU: i32 = 0xA5;

    fn is_down(vk: i32) -> bool {
        unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
    }

    fn is_mod_down(mode: u8) -> bool {
        match mode {
            DOUBLE_CTRL => is_down(VK_LCONTROL) || is_down(VK_RCONTROL),
            DOUBLE_ALT => is_down(VK_LMENU) || is_down(VK_RMENU),
            DOUBLE_SHIFT => is_down(VK_LSHIFT) || is_down(VK_RSHIFT),
            _ => false,
        }
    }

    /// 是否有「除当前修饰键以外」的按键正被按住（例如 Ctrl+C 里的 C）
    fn any_other_key_down() -> bool {
        for vk in 8..=254 {
            // 跳过鼠标按键、Win 键与全部修饰键
            if matches!(
                vk,
                0x01
                    | 0x02
                    | 0x04
                    | 0x05
                    | 0x06
                    | 0x10
                    | 0x11
                    | 0x12
                    | 0x5B
                    | 0x5C
                    | 0x5D
                    | 0xA0
                    | 0xA1
                    | 0xA2
                    | 0xA3
                    | 0xA4
                    | 0xA5
            ) {
                continue;
            }
            if is_down(vk) {
                return true;
            }
        }
        false
    }

    pub fn start(app: AppHandle) {
        // 独立工作线程：收到触发信号后再执行窗口切换
        let (tx, rx) = std::sync::mpsc::sync_channel::<()>(8);
        let _ = TRIGGER_TX.set(tx);
        std::thread::spawn(move || {
            while rx.recv().is_ok() {
                toggle_main(&app);
            }
        });
        // 轮询线程：约 15ms 采样一次修饰键状态（比低级键盘钩子更稳：不会被系统静默卸载）
        std::thread::spawn(move || {
            let mut mod_down = false;
            let mut last_press_ms: u64 = 0;
            loop {
                std::thread::sleep(Duration::from_millis(15));
                let mode = DOUBLE_MODE.load(Ordering::Relaxed);
                if mode == DOUBLE_NONE {
                    mod_down = false;
                    last_press_ms = 0;
                    continue;
                }
                let mod_now = is_mod_down(mode);
                let now = store::now_ms().max(0) as u64;
                // 空闲时不扫描整张键盘表，只在「刚按过一次修饰键」的 460ms 窗口内检查
                if last_press_ms != 0 && !mod_down && now.saturating_sub(last_press_ms) > 460 {
                    last_press_ms = 0;
                }
                // 只要期间按过其它键（或正按着其它键），就取消双击计数
                if (last_press_ms != 0 || mod_now) && any_other_key_down() {
                    last_press_ms = 0;
                }
                if mod_now && !mod_down {
                    if last_press_ms != 0 && now.saturating_sub(last_press_ms) <= 460 {
                        last_press_ms = 0;
                        if let Some(tx) = TRIGGER_TX.get() {
                            let _ = tx.try_send(());
                        }
                    } else {
                        last_press_ms = now;
                    }
                }
                mod_down = mod_now;
            }
        });
    }
}

#[cfg(not(windows))]
mod double_tap {
    pub fn start(_app: tauri::AppHandle) {}
}

// ---------------------------------------------------------------------------
// 窗口辅助（主窗口按需创建 + 低内存模式释放）
// ---------------------------------------------------------------------------

/// 创建主窗口（隐藏状态）。调用方必须位于非主线程，避免 build() 等待事件循环造成死锁。
fn create_main_window(app: &AppHandle) -> Option<WebviewWindow> {
    let res = WebviewWindowBuilder::new(app, MAIN_LABEL, WebviewUrl::App("index.html".into()))
        .title("QuickToolbox")
        .inner_size(920.0, 620.0)
        .min_inner_size(760.0, 520.0)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .center()
        .build();
    match res {
        Ok(w) => Some(w),
        Err(e) => {
            eprintln!("[QuickToolbox] 创建主窗口失败: {e}");
            None
        }
    }
}

fn mark_shown() {
    LAST_SHOW_MS.store(store::now_ms().max(0) as u64, Ordering::Relaxed);
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN_LABEL) {
        mark_shown();
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    // 首次呼出：在后台线程创建窗口（启动时不创建 WebView，几乎不占内存）
    let Some(st) = app.try_state::<AppState>() else { return };
    {
        let mut creating = st.main_creating.lock().unwrap();
        if *creating {
            return;
        }
        *creating = true;
    }
    let h = app.clone();
    std::thread::spawn(move || {
        let _ = create_main_window(&h);
        if let Some(w) = h.get_webview_window(MAIN_LABEL) {
            mark_shown();
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
        if let Some(st) = h.try_state::<AppState>() {
            *st.main_creating.lock().unwrap() = false;
        }
    });
}

/// 低内存模式：主面板隐藏约 3 秒后销毁窗口（释放 WebView2 进程内存），下次呼出重新创建
pub(crate) fn schedule_release_main(app: &AppHandle) {
    let should = app
        .try_state::<AppState>()
        .map(|st| {
            st.store
                .lock()
                .map(|s| s.data.settings.release_on_hide)
                .unwrap_or(false)
        })
        .unwrap_or(false);
    if !should {
        return;
    }
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(RELEASE_AFTER_HIDE_MS));
        if let Some(st) = h.try_state::<AppState>() {
            let still_on = st
                .store
                .lock()
                .map(|s| s.data.settings.release_on_hide)
                .unwrap_or(false);
            if !still_on {
                return;
            }
        }
        if let Some(w) = h.get_webview_window(MAIN_LABEL) {
            if !w.is_visible().unwrap_or(true) {
                let _ = w.close();
            }
        }
    });
}

fn toggle_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN_LABEL) {
        let visible = w.is_visible().unwrap_or(false);
        if visible {
            let _ = w.hide();
            schedule_release_main(app);
        } else {
            mark_shown();
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    } else {
        show_main(app);
    }
}

pub(crate) fn navigate(app: &AppHandle, target: &str) {
    if let Some(w) = app.get_webview_window(MAIN_LABEL) {
        mark_shown();
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = app.emit("navigate", target);
        return;
    }
    // 主窗口尚未创建（低内存模式释放后或首次启动）：创建后再派发跳转事件
    show_main(app);
    let h = app.clone();
    let t = target.to_string();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(900));
        let _ = h.emit("navigate", t);
    });
}

/// 注册呼出方式：普通组合键（系统全局热键）或双击修饰键（键盘钩子，无注册冲突）。
/// 新快捷键注册成功后才注销旧键；失败时保持旧方式继续可用。
fn register_hotkey(app: &AppHandle, state: &AppState, hotkey: &str) -> Result<(), String> {
    if let Some(mode) = double_mode_of(hotkey) {
        let mut cur = state.hotkey.lock().unwrap();
        if let Some(old) = cur.take() {
            let _ = app.global_shortcut().unregister(old);
        }
        DOUBLE_MODE.store(mode, Ordering::SeqCst);
        *state.active_hotkey.lock().unwrap() = hotkey.to_string();
        return Ok(());
    }

    let new_sc: Shortcut = hotkey
        .parse()
        .map_err(|e| format!("无效的快捷键「{hotkey}」：{e}"))?;
    let mut cur = state.hotkey.lock().unwrap();
    if *cur == Some(new_sc) && DOUBLE_MODE.load(Ordering::SeqCst) == DOUBLE_NONE {
        *state.active_hotkey.lock().unwrap() = hotkey.to_string();
        return Ok(());
    }
    app.global_shortcut()
        .register(new_sc)
        .map_err(|e| format!("快捷键「{hotkey}」被其它程序占用或系统保留，未生效（{e}）"))?;
    if let Some(old) = *cur {
        if old != new_sc {
            let _ = app.global_shortcut().unregister(old);
        }
    }
    *cur = Some(new_sc);
    DOUBLE_MODE.store(DOUBLE_NONE, Ordering::SeqCst);
    *state.active_hotkey.lock().unwrap() = hotkey.to_string();
    Ok(())
}

/// 注册 / 切换截屏全局快捷键（空串表示关闭截屏热键，仅保留面板与托盘入口）
fn register_screenshot_hotkey(app: &AppHandle, state: &AppState, hotkey: &str) -> Result<(), String> {
    let hotkey = hotkey.trim();
    let mut cur = state.screenshot_hotkey.lock().unwrap();
    if hotkey.is_empty() {
        if let Some(old) = cur.take() {
            let _ = app.global_shortcut().unregister(old);
        }
        *state.active_screenshot_hotkey.lock().unwrap() = String::new();
        return Ok(());
    }
    let new_sc: Shortcut = hotkey
        .parse()
        .map_err(|e| format!("无效的截屏快捷键「{hotkey}」：{e}"))?;
    if *cur == Some(new_sc) {
        *state.active_screenshot_hotkey.lock().unwrap() = hotkey.to_string();
        return Ok(());
    }
    app.global_shortcut()
        .register(new_sc)
        .map_err(|e| format!("截屏快捷键「{hotkey}」被其它程序占用或系统保留，未生效（{e}）"))?;
    if let Some(old) = *cur {
        if old != new_sc {
            let _ = app.global_shortcut().unregister(old);
        }
    }
    *cur = Some(new_sc);
    *state.active_screenshot_hotkey.lock().unwrap() = hotkey.to_string();
    Ok(())
}

// ---------------------------------------------------------------------------
// 系统托盘
// ---------------------------------------------------------------------------

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let show_item = MenuItem::with_id(app, "show", "显示 / 隐藏", true, None::<&str>)?;
    let shot_item = MenuItem::with_id(app, "shot", "截屏", true, None::<&str>)?;
    let clip_item = MenuItem::with_id(app, "nav-clipboard", "剪贴板", true, None::<&str>)?;
    let notes_item = MenuItem::with_id(app, "nav-notes", "备忘录", true, None::<&str>)?;
    let trans_item = MenuItem::with_id(app, "nav-translator", "翻译", true, None::<&str>)?;
    let market_item = MenuItem::with_id(app, "nav-market", "插件市场", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 QuickToolbox", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&show_item, &shot_item, &clip_item, &notes_item, &trans_item, &market_item, &sep, &quit_item],
    )?;

    let mut builder = TrayIconBuilder::with_id("qt-tray")
        .menu(&menu)
        .tooltip("QuickToolbox · 本地效率工具箱")
        .show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => toggle_main(app),
            "shot" => screenshot::start_capture(app.clone(), "region", 0),
            "nav-clipboard" => navigate(app, "clipboard"),
            "nav-notes" => navigate(app, "notes"),
            "nav-translator" => navigate(app, "translator"),
            "nav-market" => navigate(app, "market"),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 窗口事件（失焦隐藏 / 置顶窗位置尺寸持久化）
// ---------------------------------------------------------------------------

fn handle_window_event(window: &tauri::Window, event: &WindowEvent) {
    let label = window.label();
    match event {
        WindowEvent::Focused(false) if label == MAIN_LABEL => {
            // 开发模式（devtools 抢焦点）下不自动隐藏
            #[cfg(not(debug_assertions))]
            {
                if let Some(st) = window.app_handle().try_state::<AppState>() {
                    let hide = st.store.lock().map(|s| s.data.settings.hide_on_blur).unwrap_or(true);
                    let shown_at = LAST_SHOW_MS.load(Ordering::Relaxed);
                    let now = store::now_ms().max(0) as u64;
                    let just_shown = shown_at != 0 && now.saturating_sub(shown_at) < 600;
                    if hide && !just_shown {
                        let _ = window.hide();
                        schedule_release_main(window.app_handle());
                    }
                }
            }
        }
        WindowEvent::Moved(pos) if label.starts_with("pin-") => {
            let pin_id = label.trim_start_matches("pin-");
            if let Some(st) = window.app_handle().try_state::<AppState>() {
                if let Ok(mut store) = st.store.lock() {
                    if let Some(p) = store.data.pins.iter_mut().find(|p| p.id == pin_id) {
                        p.x = Some(pos.x);
                        p.y = Some(pos.y);
                        let _ = store.save();
                    }
                }
            }
        }
        WindowEvent::Resized(size) if label.starts_with("pin-") => {
            let pin_id = label.trim_start_matches("pin-");
            if let Some(st) = window.app_handle().try_state::<AppState>() {
                // 事件给出的是物理像素，按当前缩放比换算成逻辑像素后持久化（跨 DPI 一致）
                let scale = window.scale_factor().unwrap_or(1.0).max(1.0);
                let logical = size.to_logical::<f64>(scale);
                if let Ok(mut store) = st.store.lock() {
                    if let Some(p) = store.data.pins.iter_mut().find(|p| p.id == pin_id) {
                        p.width = (logical.width.round() as u32).max(220);
                        p.height = (logical.height.round() as u32).max(140);
                        let _ = store.save();
                    }
                }
            }
        }
        WindowEvent::Destroyed if label.starts_with("pin-") => {
            let pin_id = label.trim_start_matches("pin-");
            if let Some(st) = window.app_handle().try_state::<AppState>() {
                if let Ok(mut store) = st.store.lock() {
                    let before = store.data.pins.len();
                    store.data.pins.retain(|p| p.id != pin_id);
                    if store.data.pins.len() != before {
                        let _ = store.save();
                    }
                }
            }
        }
        WindowEvent::Destroyed if label.starts_with("shot-overlay-") => {
            screenshot::on_overlay_destroyed(window.app_handle());
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// 通用命令
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.store.lock().unwrap().data.settings.clone()
}

/// 保存设置：联动开机自启（系统注册表）与快捷键热切换；任一步失败都会保持旧状态并回报错误
#[tauri::command]
fn update_settings(app: AppHandle, state: State<AppState>, mut settings: Settings) -> Result<Settings, String> {
    settings.hotkey = settings.hotkey.trim().to_string();
    if settings.hotkey.is_empty() {
        settings.hotkey = "DoubleCtrl".to_string();
    }
    settings.clipboard_max_items = settings.clipboard_max_items.clamp(20, 5000);
    settings.llm_base_url = settings.llm_base_url.trim().to_string();
    settings.llm_model = settings.llm_model.trim().to_string();
    settings.caiyun_token = settings.caiyun_token.trim().to_string();
    settings.baidu_app_id = settings.baidu_app_id.trim().to_string();
    settings.baidu_api_key = settings.baidu_api_key.trim().to_string();
    settings.deepl_api_key = settings.deepl_api_key.trim().to_string();
    settings.llm_api_key = settings.llm_api_key.trim().to_string();
    settings.screenshot_hotkey = settings.screenshot_hotkey.trim().to_string();
    if !settings.screenshot_hotkey.is_empty() && settings.screenshot_hotkey == settings.hotkey {
        return Err("截屏快捷键不能与主面板呼出快捷键相同".into());
    }

    // 主菜单收藏：只做去空白 / 去空 / 去重；插件 id 的合法性与展示由前端 PLUGINS 注册表统一决定
    settings.favorite_plugins = store::sanitize_favorite_plugins(&settings.favorite_plugins);

    let old = state.store.lock().unwrap().data.settings.clone();

    // 1) 开机自启：与操作系统真实状态同步
    if settings.auto_start != old.auto_start {
        let r = if settings.auto_start {
            app.autolaunch().enable()
        } else {
            app.autolaunch().disable()
        };
        if let Err(e) = r {
            return Err(format!("设置开机自启失败：{e}"));
        }
    }

    // 2) 切换呼出方式（失败则回滚开机自启状态，保持前后一致）
    if settings.hotkey != old.hotkey {
        if let Err(e) = register_hotkey(&app, &state, &settings.hotkey) {
            if settings.auto_start != old.auto_start {
                let _ = if old.auto_start {
                    app.autolaunch().enable()
                } else {
                    app.autolaunch().disable()
                };
            }
            return Err(e);
        }
    }

    // 3) 切换截屏快捷键（失败则回滚前面的呼出方式与开机自启，保持前后一致）
    if settings.screenshot_hotkey != old.screenshot_hotkey {
        if let Err(e) = register_screenshot_hotkey(&app, &state, &settings.screenshot_hotkey) {
            if settings.hotkey != old.hotkey {
                let _ = register_hotkey(&app, &state, &old.hotkey);
            }
            if settings.auto_start != old.auto_start {
                let _ = if old.auto_start {
                    app.autolaunch().enable()
                } else {
                    app.autolaunch().disable()
                };
            }
            return Err(e);
        }
    }

    let mut store = state.store.lock().unwrap();
    let max = settings.clipboard_max_items;
    let orphans = trim_clip_items(&mut store.data.clipboard, max);
    let dir = store.images_dir();
    for p in &orphans {
        let _ = std::fs::remove_file(dir.join(p));
    }
    store.data.settings = settings.clone();
    store.save()?;
    Ok(settings)
}

#[tauri::command]
fn get_active_hotkey(state: State<AppState>) -> String {
    state.active_hotkey.lock().unwrap().clone()
}

#[tauri::command]
fn get_active_screenshot_hotkey(state: State<AppState>) -> String {
    state.active_screenshot_hotkey.lock().unwrap().clone()
}

#[tauri::command]
fn get_autostart_status(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_data_dir(state: State<AppState>) -> String {
    state.store.lock().unwrap().dir.to_string_lossy().to_string()
}

// async：避免窗口操作在主线程同步等待事件循环造成死锁
#[tauri::command]
async fn hide_main(app: AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN_LABEL) {
        let _ = w.hide();
        schedule_release_main(&app);
    }
}

#[tauri::command]
async fn show_main_cmd(app: AppHandle) {
    show_main(&app);
}

// ---------------------------------------------------------------------------
// 入口
// ---------------------------------------------------------------------------

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let (main_hit, shot_hit) = {
                            let state = app.state::<AppState>();
                            let cur = state.hotkey.lock().unwrap();
                            let shot = state.screenshot_hotkey.lock().unwrap();
                            (*cur == Some(*shortcut), *shot == Some(*shortcut))
                        };
                        if main_hit {
                            toggle_main(app);
                        } else if shot_hit {
                            screenshot::start_capture(app.clone(), "region", 0);
                        }
                    }
                })
                .build(),
        )
        .register_uri_scheme_protocol("qtshot", |_ctx, request| {
            screenshot::protocol_response(&request)
        })
        .register_uri_scheme_protocol("qtfile", |_ctx, request| {
            quickshare::protocol_response(&request)
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            update_settings,
            get_active_hotkey,
            get_active_screenshot_hotkey,
            get_autostart_status,
            get_data_dir,
            hide_main,
            show_main_cmd,
            clipboard::clipboard_list,
            clipboard::clipboard_copy,
            clipboard::copy_text,
            clipboard::clipboard_delete,
            clipboard::clipboard_clear,
            clipboard::clipboard_set_pinned,
            clipboard::get_image_data_url,
            clipboard::clipboard_pin_to_desktop,
            clipboard::pin_get,
            clipboard::pin_close,
            clipboard::pin_set_always_on_top,
            notes::notes_list,
            notes::note_create,
            notes::note_update,
            notes::note_delete,
            notes::note_set_pinned,
            currency::currency_rates,
            translate::translate,
            translate::translate_history_list,
            translate::translate_history_clear,
            screenshot::screenshot_start,
            screenshot::screenshot_cancel_countdown,
            screenshot::screenshot_overlay_info,
            screenshot::screenshot_overlay_ready,
            screenshot::screenshot_close_all,
            screenshot::screenshot_save_dir,
            screenshot::screenshot_open_save_dir,
            screenshot::screenshot_action,
            quickshare::quickshare_status,
            quickshare::quickshare_set_enabled,
            quickshare::quickshare_set_relay,
            quickshare::quickshare_create_relay_room,
            quickshare::quickshare_drop_relay_room,
            quickshare::quickshare_reset_pair,
            quickshare::quickshare_pair_decision,
            quickshare::quickshare_inbox,
            quickshare::quickshare_outbox,
            quickshare::quickshare_devices,
            quickshare::quickshare_mark_read,
            quickshare::quickshare_toggle_pin,
            quickshare::quickshare_delete_item,
            quickshare::quickshare_clear_inbox,
            quickshare::quickshare_clear_outbox,
            quickshare::quickshare_remove_device,
            quickshare::quickshare_copy_item,
            quickshare::quickshare_open_item,
            quickshare::quickshare_save_to_note,
            quickshare::quickshare_save_as,
            quickshare::quickshare_send_text,
            quickshare::quickshare_send_files_dialog,
            quickshare::quickshare_open_dir,
        ])
        .setup(|app| {
            let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            let store = Store::load(dir);
            let hotkey = store.data.settings.hotkey.clone();
            let shot_hotkey = store.data.settings.screenshot_hotkey.clone();
            let auto_start = store.data.settings.auto_start;
            app.manage(AppState {
                store: Mutex::new(store),
                last_text_hash: Mutex::new(None),
                last_image_hash: Mutex::new(None),
                hotkey: Mutex::new(None),
                active_hotkey: Mutex::new(String::new()),
                main_creating: Mutex::new(false),
                screenshot_hotkey: Mutex::new(None),
                active_screenshot_hotkey: Mutex::new(String::new()),
                quickshare: quickshare::Service::new(),
            });

            // 呼出方式：先按用户设置注册；被占用时按顺序回退（最后兜底为「双击 Ctrl」，不会失败）
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            if let Err(e) = register_hotkey(&handle, &state, &hotkey) {
                eprintln!("[QuickToolbox] 注册呼出方式 {hotkey} 失败: {e}，尝试备用方式");
                let mut registered = false;
                for alt in ["Ctrl+Alt+Q", "Alt+Q", "Ctrl+Alt+Space", "Ctrl+Shift+Space", "DoubleCtrl"] {
                    if alt == hotkey {
                        continue;
                    }
                    if register_hotkey(&handle, &state, alt).is_ok() {
                        registered = true;
                        break;
                    }
                }
                if !registered {
                    eprintln!("[QuickToolbox] 所有备用方式均失败，可通过托盘图标左键打开面板");
                }
            }

            // 截屏快捷键：被占用时依次回退（空串表示用户主动关闭截屏热键）
            if !shot_hotkey.is_empty() {
                if let Err(e) = register_screenshot_hotkey(&handle, &state, &shot_hotkey) {
                    eprintln!("[QuickToolbox] 注册截屏快捷键 {shot_hotkey} 失败: {e}，尝试备用方式");
                    for alt in ["Ctrl+Alt+A", "Alt+A", "Ctrl+Shift+A", "F1"] {
                        if alt == shot_hotkey {
                            continue;
                        }
                        if register_screenshot_hotkey(&handle, &state, alt).is_ok() {
                            break;
                        }
                    }
                }
            }

            // 系统托盘
            build_tray(&handle)?;

            // 兼容旧版注册表：已开启开机自启时重写 Run 项，确保带 `--autostart` 参数
            if auto_start {
                if let Err(e) = app.autolaunch().enable() {
                    eprintln!("[QuickToolbox] 更新开机自启注册项失败: {e}");
                }
            }

            // 启动时忽略剪贴板里的旧内容
            clipboard::prime_hashes(&handle);

            // 恢复上次未关闭的置顶便签窗
            {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(500));
                    clipboard::restore_pins(&h);
                });
            }

            // 启动剪贴板监听线程
            clipboard::start_monitor(handle.clone());

            // 启动双击修饰键检测线程（轮询 GetAsyncKeyState）
            double_tap::start(handle.clone());

            // 局域网快传：刷新自定义协议图片表；若上次已开启则自动恢复服务
            quickshare::refresh_protocol_files(&handle);
            quickshare::autostart_if_enabled(handle.clone());

            // 手动双击启动（非开机自启）时直接弹出主窗口；开机自启仍静默驻留托盘
            if !launched_by_autostart(std::env::args()) {
                show_main(&handle);
            }

            Ok(())
        })
        .on_window_event(handle_window_event)
        .build(tauri::generate_context!())
        .expect("error while building QuickToolbox");

    app.run(|_app_handle, event| {
        // 低内存模式会销毁主窗口：主窗口关闭不应结束进程，只有托盘「退出」(code = Some) 才放行
        if let RunEvent::ExitRequested { api, code, .. } = event {
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}

#[cfg(test)]
mod launch_tests {
    use super::{launched_by_autostart, AUTOSTART_ARG};

    #[test]
    fn detects_autostart_argument() {
        assert!(launched_by_autostart([
            "quick-toolbox.exe".to_string(),
            AUTOSTART_ARG.to_string(),
        ]));
        assert!(launched_by_autostart(["quick-toolbox.exe", "--autostart"]));
    }

    #[test]
    fn manual_launch_has_no_autostart_argument() {
        assert!(!launched_by_autostart(["quick-toolbox.exe"]));
        assert!(!launched_by_autostart([
            "quick-toolbox.exe",
            "--not-autostart",
            "autostart",
        ]));
    }
}