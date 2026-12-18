//! QuickToolbox 主进程：窗口 / 托盘 / 全局快捷键 / 状态管理 / 命令注册

pub mod clipboard;
pub mod notes;
pub mod store;
pub mod translate;

use store::{trim_clip_items, Settings, Store};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub struct AppState {
    pub store: Mutex<Store>,
    /// 最近一次已处理（或由本应用写入）的剪贴板文本哈希，用于去重
    pub last_text_hash: Mutex<Option<u64>>,
    /// 最近一次已处理（或由本应用写入）的剪贴板图片哈希，用于去重
    pub last_image_hash: Mutex<Option<u64>>,
    /// 当前已注册的全局快捷键
    pub hotkey: Mutex<Option<Shortcut>>,
}

// ---------------------------------------------------------------------------
// 窗口辅助
// ---------------------------------------------------------------------------

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn toggle_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let visible = w.is_visible().unwrap_or(false);
        if visible {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }
}

fn navigate(app: &AppHandle, target: &str) {
    show_main(app);
    let _ = app.emit("navigate", target);
}

/// 注册全局快捷键：新键注册成功后才注销旧键，失败时保持旧键可用
fn register_hotkey(app: &AppHandle, state: &AppState, hotkey: &str) -> Result<(), String> {
    let new_sc: Shortcut = hotkey.parse().map_err(|e| format!("无效的快捷键「{hotkey}」: {e}"))?;
    let mut cur = state.hotkey.lock().unwrap();
    if *cur == Some(new_sc) {
        return Ok(());
    }
    app.global_shortcut()
        .register(new_sc)
        .map_err(|e| format!("注册快捷键失败（可能被其他程序占用）: {e}"))?;
    if let Some(old) = *cur {
        let _ = app.global_shortcut().unregister(old);
    }
    *cur = Some(new_sc);
    Ok(())
}

// ---------------------------------------------------------------------------
// 系统托盘
// ---------------------------------------------------------------------------

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let show_item = MenuItem::with_id(app, "show", "显示 / 隐藏", true, None::<&str>)?;
    let clip_item = MenuItem::with_id(app, "nav-clipboard", "剪贴板", true, None::<&str>)?;
    let notes_item = MenuItem::with_id(app, "nav-notes", "备忘录", true, None::<&str>)?;
    let trans_item = MenuItem::with_id(app, "nav-translator", "翻译", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 QuickToolbox", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &clip_item, &notes_item, &trans_item, &sep, &quit_item])?;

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
            "nav-clipboard" => navigate(app, "clipboard"),
            "nav-notes" => navigate(app, "notes"),
            "nav-translator" => navigate(app, "translator"),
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
        WindowEvent::Focused(false) if label == "main" => {
            // 开发模式（devtools 抢焦点）下不自动隐藏
            #[cfg(not(debug_assertions))]
            {
                if let Some(st) = window.app_handle().try_state::<AppState>() {
                    let hide = st.store.lock().map(|s| s.data.settings.hide_on_blur).unwrap_or(true);
                    if hide {
                        let _ = window.hide();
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

#[tauri::command]
fn update_settings(app: AppHandle, state: State<AppState>, mut settings: Settings) -> Result<Settings, String> {
    settings.hotkey = settings.hotkey.trim().to_string();
    if settings.hotkey.is_empty() {
        settings.hotkey = "Alt+Q".to_string();
    }
    settings.clipboard_max_items = settings.clipboard_max_items.clamp(20, 5000);
    settings.llm_base_url = settings.llm_base_url.trim().to_string();
    settings.llm_model = settings.llm_model.trim().to_string();
    settings.caiyun_token = settings.caiyun_token.trim().to_string();
    settings.baidu_app_id = settings.baidu_app_id.trim().to_string();
    settings.baidu_api_key = settings.baidu_api_key.trim().to_string();
    settings.deepl_api_key = settings.deepl_api_key.trim().to_string();
    settings.llm_api_key = settings.llm_api_key.trim().to_string();

    let old_hotkey = state.store.lock().unwrap().data.settings.hotkey.clone();
    if settings.hotkey != old_hotkey {
        register_hotkey(&app, &state, &settings.hotkey)?;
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
fn get_data_dir(state: State<AppState>) -> String {
    state.store.lock().unwrap().dir.to_string_lossy().to_string()
}

// async：避免窗口操作在主线程同步等待事件循环造成死锁
#[tauri::command]
async fn hide_main(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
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
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let hit = {
                            let state = app.state::<AppState>();
                            let cur = state.hotkey.lock().unwrap();
                            *cur == Some(*shortcut)
                        };
                        if hit {
                            toggle_main(app);
                        }
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            get_settings,
            update_settings,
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
            translate::translate,
            translate::translate_history_list,
            translate::translate_history_clear,
        ])
        .setup(|app| {
            let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            let store = Store::load(dir);
            let hotkey = store.data.settings.hotkey.clone();
            app.manage(AppState {
                store: Mutex::new(store),
                last_text_hash: Mutex::new(None),
                last_image_hash: Mutex::new(None),
                hotkey: Mutex::new(None),
            });

            // 全局快捷键（保存的快捷键不可用时退回 Alt+Space）
            let handle = app.handle();
            let state = app.state::<AppState>();
            if let Err(e) = register_hotkey(handle, &state, &hotkey) {
                eprintln!("[QuickToolbox] 注册快捷键 {hotkey} 失败: {e}，尝试备用快捷键");
                let mut registered = false;
                for alt in ["Alt+Q", "Ctrl+Alt+Space", "Alt+Space", "Ctrl+Shift+Space"] {
                    if alt == hotkey {
                        continue;
                    }
                    if register_hotkey(handle, &state, alt).is_ok() {
                        registered = true;
                        break;
                    }
                }
                if !registered {
                    eprintln!("[QuickToolbox] 所有备用快捷键均被占用，可通过托盘图标左键打开面板");
                }
            }

            // 系统托盘
            build_tray(handle)?;

            // 启动时忽略剪贴板里的旧内容
            clipboard::prime_hashes(handle);

            // 恢复上次未关闭的置顶便签窗（延迟到事件循环启动后，在独立线程里创建，避免阻塞主线程）
            {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    clipboard::restore_pins(&h);
                });
            }

            // 启动剪贴板监听线程
            clipboard::start_monitor(handle.clone());

            Ok(())
        })
        .on_window_event(handle_window_event)
        .run(tauri::generate_context!())
        .expect("error while running QuickToolbox");
}