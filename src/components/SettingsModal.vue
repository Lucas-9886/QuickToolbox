<script setup lang="ts">
import { onMounted, reactive, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";
import type { Settings } from "@/core/types";

const props = defineProps<{ settings: Settings }>();
const emit = defineEmits<{ (e: "close"): void; (e: "saved", s: Settings): void }>();

const HOTKEYS = ["Alt+Q", "Alt+Space", "Ctrl+Alt+Space", "Ctrl+Space", "Ctrl+Shift+Space"];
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

function applyPreset(p: (typeof LLM_PRESETS)[number]) {
  form.llmBaseUrl = p.baseUrl;
  form.llmModel = p.model;
  if (p.local && !form.llmApiKey.trim()) form.llmApiKey = "ollama";
}

const form = reactive<Settings>({ ...props.settings });
const dataDir = ref("");
const saving = ref(false);

const hotkeyOptions = HOTKEYS.includes(form.hotkey) ? HOTKEYS : [form.hotkey, ...HOTKEYS];
const maxOptions = MAX_ITEMS.includes(form.clipboardMaxItems)
  ? MAX_ITEMS
  : [...MAX_ITEMS, form.clipboardMaxItems].sort((a, b) => a - b);

onMounted(async () => {
  try {
    dataDir.value = await api.getDataDir();
  } catch {
    dataDir.value = "（仅在桌面应用中可见）";
  }
});

async function save() {
  if (saving.value) return;
  saving.value = true;
  try {
    const updated = await api.updateSettings({ ...form });
    toast("设置已保存", "success");
    emit("saved", updated);
    emit("close");
  } catch (e) {
    toast(errText(e), "error", 3200);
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
          <Icon name="settings" :size="16" />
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
            <label>全局呼出快捷键</label>
            <select v-model="form.hotkey">
              <option v-for="k in hotkeyOptions" :key="k" :value="k">{{ k }}</option>
            </select>
          </div>
          <div class="form-row">
            <label>主面板失焦时自动隐藏</label>
            <input type="checkbox" v-model="form.hideOnBlur" class="checkbox" />
          </div>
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
                  @click="applyPreset(p)"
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