//! 本地数据存储层
//!
//! - 所有结构化数据保存在 `data.json`（单文件，写入采用「临时文件 + 原子重命名」）
//! - 剪贴板图片保存在 `images/<id>.png`
//! - 数据目录由 Tauri 的 `app_data_dir()` 提供（Windows: %APPDATA%\<identifier>\）

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 生成 12 位短 ID（十六进制）
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_string()
}

/// 默认展示在主菜单的插件（核心四件套）；其余插件可在「插件市场」点亮爱心后加入
pub fn default_favorite_plugins() -> Vec<String> {
    vec![
        "clipboard".to_string(),
        "notes".to_string(),
        "translator".to_string(),
        "screenshot".to_string(),
    ]
}

/// 规范化主菜单收藏：去首尾空白、丢弃空 id、去重并保持顺序。
/// 插件清单由前端注册表（`src/plugins/registry.ts`）单一维护，后端不硬编码插件 id，
/// 这样新增插件时无需改动 Rust 端即可加入主菜单。
pub fn sanitize_favorite_plugins(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for id in raw {
        let id = id.trim();
        if !id.is_empty() && !out.iter().any(|x| x == id) {
            out.push(id.to_string());
        }
    }
    out
}

/// 用户设置
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// 全局呼出快捷键：组合键（如 "Ctrl+Alt+Q"）或双击修饰键（"DoubleCtrl" / "DoubleAlt" / "DoubleShift"）
    pub hotkey: String,
    /// 剪贴板历史最多保留的未收藏条数
    pub clipboard_max_items: usize,
    /// 翻译引擎: auto | caiyun | google | mymemory | baidu | deepl | llm
    pub translate_provider: String,
    /// 彩云小译 Token（留空则使用官方免 Key 体验 Token）
    pub caiyun_token: String,
    /// 百度翻译开放平台 AppID / 密钥（有免费额度）
    pub baidu_app_id: String,
    pub baidu_api_key: String,
    pub deepl_api_key: String,
    pub deepl_free: bool,
    pub llm_base_url: String,
    pub llm_api_key: String,
    pub llm_model: String,
    /// 主面板失焦时自动隐藏
    pub hide_on_blur: bool,
    /// 登录系统后自动启动（隐藏到托盘）
    pub auto_start: bool,
    /// 低内存模式：主面板隐藏约 3 秒后释放界面（销毁 WebView，下次呼出重新加载）
    pub release_on_hide: bool,
    /// 主菜单（左侧栏 + 首页卡片）显示的插件 id 列表
    pub favorite_plugins: Vec<String>,
    /// 截屏全局快捷键（如 "Ctrl+Alt+A"；留空表示仅通过面板 / 托盘触发）
    pub screenshot_hotkey: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: "DoubleCtrl".to_string(),
            clipboard_max_items: 500,
            translate_provider: "auto".to_string(),
            caiyun_token: String::new(),
            baidu_app_id: String::new(),
            baidu_api_key: String::new(),
            deepl_api_key: String::new(),
            deepl_free: true,
            llm_base_url: "https://api.openai.com/v1".to_string(),
            llm_api_key: String::new(),
            llm_model: "gpt-4o-mini".to_string(),
            hide_on_blur: true,
            auto_start: false,
            release_on_hide: true,
            favorite_plugins: default_favorite_plugins(),
            screenshot_hotkey: "Ctrl+Alt+A".to_string(),
        }
    }
}

/// 一条剪贴板历史
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClipItem {
    pub id: String,
    /// "text" | "image"
    pub kind: String,
    /// 文本内容（图片条目为空串）
    pub text: String,
    /// 图片文件名（位于 images/ 下），文本条目为 None
    pub image_path: Option<String>,
    /// 列表展示用的摘要
    pub preview: String,
    pub created_at: i64,
    /// 收藏（收藏条目不会被自动清理）
    pub pinned: bool,
    /// 文本字符数
    pub chars: usize,
}

/// 一篇备忘录
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub title: String,
    pub content: String,
    pub pinned: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 桌面置顶便签窗（由剪贴板条目钉出）
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PinEntry {
    pub id: String,
    pub item_id: String,
    /// 窗口位置（物理像素）
    pub x: Option<i32>,
    pub y: Option<i32>,
    /// 窗口尺寸（逻辑像素，跨 DPI 缩放一致）
    pub width: u32,
    pub height: u32,
    pub always_on_top: bool,
}

/// 一条翻译历史
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranslateHistoryItem {
    pub id: String,
    pub source: String,
    pub result: String,
    pub from_lang: String,
    pub to_lang: String,
    pub provider: String,
    pub created_at: i64,
}

/// 已配对的手机设备（局域网快传）
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ShareDevice {
    pub id: String,
    pub name: String,
    /// "ios" | "android" | "web"
    pub platform: String,
    /// 设备令牌的 SHA-256（不保存明文）
    pub token_hash: String,
    pub paired_at: i64,
    pub last_seen_at: i64,
}

