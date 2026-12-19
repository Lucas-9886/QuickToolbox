<script setup lang="ts">
import { onBeforeUnmount, onMounted, reactive, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";
import type { Settings } from "@/core/types";
import { hotkeyKeys, hotkeyLabel } from "@/core/utils";

const props = defineProps<{ settings: Settings }>();
const emit = defineEmits<{ (e: "close"): void; (e: "saved", s: Settings): void }>();

const HOTKEY_PRESETS = [
  { value: "DoubleCtrl", label: "双击 Ctrl（推荐）", hint: "不占用系统热键，不会与其它应用抢注" },
  { value: "DoubleAlt", label: "双击 Alt", hint: "不占用系统热键" },
  { value: "DoubleShift", label: "双击 Shift", hint: "不占用系统热键" },
  { value: "Ctrl+Alt+Q", label: "Ctrl+Alt+Q", hint: "组合键（系统全局热键）" },
  { value: "Ctrl+Shift+Space", label: "Ctrl+Shift+Space", hint: "组合键（系统全局热键）" },
  { value: "Alt+Q", label: "Alt+Q", hint: "组合键（系统全局热键）" },
];
const SHOT_PRESETS = [
  { value: "Ctrl+Alt+A", label: "Ctrl+Alt+A" },
  { value: "Alt+A", label: "Alt+A" },
  { value: "Ctrl+Shift+A", label: "Ctrl+Shift+A" },
  { value: "F1", label: "F1" },
];
const MAX_ITEMS = [200, 500, 1000, 2000];
const PROVIDERS = [
  { id: "auto", label: "自动（彩云小译 → Google → MyMemory）" },
  { id: "caiyun", label: "彩云小译（国内 · 免 Key 体验）" },
  { id: "google", label: "Google 翻译（免 Key）" },
  { id: "mymemory", label: "MyMemory（免 Key）" },
  { id: "baidu", label: "百度翻译开放平台（国内 · 需 AppID + 密钥）" },
  { id: "deepl", label: "DeepL API（需 Key）" },
  { id: "llm", label: "大模型 API（OpenAI 兼容 · 含国内免费模型）" },
];
const LLM_PRESETS = [
  { id: "glm", name: "智谱 GLM-4-Flash（免费）", baseUrl: "https://open.bigmodel.cn/api/paas/v4", model: "glm-4-flash", local: false },
  { id: "silicon", name: "硅基流动 Qwen（免费模型）", baseUrl: "https://api.siliconflow.cn/v1", model: "Qwen/Qwen3-8B", local: false },
  { id: "deepseek", name: "DeepSeek", baseUrl: "https://api.deepseek.com/v1", model: "deepseek-chat", local: false },
  { id: "ollama", name: "Ollama 本地（免 Key）", baseUrl: "http://localhost:11434/v1", model: "qwen2.5:7b", local: true },
];

const form = reactive<Settings>({
  ...props.settings,
  favoritePlugins: [...props.settings.favoritePlugins],
});
const dataDir = ref("");
const saving = ref(false);
const recordingTarget = ref<"" | "main" | "screenshot">("");
const recordHint = ref("");
const activeHotkey = ref("");
const activeShotHotkey = ref("");

const maxOptions = MAX_ITEMS.includes(form.clipboardMaxItems)
  ? MAX_ITEMS
  : [...MAX_ITEMS, form.clipboardMaxItems].sort((a, b) => a - b);

function applyLlmPreset(p: (typeof LLM_PRESETS)[number]) {
  form.llmBaseUrl = p.baseUrl;
  form.llmModel = p.model;
  if (p.local && !form.llmApiKey.trim()) form.llmApiKey = "ollama";
}

// ------------------------- 快捷键录制 -------------------------

function stopRecording() {
  recordingTarget.value = "";
  recordHint.value = "";
}

function toggleRecording(target: "main" | "screenshot") {
  if (recordingTarget.value === target) {
    stopRecording();
  } else {
    recordingTarget.value = target;
    recordHint.value = "";
  }
}

function applyHotkeyPreset(target: "main" | "screenshot", value: string) {
  stopRecording();
  if (target === "main") form.hotkey = value;
  else form.screenshotHotkey = value;
}

function keyNameFromEvent(e: KeyboardEvent): string | null {
  const code = e.code || "";
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-2])$/.test(e.key)) return e.key;
  if (code === "Space") return "Space";
  // 兜底：部分输入法 / 注入按键没有 code，只用 key
  if (/^[a-zA-Z]$/.test(e.key)) return e.key.toUpperCase();
  if (/^[0-9]$/.test(e.key)) return e.key;
  if (e.key === " ") return "Space";
  return null;
}

