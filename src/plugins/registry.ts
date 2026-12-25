// 插件注册表（唯一插件清单）：主框架只认识这张表。
// 新增工具 = 写一个 Vue 视图 + 在这里登记一项；ToolPluginId 会从 PLUGINS 自动推导。
import type { Component } from "vue";
import type { IconName } from "@/components/icons";
import ClipboardView from "@/plugins/clipboard/ClipboardView.vue";
import NotesView from "@/plugins/notes/NotesView.vue";
import TranslateView from "@/plugins/translator/TranslateView.vue";
import ScreenshotView from "@/plugins/screenshot/ScreenshotView.vue";
import CalculatorView from "@/plugins/calculator/CalculatorView.vue";
import CurrencyView from "@/plugins/currency/CurrencyView.vue";
import TimestampView from "@/plugins/timestamp/TimestampView.vue";
import CodecView from "@/plugins/codec/CodecView.vue";
import JsonView from "@/plugins/json/JsonView.vue";
import PasswordView from "@/plugins/password/PasswordView.vue";
import QuickShareView from "@/plugins/quickshare/QuickShareView.vue";

export type PluginGroup = "core" | "tool" | "network";

/** 注入给插件 stat 回调的实时统计（插件按需读取） */
export interface PluginStats {
  clipboardCount: number;
  notesCount: number;
  translateCount: number;
}

export interface PluginMeta {
  id: string;
  name: string;
  tagline: string;
  description: string;
  icon: IconName;
  /** 主色（用于卡片图标底色等） */
  accent: string;
  /** 分组：核心插件 / 实用小工具（用于插件市场分区） */
  group: PluginGroup;
  /** 工具视图组件；主框架通过 <component :is> 动态渲染，新增工具无需改 App.vue */
  view: Component;
  /** 首页卡片底部徽标：静态文案或按实时统计生成 */
  stat?: string | ((stats: PluginStats) => string);
}

/** 保留字面量 id 类型：新增一项后 ToolPluginId 自动包含新 id */
function definePlugins<const T extends readonly PluginMeta[]>(plugins: T): T {
  return plugins;
}