/// 一条快传记录（手机 → 电脑收件箱，或电脑 → 手机发件箱）
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ShareItem {
    pub id: String,
    /// "in" | "out"
    pub direction: String,
    /// "link" | "text" | "image" | "file"
    pub kind: String,
    pub title: String,
    pub text: String,
    pub url: String,
    pub file_name: String,
    /// 文件绝对路径（仅本机使用，不通过 HTTP 接口暴露给手机）
    pub file_path: Option<String>,
    pub mime: String,
    pub size: u64,
    pub source_device_id: String,
    pub source_name: String,
    pub created_at: i64,
    pub read: bool,
    pub pinned: bool,
}

/// 局域网快传持久化配置与数据
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct QuickshareData {
    /// 用户是否启用（下次启动时自动恢复服务）
    pub enabled: bool,
    pub port: u16,
    pub devices: Vec<ShareDevice>,
    pub inbox: Vec<ShareItem>,
    pub outbox: Vec<ShareItem>,
    /// 远程中转站地址（如 Cloudflare Worker 地址；为空表示未配置）
    pub relay_url: String,
    /// 远程中转站访问密钥（仅电脑端保存与发送，不返回给前端）
    pub relay_key: String,
    /// 固定配对密钥（用于生成长期有效的配对链接 / 二维码；为空时首次使用自动生成）
    pub pair_secret: String,
    /// 固定 6 位配对码（新设备输入后仍需电脑端确认；为空时首次使用自动生成）
    pub pair_code: String,
}

impl Default for QuickshareData {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 17890,
            devices: Vec::new(),
            inbox: Vec::new(),
            outbox: Vec::new(),
            relay_url: String::new(),
            relay_key: String::new(),
            pair_secret: String::new(),
            pair_code: String::new(),
        }
    }
}

/// data.json 的完整结构（所有字段带默认值，向后兼容）
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct DataFile {
    pub settings: Settings,
    pub clipboard: Vec<ClipItem>,
    pub notes: Vec<Note>,
    pub pins: Vec<PinEntry>,
    pub translate_history: Vec<TranslateHistoryItem>,
    pub quickshare: QuickshareData,
}

impl Default for DataFile {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            clipboard: Vec::new(),
            notes: Vec::new(),
            pins: Vec::new(),
            translate_history: Vec::new(),
            quickshare: QuickshareData::default(),
        }
    }
}

pub struct Store {
    pub dir: PathBuf,
    pub data: DataFile,
}

impl Store {
    /// 从目录加载数据；文件不存在或损坏时回退为空数据
    pub fn load(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        let _ = fs::create_dir_all(dir.join("images"));
        let file = dir.join("data.json");
        let data = fs::read_to_string(&file)
            .ok()
            .and_then(|s| serde_json::from_str::<DataFile>(&s).ok())
            .unwrap_or_default();
        Self { dir, data }
    }

    pub fn images_dir(&self) -> PathBuf {
        self.dir.join("images")
    }

    /// 原子写入 data.json
    pub fn save(&self) -> Result<(), String> {
        let file = self.dir.join("data.json");
        let tmp = self.dir.join("data.json.tmp");
        let json = serde_json::to_string_pretty(&self.data).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &file).map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// 把文本压缩成单行摘要：合并空白、截断到 max_chars 个字符
pub fn trim_text_preview(text: &str, max_chars: usize) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let total = normalized.chars().count();
    let mut out: String = normalized.chars().take(max_chars).collect();
    if total > max_chars {
        out.push('…');
    }
    out
}

/// 按上限裁剪未收藏条目，返回被淘汰条目的图片文件名（需要调用方删除磁盘文件）
pub fn trim_clip_items(items: &mut Vec<ClipItem>, max_items: usize) -> Vec<String> {
    let mut orphans = Vec::new();
    let mut non_pinned = 0usize;
    let mut keep = Vec::with_capacity(items.len());
    for it in items.drain(..) {
        if it.pinned {
            keep.push(it);
        } else if non_pinned < max_items {
            non_pinned += 1;
            keep.push(it);
        } else if let Some(p) = it.image_path {
            orphans.push(p);
        }
    }
    *items = keep;
    orphans
}

/// 插入一条剪贴板记录：
/// - 文本条目若已存在相同文本，则复用旧条目并提升到最前（更新 created_at）
/// - 否则插入头部，并按 max_items 裁剪
/// 返回被淘汰条目的图片文件名
pub fn insert_clip_item(items: &mut Vec<ClipItem>, item: ClipItem, max_items: usize) -> Vec<String> {
    if item.kind == "text" {
        if let Some(pos) = items.iter().position(|it| it.kind == "text" && it.text == item.text) {
            let mut existing = items.remove(pos);
            existing.created_at = item.created_at;
            items.insert(0, existing);
            return Vec::new();
        }
    }
    items.insert(0, item);
    trim_clip_items(items, max_items)
}