function onRecorderKey(e: KeyboardEvent) {
  if (!recordingTarget.value) return;
  e.preventDefault();
  e.stopPropagation();
  if (e.repeat) return;
  // 未按任何修饰键的 Esc：取消录制（不关闭设置弹窗）
  if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
    stopRecording();
    return;
  }
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) {
    recordHint.value = mods.length
      ? `已按 ${mods.join(" + ")}，再按一个主键…（Esc 取消）`
      : "请按下一个主键…（Esc 取消）";
    return;
  }
  if (e.metaKey) {
    recordHint.value = "不支持 Win 键，请改用 Ctrl / Alt / Shift";
    return;
  }
  const main = keyNameFromEvent(e);
  if (!main) {
    recordHint.value = "不支持该按键，请用 字母 / 数字 / F1–F12 / 空格";
    return;
  }
  if (mods.length === 0 && !/^F\d+$/.test(main)) {
    recordHint.value = "请至少按住一个修饰键（Ctrl / Alt / Shift）";
    return;
  }
  if (recordingTarget.value === "main") form.hotkey = [...mods, main].join("+");
  else form.screenshotHotkey = [...mods, main].join("+");
  stopRecording();
}

onMounted(async () => {
  try {
    dataDir.value = await api.getDataDir();
  } catch {
    dataDir.value = "（仅在桌面应用中可见）";
  }
  try {
    activeHotkey.value = await api.getActiveHotkey();
  } catch {
    /* 忽略 */
  }
  try {
    activeShotHotkey.value = await api.getActiveScreenshotHotkey();
  } catch {
    /* 忽略 */
  }
  try {
    form.autoStart = await api.getAutostartStatus();
  } catch {
    /* 以设置里的值为准 */
  }
  window.addEventListener("keydown", onRecorderKey, true);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onRecorderKey, true);
});

