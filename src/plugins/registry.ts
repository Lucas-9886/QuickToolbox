// 插件注册表：主框架只认识这张表，新增插件 = 在这里登记一项 + 提供对应视图
import type { IconName } from "@/components/icons";
import type { ToolPluginId } from "@/core/types";

export type PluginGroup = "core" | "tool";

export interface PluginMeta {
  id: ToolPluginId;
  name: string;
  tagline: string;
  description: string;
  icon: IconName;
  /** 主色（用于卡片图标底色等） */
  accent: string;
  /** 分组：核心插件 / 离线小工具（用于插件市场分区） */
  group: PluginGroup;
}

export const PLUGINS: PluginMeta[] = [
  {
    id: "clipboard",
    name: "剪贴板",
    tagline: "历史 · 搜索 · 置顶到桌面",
    description: "自动记录复制过的文字与图片，可搜索、一键回贴，图片可放大预览，还能钉到桌面随时查看。",
    icon: "clipboard",
    accent: "#6c8cff",
    group: "core",
  },
  {
    id: "notes",
    name: "备忘录",
    tagline: "随手记 · 自动保存",
    description: "轻量本地备忘录，输入即存、支持搜索与置顶，数据只保存在你的电脑上。",
    icon: "note",
    accent: "#f5b545",
    group: "core",
  },
  {
    id: "translator",
    name: "翻译",
    tagline: "中英互译 · 国内免费源",
    description: "默认优先国内直连的彩云小译，Google / MyMemory 兜底，也可接入百度翻译、DeepL 或大模型。",
    icon: "translate",
    accent: "#3ddc97",
    group: "core",
  },
  {
    id: "screenshot",
    name: "截屏",
    tagline: "框选 · 标注 · 钉桌面",
    description: "智能窗口识别、放大镜取色、矩形 / 箭头 / 文字 / 马赛克 / 序号标注，一键复制、保存或钉在桌面。",
    icon: "screenshot",
    accent: "#5cc8ff",
    group: "core",
  },
  {
    id: "calculator",
    name: "计算器",
    tagline: "算式即时求值",
    description: "支持 + − × ÷、括号、幂、开方与常用函数，输入即出结果，Enter 一键复制。",
    icon: "calculator",
    accent: "#ff8a5c",
    group: "tool",
  },
  {
    id: "timestamp",
    name: "时间戳",
    tagline: "Unix ↔ 本地时间",
    description: "实时显示当前时间戳，秒 / 毫秒与日期时间双向换算，复制即用。",
    icon: "clock",
    accent: "#5cc8ff",
    group: "tool",
  },
  {
    id: "codec",
    name: "编解码",
    tagline: "Base64 · URL",
    description: "文本 Base64 与 URL 编解码，UTF-8 安全、本地即时完成，支持一键互换。",
    icon: "code",
    accent: "#a78bfa",
    group: "tool",
  },
  {
    id: "json",
    name: "JSON",
    tagline: "格式化 · 校验 · 压缩",
    description: "JSON 格式化、压缩与语法错误定位，全部在本地处理，不上传任何数据。",
    icon: "braces",
    accent: "#4ade80",
    group: "tool",
  },
  {
    id: "password",
    name: "密码生成",
    tagline: "高强度随机",
    description: "基于系统加密随机数生成密码，可配置长度与字符集，并实时显示强度与熵值。",
    icon: "key",
    accent: "#f472b6",
    group: "tool",
  },
];

export const GROUP_META: Record<PluginGroup, { title: string; desc: string }> = {
  core: { title: "核心插件", desc: "默认加入主菜单的核心工具" },
  tool: { title: "离线小工具", desc: "按需点亮爱心，把常用的小工具加进主菜单" },
};

export const DEFAULT_FAVORITES: ToolPluginId[] = ["clipboard", "notes", "translator", "screenshot"];

export function pluginById(id: string): PluginMeta | undefined {
  return PLUGINS.find((p) => p.id === id);
}