export const PLUGINS = definePlugins([
  {
    id: "clipboard",
    name: "剪贴板",
    tagline: "历史 · 搜索 · 置顶到桌面",
    description: "自动记录复制过的文字与图片，可搜索、一键回贴，图片可放大预览，还能钉到桌面随时查看。",
    icon: "clipboard",
    accent: "#6c8cff",
    group: "core",
    view: ClipboardView,
    stat: (s) => `${s.clipboardCount} 条记录`,
  },
  {
    id: "notes",
    name: "备忘录",
    tagline: "随手记 · 自动保存",
    description: "轻量本地备忘录，输入即存、支持搜索与置顶，数据只保存在你的电脑上。",
    icon: "note",
    accent: "#f5b545",
    group: "core",
    view: NotesView,
    stat: (s) => `${s.notesCount} 篇笔记`,
  },
  {
    id: "translator",
    name: "翻译",
    tagline: "中英互译 · 国内免费源",
    description: "默认优先国内直连的彩云小译，Google / MyMemory 兜底，也可接入百度翻译、DeepL 或大模型。",
    icon: "translate",
    accent: "#3ddc97",
    group: "core",
    view: TranslateView,
    stat: (s) => `${s.translateCount} 条记录`,
  },
  {
    id: "screenshot",
    name: "截屏",
    tagline: "框选 · 标注 · 钉桌面",
    description: "智能窗口识别、放大镜取色、矩形 / 箭头 / 文字 / 马赛克 / 序号标注，一键复制、保存或钉在桌面。",
    icon: "screenshot",
    accent: "#5cc8ff",
    group: "core",
    view: ScreenshotView,
    stat: "区域 · 整屏 · 延时",
  },
  {
    id: "calculator",
    name: "计算器",
    tagline: "算式即时求值",
    description: "支持 + − × ÷、括号、幂、开方与常用函数，输入即出结果，Enter 一键复制。",
    icon: "calculator",
    accent: "#ff8a5c",
    group: "tool",
    view: CalculatorView,
    stat: "支持函数与百分号",
  },
  {
    id: "currency",
    name: "汇率转换",
    tagline: "人民币 ⇄ 美元 · 实时汇率",
    description: "默认展示人民币转美元，支持 32 种常用货币实时换算、一键互换、常用金额与热门货币表，离线时自动使用最近一次汇率缓存。",
    icon: "currency",
    accent: "#3ddc97",
    group: "tool",
    view: CurrencyView,
    stat: "默认 CNY → USD · 多源实时汇率",
  },
  {
    id: "timestamp",
    name: "时间戳",
    tagline: "Unix ↔ 本地时间",
    description: "实时显示当前时间戳，秒 / 毫秒与日期时间双向换算，复制即用。",
    icon: "clock",
    accent: "#5cc8ff",
    group: "tool",
    view: TimestampView,
    stat: "秒 / 毫秒双向换算",
  },
  {
    id: "codec",
    name: "编解码",
    tagline: "Base64 · URL",
    description: "文本 Base64 与 URL 编解码，UTF-8 安全、本地即时完成，支持一键互换。",
    icon: "code",
    accent: "#a78bfa",
    group: "tool",
    view: CodecView,
    stat: "UTF-8 安全 · 本地处理",
  },
  {
    id: "json",
    name: "JSON",
    tagline: "格式化 · 校验 · 压缩",
    description: "JSON 格式化、压缩与语法错误定位，全部在本地处理，不上传任何数据。",
    icon: "braces",
    accent: "#4ade80",
    group: "tool",
    view: JsonView,
    stat: "错误行列定位",
  },
  {
    id: "password",
    name: "密码生成",
    tagline: "高强度随机",
    description: "基于系统加密随机数生成密码，可配置长度与字符集，并实时显示强度与熵值。",
    icon: "key",
    accent: "#f472b6",
    group: "tool",
    view: PasswordView,
    stat: "crypto 随机 · 强度评估",
  },
  {
    id: "quickshare",
    name: "快传",
    tagline: "局域网 · 手机秒传电脑",
    description:
      "手机与电脑在同一 Wi-Fi 下扫码即用，无需安装 App：把链接、文字、相册图片或文件直接传到电脑，也能反向发送到手机。",
    icon: "send",
    accent: "#38bdf8",
    group: "network",
    view: QuickShareView,
    stat: "局域网直连 · 扫码即用",
  },
]);

/** 所有可收藏到主菜单的工具 id（从 PLUGINS 自动推导，无需手工维护联合类型） */
export type ToolPluginId = (typeof PLUGINS)[number]["id"];

/** 注册表中一项插件的完整类型（保留字面量 id，供 HomeView 等组件做精确事件类型） */
export type RegisteredPlugin = (typeof PLUGINS)[number];

export const GROUP_ORDER: PluginGroup[] = ["core", "tool", "network"];

export const GROUP_META: Record<PluginGroup, { title: string; desc: string }> = {
  core: { title: "核心插件", desc: "默认加入主菜单的核心工具" },
  tool: { title: "实用小工具", desc: "按需点亮爱心，把常用的小工具加进主菜单（汇率换算需要联网获取最新汇率）" },
  network: { title: "局域网互联", desc: "手机与电脑在同一局域网内轻量互传" },
};

/** 默认加入主菜单的插件（需与 src-tauri/src/store.rs::default_favorite_plugins 保持一致） */
export const DEFAULT_FAVORITES: ToolPluginId[] = ["clipboard", "notes", "translator", "screenshot"];

/** 首页卡片徽标文案：统一由注册表提供，HomeView 不再按插件 id 写 switch */
export function pluginStat(plugin: PluginMeta, stats: PluginStats): string {
  if (typeof plugin.stat === "function") return plugin.stat(stats);
  return plugin.stat ?? "";
}