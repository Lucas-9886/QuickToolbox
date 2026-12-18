// 插件注册表：主框架只认识这张表，新增插件 = 在这里登记一项 + 提供对应视图
import type { IconName } from "@/components/icons";
import type { PluginId } from "@/core/types";

export interface PluginMeta {
  id: PluginId;
  name: string;
  tagline: string;
  description: string;
  icon: IconName;
  /** 主色（用于卡片图标底色等） */
  accent: string;
}

export const PLUGINS: PluginMeta[] = [
  {
    id: "clipboard",
    name: "剪贴板",
    tagline: "历史 · 搜索 · 置顶到桌面",
    description: "自动记录复制过的文字与图片，可搜索、一键回贴，还能钉到桌面随时查看。",
    icon: "clipboard",
    accent: "#6c8cff",
  },
  {
    id: "notes",
    name: "备忘录",
    tagline: "随手记 · 自动保存",
    description: "轻量本地备忘录，输入即存、支持搜索与置顶，数据只保存在你的电脑上。",
    icon: "note",
    accent: "#f5b545",
  },
  {
    id: "translator",
    name: "翻译",
    tagline: "中英互译 · 多引擎",
    description: "输入或粘贴文本即时翻译；默认免 Key 引擎，也可接入 DeepL 或大模型 API。",
    icon: "translate",
    accent: "#3ddc97",
  },
];

export function pluginById(id: PluginId): PluginMeta | undefined {
  return PLUGINS.find((p) => p.id === id);
}