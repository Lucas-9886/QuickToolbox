<script setup lang="ts">
import { onMounted, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";
import { hotkeyKeys } from "@/core/utils";

const shotHotkey = ref("");
const saveDir = ref("");
const launching = ref(false);

onMounted(async () => {
  try {
    shotHotkey.value = await api.getActiveScreenshotHotkey();
  } catch {
    /* 忽略 */
  }
  try {
    saveDir.value = await api.screenshotSaveDir();
  } catch {
    /* 忽略 */
  }
});

async function start(mode: "region" | "full", delayMs: number) {
  if (launching.value) return;
  launching.value = true;
  try {
    await api.screenshotStart(mode, delayMs);
  } catch (e) {
    toast(errText(e), "error");
  } finally {
    setTimeout(() => (launching.value = false), 800);
  }
}

async function openDir() {
  try {
    await api.screenshotOpenSaveDir();
  } catch (e) {
    toast(errText(e), "error");
  }
}
</script>

<template>
  <div class="view shot-dash">
    <section class="shot-dash-hero">
      <div class="shot-hero-main">
        <div class="shot-hero-icon">
          <Icon name="screenshot" :size="26" />
        </div>
        <div class="shot-hero-text">
          <div class="shot-hero-kicker">SCREEN CAPTURE STUDIO</div>
          <h1>高级截屏</h1>
          <p>冻结画面后精修：智能选窗口、放大镜取色、全套标注，一步复制 / 保存 / 钉在桌面。</p>
        </div>
      </div>
      <div class="shot-hero-side">
        <div class="shot-hotkey-pill" title="截屏全局快捷键（可在设置中修改）">
          <span>截屏快捷键</span>
          <template v-if="shotHotkey">
            <kbd v-for="k in hotkeyKeys(shotHotkey)" :key="k" class="kbd sm">{{ k }}</kbd>
          </template>
          <template v-else>
            <em>未启用</em>
          </template>
        </div>
        <span class="shot-hero-note">全程本地处理 · 不上传任何画面</span>
      </div>
    </section>

    <div class="shot-actions">
      <button class="shot-start-card primary" :disabled="launching" @click="start('region', 0)">
        <div class="ssc-icon"><Icon name="screenshot" :size="22" /></div>
        <div class="ssc-body">
          <div class="ssc-title">区域截屏 <span class="ssc-badge">推荐</span></div>
          <div class="ssc-sub">拖动框选任意区域；指向窗口单击直接选中整个窗口</div>
        </div>
        <Icon name="arrow-up-right" :size="16" class="ssc-arrow" />
      </button>
      <button class="shot-start-card" :disabled="launching" @click="start('full', 0)">
        <div class="ssc-icon"><Icon name="fit" :size="22" /></div>
        <div class="ssc-body">
          <div class="ssc-title">整屏截取</div>
          <div class="ssc-sub">捕获鼠标所在显示器，进入标注界面继续精修</div>
        </div>
        <Icon name="arrow-up-right" :size="16" class="ssc-arrow" />
      </button>
      <button class="shot-start-card" :disabled="launching" @click="start('region', 3000)">
        <div class="ssc-icon"><Icon name="clock" :size="22" /></div>
        <div class="ssc-body">
          <div class="ssc-title">延时 3 秒</div>
          <div class="ssc-sub">先整理窗口 / 展开菜单，倒计时结束后再框选</div>
        </div>
        <Icon name="arrow-up-right" :size="16" class="ssc-arrow" />
      </button>
      <button class="shot-start-card" :disabled="launching" @click="start('region', 5000)">
        <div class="ssc-icon"><Icon name="clock" :size="22" /></div>
        <div class="ssc-body">
          <div class="ssc-title">延时 5 秒</div>
          <div class="ssc-sub">适合悬停菜单、弹窗等需要时间准备的画面</div>
        </div>
        <Icon name="arrow-up-right" :size="16" class="ssc-arrow" />
      </button>
    </div>

    <div class="shot-lower">
      <section class="shot-feature-card">
        <div class="shot-card-title"><Icon name="sparkles" :size="15" /> 好用在哪</div>
        <ul class="shot-feature-list">
          <li>
            <b>指哪截哪</b>
            <span>悬停高亮真实窗口边界与标题，单击即选中；也可自由拖动框选，8 个手柄微调，移动选区不丢位。</span>
          </li>
          <li>
            <b>放大镜 + 取色</b>
            <span>框选与调整时实时显示像素放大镜、十六进制色值与像素坐标，对齐和取色不用猜。</span>
          </li>
          <li>
            <b>一套顺手的标注</b>
            <span>矩形、椭圆、箭头、画笔、荧光笔、马赛克、文字、序号；8 色 + 自定义、三档粗细、Ctrl+Z 撤销重做。</span>
          </li>
          <li>
            <b>三个出口都顺手</b>
            <span>Enter 复制、Ctrl+S 另存 PNG、Ctrl+P 钉在桌面；复制和贴图的截图同时进入剪贴板历史。</span>
          </li>
        </ul>
      </section>

      <div class="shot-side-col">
        <section class="shot-feature-card">
          <div class="shot-card-title"><Icon name="key" :size="15" /> 快捷键</div>
          <div class="shot-keys-grid">
            <span><kbd class="kbd sm">Enter</kbd> 复制</span>
            <span><kbd class="kbd sm">Ctrl</kbd><kbd class="kbd sm">S</kbd> 保存</span>
            <span><kbd class="kbd sm">Ctrl</kbd><kbd class="kbd sm">P</kbd> 钉桌面</span>
            <span><kbd class="kbd sm">Ctrl</kbd><kbd class="kbd sm">Z</kbd> 撤销</span>
            <span><kbd class="kbd sm">V</kbd> 选择</span>
            <span><kbd class="kbd sm">R</kbd> 矩形</span>
            <span><kbd class="kbd sm">E</kbd> 椭圆</span>
            <span><kbd class="kbd sm">A</kbd> 箭头</span>
            <span><kbd class="kbd sm">P</kbd> 画笔</span>
            <span><kbd class="kbd sm">H</kbd> 荧光笔</span>
            <span><kbd class="kbd sm">M</kbd> 马赛克</span>
            <span><kbd class="kbd sm">T</kbd> 文字</span>
            <span><kbd class="kbd sm">N</kbd> 序号</span>
            <span><kbd class="kbd sm">Esc</kbd> / 右键取消</span>
          </div>
        </section>

        <section class="shot-feature-card shot-save-card">
          <div class="shot-card-title"><Icon name="save" :size="15" /> 保存位置</div>
          <code class="data-path" :title="saveDir">{{ saveDir || "加载中…" }}</code>
          <div class="shot-save-foot">
            <span class="muted">PNG 无损 · 自动带时间文件名</span>
            <button class="btn-ghost sm" @click="openDir">
              <Icon name="arrow-up-right" :size="12" />
              打开目录
            </button>
          </div>
        </section>
      </div>
    </div>
  </div>
</template>