async function save() {
  if (saving.value) return;
  if (recordingTarget.value) stopRecording();
  saving.value = true;
  try {
    const updated = await api.updateSettings({ ...form, favoritePlugins: [...form.favoritePlugins] });
    activeHotkey.value = updated.hotkey;
    activeShotHotkey.value = updated.screenshotHotkey;
    try {
      activeHotkey.value = await api.getActiveHotkey();
      activeShotHotkey.value = await api.getActiveScreenshotHotkey();
    } catch {
      /* 忽略 */
    }
    toast("设置已保存", "success");
    emit("saved", updated);
    emit("close");
  } catch (e) {
    toast(errText(e), "error", 3600);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <div class="modal-mask" @mousedown.self="emit('close')">
    <div class="modal">
      <div class="modal-head">
        <div class="modal-title">
          <span class="modal-title-icon"><Icon name="settings" :size="16" /></span>
          设置
        </div>
        <button class="icon-btn" title="关闭" @click="emit('close')">
          <Icon name="close" :size="15" />
        </button>
      </div>

      <div class="modal-body">
        <section class="form-sec">
          <div class="form-sec-title">呼出与窗口</div>
          <div class="form-row">
            <label>呼出快捷键</label>
            <div class="hotkey-control">
              <div class="hotkey-display" :class="{ recording: recordingTarget === 'main' }">
                <template v-if="recordingTarget === 'main'">
                  <span class="hotkey-rec-msg">{{ recordHint || "请按下新快捷键…（Esc 取消）" }}</span>
                </template>
                <template v-else>
                  <kbd v-for="k in hotkeyKeys(form.hotkey)" :key="k" class="kbd">{{ k }}</kbd>
                </template>
              </div>
              <button type="button" class="btn-ghost sm" @click="toggleRecording('main')">
                {{ recordingTarget === "main" ? "取消录制" : "录制" }}
              </button>
            </div>
          </div>
          <div class="form-row">
            <label>快捷预设</label>
            <div class="preset-row">
              <button
                v-for="p in HOTKEY_PRESETS"
                :key="p.value"
                type="button"
                class="chip"
                :class="{ active: form.hotkey === p.value }"
                :title="p.hint"
                @click="applyHotkeyPreset('main', p.value)"
              >
                {{ p.label }}
              </button>
            </div>
          </div>
          <p class="form-hint">
            当前生效：<b class="hotkey-active">{{ hotkeyLabel(activeHotkey) || "—" }}</b>。Alt+Space 容易被 uTools
            / 系统菜单占用；推荐「双击 Ctrl」——不占用系统热键，不会与其它应用抢注。
          </p>
          <div class="form-row">
            <label>主面板失焦时自动隐藏</label>
            <input type="checkbox" v-model="form.hideOnBlur" class="checkbox" />
          </div>
        </section>

        <section class="form-sec">
          <div class="form-sec-title">截屏</div>
          <div class="form-row">
            <label>截屏快捷键</label>
            <div class="hotkey-control">
              <div class="hotkey-display" :class="{ recording: recordingTarget === 'screenshot' }">
                <template v-if="recordingTarget === 'screenshot'">
                  <span class="hotkey-rec-msg">{{ recordHint || "请按下新的截屏快捷键…（Esc 取消）" }}</span>
                </template>
                <template v-else-if="form.screenshotHotkey">
                  <kbd v-for="k in hotkeyKeys(form.screenshotHotkey)" :key="k" class="kbd">{{ k }}</kbd>
                </template>
                <span v-else class="hotkey-rec-msg">未启用（仅面板 / 托盘触发）</span>
              </div>
              <button type="button" class="btn-ghost sm" @click="toggleRecording('screenshot')">
                {{ recordingTarget === "screenshot" ? "取消录制" : "录制" }}
              </button>
              <button
                v-if="form.screenshotHotkey"
                type="button"
                class="btn-ghost sm"
                title="关闭全局截屏快捷键，仅保留面板与托盘入口"
                @click="form.screenshotHotkey = ''"
              >
                关闭
              </button>
            </div>
          </div>
          <div class="form-row">
            <label>截屏预设</label>
            <div class="preset-row">
              <button
                v-for="p in SHOT_PRESETS"
                :key="p.value"
                type="button"
                class="chip"
                :class="{ active: form.screenshotHotkey === p.value }"
                @click="applyHotkeyPreset('screenshot', p.value)"
              >
                {{ p.label }}
              </button>
            </div>
          </div>
          <p class="form-hint">
            当前生效：<b class="hotkey-active">{{ activeShotHotkey || "未启用" }}</b>。Ctrl+Alt+A / Alt+A / F1
            可能被微信、QQ、Snipaste 等占用；冲突时启动会自动回退到备用键，也可以在这里录制新的组合键。
          </p>
        </section>

        <section class="form-sec">
          <div class="form-sec-title">启动与性能</div>
          <div class="form-row">
            <label>开机自启（登录后隐藏到托盘运行）</label>
            <input type="checkbox" v-model="form.autoStart" class="checkbox" />
          </div>
          <div class="form-row">
            <label>低内存模式：隐藏约 3 秒后释放界面</label>
            <input type="checkbox" v-model="form.releaseOnHide" class="checkbox" />
          </div>
          <p class="form-hint">
            开机自启后不加载界面，仅常驻托盘（几 MB 内存）；首次呼出才创建界面，隐藏约 3 秒后自动释放，下次呼出约 0.5
            秒重新加载。关闭低内存模式则保留界面，换取再次呼出零等待。
          </p>
        </section>

        <section class="form-sec">
          <div class="form-sec-title">剪贴板</div>
          <div class="form-row">
            <label>最多保留未收藏条目</label>
            <select v-model.number="form.clipboardMaxItems">
              <option v-for="n in maxOptions" :key="n" :value="n">{{ n }} 条</option>
            </select>
          </div>
          <p class="form-hint">收藏（星标）的条目不受上限影响，不会被自动清理。</p>
        </section>

        <section class="form-sec">
          <div class="form-sec-title">翻译引擎</div>
          <div class="form-row">
            <label>默认引擎</label>
            <select v-model="form.translateProvider">
              <option v-for="p in PROVIDERS" :key="p.id" :value="p.id">{{ p.label }}</option>
            </select>
          </div>

          <template v-if="form.translateProvider === 'auto' || form.translateProvider === 'caiyun'">
            <div class="form-row">
              <label>彩云小译 Token</label>
              <input
                v-model="form.caiyunToken"
                type="password"
                placeholder="留空使用内置免 Key 体验 Token"
                spellcheck="false"
              />
            </div>
            <p class="form-hint">
              彩云小译：国内直连、中英互译。留空时使用官方测试 Token；注册彩云科技开放平台可获 100 万字免费额度（有效期 1 个月），把正式 Token 填在这里即可。
            </p>
          </template>

          <template v-if="form.translateProvider === 'baidu'">
            <div class="form-row">
              <label>百度翻译 AppID</label>
              <input v-model="form.baiduAppId" placeholder="开放平台应用的 AppID" spellcheck="false" />
            </div>
            <div class="form-row">
              <label>百度翻译密钥</label>
              <input v-model="form.baiduApiKey" type="password" placeholder="开放平台应用的密钥" />
            </div>
            <p class="form-hint">
              在 fanyi-api.baidu.com 注册开通「通用文本翻译」后可获每月免费字符额度；填写 AppID 与密钥即可使用。
            </p>
          </template>

          <template v-if="form.translateProvider === 'deepl'">
            <div class="form-row">
              <label>DeepL API Key</label>
              <input v-model="form.deeplApiKey" type="password" placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx:fx" />
            </div>
            <div class="form-row">
              <label>使用免费版端点（api-free.deepl.com）</label>
              <input type="checkbox" v-model="form.deeplFree" class="checkbox" />
            </div>
          </template>

          <template v-if="form.translateProvider === 'llm'">
            <div class="form-row">
              <label>国内免费 / 常用预设</label>
              <div class="preset-row">
                <button
                  v-for="p in LLM_PRESETS"
                  :key="p.id"
                  type="button"
                  class="chip"
                  :title="`${p.baseUrl} · ${p.model}`"
                  @click="applyLlmPreset(p)"
                >
                  {{ p.name }}
                </button>
              </div>
            </div>
            <div class="form-row">
              <label>Base URL</label>
              <input v-model="form.llmBaseUrl" placeholder="https://api.openai.com/v1" spellcheck="false" />
            </div>
            <div class="form-row">
              <label>API Key</label>
              <input v-model="form.llmApiKey" type="password" placeholder="sk-…" spellcheck="false" />
            </div>
            <div class="form-row">
              <label>模型</label>
              <input v-model="form.llmModel" placeholder="gpt-4o-mini" spellcheck="false" />
            </div>
          </template>

          <p class="form-hint">
            「自动」模式按 彩云小译（国内直连，免 Key）→ Google → MyMemory 依次尝试；需要 API Key 的引擎仅在明确选择时使用。
          </p>
        </section>

        <section class="form-sec">
          <div class="form-sec-title">数据</div>
          <div class="form-row col">
            <label>本地数据目录</label>
            <code class="data-path">{{ dataDir }}</code>
          </div>
        </section>
      </div>

      <div class="modal-foot">
        <button class="btn-ghost" @click="emit('close')">取消</button>
        <button class="btn-primary" :disabled="saving" @click="save">{{ saving ? "保存中…" : "保存设置" }}</button>
      </div>
    </div>
  </div>
</template>