/// 写入一条翻译历史：相同内容去重后置顶，最多保留 max_items 条
pub fn push_translate_history(
    history: &mut Vec<TranslateHistoryItem>,
    item: TranslateHistoryItem,
    max_items: usize,
) {
    if let Some(pos) = history
        .iter()
        .position(|h| h.source == item.source && h.to_lang == item.to_lang && h.result == item.result)
    {
        history.remove(pos);
    }
    history.insert(0, item);
    history.truncate(max_items);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_item(id: &str, text: &str, ts: i64, pinned: bool) -> ClipItem {
        ClipItem {
            id: id.to_string(),
            kind: "text".to_string(),
            text: text.to_string(),
            image_path: None,
            preview: trim_text_preview(text, 160),
            created_at: ts,
            pinned,
            chars: text.chars().count(),
        }
    }

    fn image_item(id: &str, file: &str, ts: i64) -> ClipItem {
        ClipItem {
            id: id.to_string(),
            kind: "image".to_string(),
            text: String::new(),
            image_path: Some(file.to_string()),
            preview: "图片 10×10".to_string(),
            created_at: ts,
            pinned: false,
            chars: 0,
        }
    }

    #[test]
    fn preview_collapses_whitespace_and_truncates() {
        let s = "hello   world\n\nfoo\u{3000}bar";
        assert_eq!(trim_text_preview(s, 100), "hello world foo bar");
        let long = "a".repeat(200);
        let p = trim_text_preview(&long, 160);
        assert_eq!(p.chars().count(), 161);
        assert!(p.ends_with('…'));
    }

    #[test]
    fn insert_dedupes_text_and_moves_to_front() {
        let mut items = vec![text_item("a", "one", 1, false), text_item("b", "two", 2, false)];
        let orphans = insert_clip_item(&mut items, text_item("c", "one", 3, false), 10);
        assert!(orphans.is_empty());
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].text, "one");
        assert_eq!(items[0].created_at, 3);
        // 复用原条目 ID
        assert_eq!(items[0].id, "a");
    }

    #[test]
    fn trim_keeps_pinned_and_reports_image_orphans() {
        let mut items = vec![
            image_item("i1", "i1.png", 5),
            text_item("t1", "pinned old", 4, true),
            image_item("i2", "i2.png", 3),
            text_item("t2", "oldest", 2, false),
        ];
        let orphans = insert_clip_item(&mut items, text_item("t3", "newest", 6, false), 2);
        assert_eq!(orphans, vec!["i2.png".to_string()]);
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["t3", "i1", "t1"]);
    }

    #[test]
    fn translate_history_dedupes_and_truncates() {
        let mut h = Vec::new();
        let mk = |id: &str, src: &str| TranslateHistoryItem {
            id: id.to_string(),
            source: src.to_string(),
            result: format!("r-{src}"),
            from_lang: "en".to_string(),
            to_lang: "zh-CN".to_string(),
            provider: "google".to_string(),
            created_at: 0,
        };
        push_translate_history(&mut h, mk("1", "a"), 2);
        push_translate_history(&mut h, mk("2", "b"), 2);
        push_translate_history(&mut h, mk("3", "c"), 2);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].source, "c");
        push_translate_history(&mut h, mk("4", "b"), 2);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].source, "b");
    }

    #[test]
    fn settings_default_favorites_are_core_plugins() {
        let s = Settings::default();
        assert_eq!(
            s.favorite_plugins,
            vec!["clipboard", "notes", "translator", "screenshot"]
        );
        assert_eq!(s.screenshot_hotkey, "Ctrl+Alt+A");
        assert!(!s.auto_start);
        assert!(s.release_on_hide);
    }

    #[test]
    fn favorite_plugins_preserve_any_registered_plugin_id() {
        let raw = vec![
            " currency ".to_string(),
            "".to_string(),
            "clipboard".to_string(),
            "currency".to_string(),
            "  ".to_string(),
            "future-plugin".to_string(),
        ];
        assert_eq!(
            sanitize_favorite_plugins(&raw),
            vec!["currency", "clipboard", "future-plugin"]
        );
    }

    #[test]
    fn store_roundtrip_and_settings_defaults() {
        let dir = std::env::temp_dir().join(format!("qt-store-test-{}", new_id()));
        let mut store = Store::load(dir.clone());
        assert_eq!(store.data.settings.hotkey, "DoubleCtrl");
        store.data.notes.push(Note {
            id: "n1".into(),
            title: "标题".into(),
            content: "内容".into(),
            pinned: true,
            created_at: 1,
            updated_at: 2,
        });
        store.data.clipboard.push(text_item("c1", "hello", 3, false));
        store.save().unwrap();
        let loaded = Store::load(dir.clone());
        assert_eq!(loaded.data.notes.len(), 1);
        assert_eq!(loaded.data.notes[0].title, "标题");
        assert_eq!(loaded.data.clipboard[0].text, "hello");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupted_file_falls_back_to_default() {
        let dir = std::env::temp_dir().join(format!("qt-store-bad-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("data.json"), "{ not json").unwrap();
        let store = Store::load(dir.clone());
        assert!(store.data.clipboard.is_empty());
        assert_eq!(store.data.settings.clipboard_max_items, 500);
        let _ = fs::remove_dir_all(dir);
    }
}