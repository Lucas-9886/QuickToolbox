<script setup lang="ts">
// 快传：局域网内手机 ↔ 电脑轻量互传（PC 端工作台）
// 手机端是后端内嵌的单页网页，扫码或输入 6 位配对码即可连接；本视图负责配对管理、收件箱与发件箱。
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import Icon from "@/components/Icon.vue";
import type { IconName } from "@/components/icons";
import { api, errText } from "@/core/api";
import { copyWithToast } from "@/core/actions";
import { toast } from "@/core/toast";
import type { PendingPair, QuickshareStatus, ShareDevice, ShareItem } from "@/core/types";

type FilterKind = "all" | "link" | "text" | "image" | "file";

const kindOptions: { id: FilterKind; label: string }[] = [
  { id: "all", label: "全部" },
  { id: "link", label: "链接" },
  { id: "text", label: "文字" },
  { id: "image", label: "图片" },
  { id: "file", label: "文件" },
];

const KIND_META: Record<string, { label: string; icon: IconName; color: string }> = {
  link: { label: "链接", icon: "arrow-up-right", color: "#7cb8ff" },
  text: { label: "文字", icon: "text", color: "#b8c0da" },
  image: { label: "图片", icon: "image", color: "#45e0a0" },
  file: { label: "文件", icon: "file", color: "#f6bd5c" },
};

const status = ref<QuickshareStatus | null>(null);
const inbox = ref<ShareItem[]>([]);
const outbox = ref<ShareItem[]>([]);
const devices = ref<ShareDevice[]>([]);
const loading = ref(true);
const busy = ref(false);
const sending = ref(false);
const sendingFiles = ref(false);
const filter = ref<FilterKind>("all");
const sendText = ref("");
const nowTick = ref(Date.now());
const shareMode = ref<"lan" | "relay">("lan");
const relayUrlInput = ref("");
const relayKeyInput = ref("");
const relaySaving = ref(false);
const relayCreating = ref(false);
const resettingPair = ref(false);
let relayUrlSynced = false;

// 图片灯箱
const previewId = ref<string | null>(null);
const zoom = ref(1);
const panX = ref(0);
const panY = ref(0);
const dragging = ref(false);
let dragOrigin: { x: number; y: number; px: number; py: number } | null = null;

let unlisten: UnlistenFn | undefined;
let tickTimer: ReturnType<typeof setInterval> | undefined;
let pollTimer: ReturnType<typeof setInterval> | undefined;
let refreshTimer: ReturnType<typeof setTimeout> | undefined;

const unreadCount = computed(() => inbox.value.filter((i) => !i.read).length);
const filteredInbox = computed(() => {
  const list = [...inbox.value].sort((a, b) => Number(b.pinned) - Number(a.pinned));
  if (filter.value === "all") return list;
  return list.filter((i) => i.kind === filter.value);
});
const preview = computed(() => inbox.value.find((i) => i.id === previewId.value) ?? null);
const relayRoom = computed(() => status.value?.relayRoom ?? null);
const relayConfigured = computed(() => !!status.value?.relayUrl);
const relaySecondsLeft = computed(() => Math.max(0, Math.ceil(((relayRoom.value?.expiresAt ?? 0) - nowTick.value) / 1000)));
const relayExpiryLabel = computed(() => {
  if (!relayRoom.value) return "";
  const s = relaySecondsLeft.value;
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h > 0 ? `${h} 小时 ${m} 分` : `${Math.max(1, m)} 分钟`;
});
const relayHost = computed(() => {
  const raw = status.value?.relayUrl || "";
  try {
    return new URL(raw).host;
  } catch {
    return raw;
  }
});

function kindMeta(kind: string) {
  return KIND_META[kind] ?? KIND_META.file;
}
function kindLabel(kind: string) {
  return kindMeta(kind).label;
}
function countOf(kind: FilterKind): number {
  if (kind === "all") return inbox.value.length;
  return inbox.value.filter((i) => i.kind === kind).length;
}
function fileUrl(id: string): string {
  return `http://qtfile.localhost/${encodeURIComponent(id)}`;
}
function platformLabel(platform: string): string {
  if (platform === "ios") return "iPhone / iPad";
  if (platform === "android") return "Android";
  return "浏览器";
}
function fmtSize(n: number): string {
  if (!n && n !== 0) return "";
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}
function fmtTime(ts: number): string {
  if (!ts) return "";
  const d = new Date(ts);
  const now = new Date(nowTick.value);
  const diff = now.getTime() - ts;
  if (diff >= 0 && diff < 60_000) return "刚刚";
  if (diff >= 0 && diff < 3_600_000) return `${Math.floor(diff / 60_000)} 分钟前`;
  const hm = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  if (d.toDateString() === now.toDateString()) return `今天 ${hm}`;
  return `${d.getMonth() + 1}/${d.getDate()} ${hm}`;
}
function fmtAgo(ts: number): string {
  return ts ? fmtTime(ts) : "尚未连接";
}
function formatCode(code: string): string {
  return code && code.length === 6 ? `${code.slice(0, 3)} ${code.slice(3)}` : code || "······";
}

async function refreshAll() {
  try {
    const [st, ib, ob, dv] = await Promise.all([
      api.quickshareStatus(),
      api.quickshareInbox(),
      api.quickshareOutbox(),
      api.quickshareDevices(),
    ]);
    status.value = st;
    inbox.value = ib;
    outbox.value = ob;
    devices.value = dv;
    if (!relayUrlSynced && st.relayUrl) {
      relayUrlInput.value = st.relayUrl;
      relayUrlSynced = true;
    }
  } catch (e) {
    toast(errText(e), "error");
  } finally {
    loading.value = false;
  }
}
function scheduleRefresh() {
  if (refreshTimer) clearTimeout(refreshTimer);
  refreshTimer = setTimeout(() => void refreshAll(), 120);
}

async function togglePower() {
  if (busy.value || !status.value) return;
  busy.value = true;
  const next = !status.value.running;
  try {
    status.value = await api.quickshareSetEnabled(next);
    if (next) {
      await refreshAll();
      if (shareMode.value === "relay" && status.value?.relayUrl && !status.value.relayRoom) void createRelayRoom(true);
    } else {
      await refreshAll();
    }
    toast(next ? "快传服务已开启" : "快传服务已停止", next ? "success" : "info");
  } catch (e) {
    toast(errText(e), "error");
    await refreshAll();
  } finally {
    busy.value = false;
  }
}

async function decidePair(p: PendingPair, approve: boolean) {
  try {
    status.value = await api.quicksharePairDecision(p.id, approve);
    devices.value = await api.quickshareDevices();
    toast(approve ? `已允许「${p.name}」配对` : `已拒绝「${p.name}」`, approve ? "success" : "info");
  } catch (e) {
    toast(errText(e), "error");
    await refreshAll();
  }
}

function copyUrl() {
  if (!status.value?.primaryUrl) return;
  void copyWithToast(status.value.primaryUrl, "已复制固定访问地址");
}
function copyInvite() {
  if (!status.value?.pairUrl) return;
  void copyWithToast(status.value.pairUrl, "已复制固定配对链接（长期有效）");
}
async function resetPair() {
  if (resettingPair.value) return;
  if (!window.confirm("重置后旧二维码、旧配对链接和旧配对码立即失效；已配对设备保持连接。确定重置？")) return;
  resettingPair.value = true;
  try {
    status.value = await api.quickshareResetPair();
    toast("已重置配对二维码与配对码，已配对设备不受影响", "success");
  } catch (e) {
    toast(errText(e), "error");
  } finally {
    resettingPair.value = false;
  }
}
function copyRelayLink() {
  if (!relayRoom.value?.shareUrl) return;
  void copyWithToast(relayRoom.value.shareUrl, "已复制远程收件链接");
}

function switchMode(mode: "lan" | "relay") {
  shareMode.value = mode;
  if (mode === "relay" && status.value?.running && relayConfigured.value && !relayRoom.value && !relayCreating.value) {
    void createRelayRoom(true);
  }
}

async function saveRelay(clearKey = false) {
  if (relaySaving.value) return;
  const url = relayUrlInput.value.trim();
  if (!url) {
    toast("请填写中转站地址", "error");
    return;
  }
  relaySaving.value = true;
  try {
    const key = relayKeyInput.value.trim();
    status.value = await api.quickshareSetRelay(url, key || null, clearKey);
    relayKeyInput.value = "";
    relayUrlSynced = true;
    relayUrlInput.value = status.value.relayUrl;
    toast(clearKey ? "已清除中转站访问密钥" : "中转站配置已保存", "success");
    if (status.value.running && status.value.relayUrl) await createRelayRoom(true);
  } catch (e) {
    toast(errText(e), "error");
  } finally {
    relaySaving.value = false;
  }
}

async function createRelayRoom(silent = false) {
  if (relayCreating.value) return;
  relayCreating.value = true;
  try {
    status.value = await api.quickshareCreateRelayRoom();
    if (!silent) toast("已生成远程收件二维码（24 小时内有效）", "success");
  } catch (e) {
    toast(errText(e), "error");
    await refreshAll();
  } finally {
    relayCreating.value = false;
  }
}

async function dropRelayRoom() {
  try {
    status.value = await api.quickshareDropRelayRoom();
    toast("已停用本次远程收件", "info");
  } catch (e) {
    toast(errText(e), "error");
  }
}

function syncUnread() {
  if (status.value) status.value = { ...status.value, unread: unreadCount.value };
}

async function copyItem(item: ShareItem) {
  try {
    await api.quickshareCopyItem(item.id);
    item.read = true;
    syncUnread();
    toast(
      item.kind === "image" ? "图片已复制到剪贴板" : item.kind === "link" ? "链接已复制到剪贴板" : "文字已复制到剪贴板",
      "success",
    );
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function openItem(item: ShareItem) {
  try {
    await api.quickshareOpenItem(item.id);
    item.read = true;
    syncUnread();
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function saveToNote(item: ShareItem) {
  try {
    await api.quickshareSaveToNote(item.id);
    item.read = true;
    syncUnread();
    toast("已保存到备忘录", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function saveAs(item: ShareItem) {
  try {
    const dest = await api.quickshareSaveAs(item.id);
    if (dest) {
      item.read = true;
      syncUnread();
      toast(`已保存：${dest}`, "success");
    }
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function togglePin(item: ShareItem) {
  try {
    item.pinned = await api.quickshareTogglePin(item.id);
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function deleteItem(item: ShareItem) {
  try {
    await api.quickshareDeleteItem(item.id);
    inbox.value = inbox.value.filter((i) => i.id !== item.id);
    if (previewId.value === item.id) closePreview();
    syncUnread();
  } catch (e) {
    toast(errText(e), "error");
  }
}

function onRowClick(item: ShareItem) {
  if (item.kind === "image") openPreview(item);
  else if (item.kind === "link" || item.kind === "text") void copyItem(item);
  else void openItem(item);
}

function primaryAction(item: ShareItem) {
  onRowClick(item);
}

async function markAllRead() {
  try {
    await api.quickshareMarkRead(null);
    inbox.value = inbox.value.map((i) => ({ ...i, read: true }));
    syncUnread();
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function clearRead() {
  if (!window.confirm("清理所有已读且未置顶的内容？图片和文件也会从本地移除。")) return;
  try {
    const n = await api.quickshareClearInbox();
    await refreshAll();
    toast(n > 0 ? `已清理 ${n} 条已读内容` : "没有可清理的已读内容", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function removeDevice(d: ShareDevice) {
  if (!window.confirm(`移除设备「${d.name}」？移除后该手机需要重新扫码配对。`)) return;
  try {
    await api.quickshareRemoveDevice(d.id);
    await refreshAll();
    toast("已移除设备", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function sendTextToPhone() {
  const text = sendText.value.trim();
  if (!text || sending.value) return;
  sending.value = true;
  try {
    await api.quickshareSendText(text);
    sendText.value = "";
    await refreshAll();
    toast("已发送，手机网页「电脑发来」可见", "success");
  } catch (e) {
    toast(errText(e), "error");
  } finally {
    sending.value = false;
  }
}

async function sendFiles() {
  if (sendingFiles.value) return;
  sendingFiles.value = true;
  try {
    const n = await api.quickshareSendFilesDialog();
    if (n > 0) {
      await refreshAll();
      toast(`已添加 ${n} 个文件到发件箱`, "success");
    }
  } catch (e) {
    toast(errText(e), "error");
  } finally {
    sendingFiles.value = false;
  }
}

async function removeOutbox(item: ShareItem) {
  try {
    await api.quickshareDeleteItem(item.id);
    await refreshAll();
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function clearOutbox() {
  if (!window.confirm("清空发件箱？手机端将无法再下载这些文件。")) return;
  try {
    await api.quickshareClearOutbox();
    await refreshAll();
    toast("已清空发件箱", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function openDir() {
  try {
    await api.quickshareOpenDir();
  } catch (e) {
    toast(errText(e), "error");
  }
}

// ---------------- 图片灯箱 ----------------
function openPreview(item: ShareItem) {
  previewId.value = item.id;
  resetZoom();
}
function closePreview() {
  previewId.value = null;
  dragging.value = false;
  dragOrigin = null;
}
function resetZoom() {
  zoom.value = 1;
  panX.value = 0;
  panY.value = 0;
}
function fitZoom() {
  resetZoom();
}
function clampZoom(v: number) {
  return Math.min(8, Math.max(0.4, v));
}
function nudgeZoom(factor: number) {
  zoom.value = clampZoom(zoom.value * factor);
  if (zoom.value <= 1) {
    panX.value = 0;
    panY.value = 0;
  }
}
function onWheel(e: WheelEvent) {
  nudgeZoom(e.deltaY < 0 ? 1.15 : 1 / 1.15);
}
function toggleDoubleZoom() {
  if (zoom.value > 1) resetZoom();
  else zoom.value = 2;
}
function onPointerDown(e: PointerEvent) {
  if (zoom.value <= 1 || e.button !== 0) return;
  dragging.value = true;
  dragOrigin = { x: e.clientX, y: e.clientY, px: panX.value, py: panY.value };
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
}
function onPointerMove(e: PointerEvent) {
  if (!dragOrigin) return;
  panX.value = dragOrigin.px + (e.clientX - dragOrigin.x);
  panY.value = dragOrigin.py + (e.clientY - dragOrigin.y);
}
function onPointerUp(e: PointerEvent) {
  dragging.value = false;
  dragOrigin = null;
  try {
    (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
  } catch {
    /* 指针已释放 */
  }
}
function copyPreview() {
  if (preview.value) void copyItem(preview.value);
}
function savePreview() {
  if (preview.value) void saveAs(preview.value);
}

function onKeyCapture(e: KeyboardEvent) {
  if (!preview.value) return;
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopImmediatePropagation();
    closePreview();
  } else if (e.key === "+" || e.key === "=") {
    e.preventDefault();
    e.stopImmediatePropagation();
    nudgeZoom(1.2);
  } else if (e.key === "-") {
    e.preventDefault();
    e.stopImmediatePropagation();
    nudgeZoom(1 / 1.2);
  } else if (e.key === "0") {
    e.preventDefault();
    e.stopImmediatePropagation();
    resetZoom();
  }
}

onMounted(async () => {
  await refreshAll();
  unlisten = await listen("quickshare-changed", scheduleRefresh);
  tickTimer = setInterval(() => {
    nowTick.value = Date.now();
  }, 1000);
  pollTimer = setInterval(() => {
    if (status.value?.running) void refreshAll();
  }, 15000);
  window.addEventListener("keydown", onKeyCapture, true);
});

onBeforeUnmount(() => {
  unlisten?.();
  if (tickTimer) clearInterval(tickTimer);
  if (pollTimer) clearInterval(pollTimer);
  if (refreshTimer) clearTimeout(refreshTimer);
  window.removeEventListener("keydown", onKeyCapture, true);
});
</script>

<template>
  <div class="view qs-view">
    <!-- 顶部状态条 -->
    <div class="qs-top">
      <div class="qs-status" :class="{ live: status?.running }">
        <span class="qs-live-dot" aria-hidden="true" />
        <template v-if="status?.running">
          <span class="qs-status-text">快传运行中</span>
          <button class="qs-top-url" title="点击复制访问地址" @click="copyUrl">
            {{ status.primaryUrl }}
            <Icon name="copy" :size="11" />
          </button>
        </template>
        <template v-else>
          <span class="qs-status-text">快传未开启</span>
          <span class="qs-status-sub">仅在本机局域网内可用</span>
        </template>
      </div>
      <div class="spacer" />
      <button v-if="status?.running" class="btn-ghost sm" @click="openDir">
        <Icon name="folder" :size="13" />
        打开文件夹
      </button>
      <button class="btn-ghost sm" :class="{ danger: status?.running }" :disabled="busy || loading" @click="togglePower">
        <Icon :name="status?.running ? 'close' : 'zap'" :size="13" />
        {{ status?.running ? "停止服务" : "开启快传" }}
      </button>
    </div>

    <!-- 空状态：未开启 -->
    <div v-if="loading" class="qs-empty big">正在读取快传状态…</div>
    <div v-else-if="status && !status.running" class="qs-off">
      <div class="qs-off-art" aria-hidden="true">
        <div class="qs-off-phone">
          <Icon name="send" :size="24" />
        </div>
        <div class="qs-off-beam"><i /><i /><i /></div>
        <div class="qs-off-pc">
          <Icon name="zap" :size="26" />
        </div>
      </div>
      <div class="qs-off-title">手机与电脑，同网秒传</div>
      <p class="qs-off-desc">
        开启后在局域网内启动一个轻量服务：手机扫码打开网页，就能把链接、文字、相册图片或文件直接传到电脑，也能从电脑反向发送到手机。无需安装 App，数据不离开当前 Wi-Fi。
      </p>
      <button class="btn-primary qs-off-btn" :disabled="busy" @click="togglePower">
        <Icon name="zap" :size="14" />
        开启局域网快传
      </button>
      <div class="qs-off-notes">
        <span><Icon name="lock" :size="12" /> 固定域名与固定配对码 · 新设备配对需电脑确认 · 每设备独立令牌</span>
        <span><Icon name="alert" :size="12" /> 首次开启如遇 Windows 防火墙提示，请勾选「专用网络」并允许</span>
      </div>
    </div>

    <!-- 运行中 -->
    <template v-else-if="status">
      <!-- 待确认配对请求 -->
      <div v-if="status.pendingPairs.length" class="qs-pending">
        <div class="qs-pending-head">
          <span class="qs-pending-pulse" aria-hidden="true" />
          新设备请求配对
        </div>
        <div v-for="p in status.pendingPairs" :key="p.id" class="qs-pending-row">
          <div class="qs-pending-info">
            <b>{{ p.name }}</b>
            <span>{{ platformLabel(p.platform) }} · {{ fmtTime(p.createdAt) }} 请求连接</span>
          </div>
          <button class="btn-ghost sm" @click="decidePair(p, false)">拒绝</button>
          <button class="btn-primary sm" @click="decidePair(p, true)">
            <Icon name="check" :size="12" />
            允许
          </button>
        </div>
      </div>

      <div class="qs-grid">
        <!-- 左列：配对 / 设备 / 发到手机 -->
        <aside class="qs-side">
          <section class="qs-card qs-pair">
            <div class="qs-mode-tabs" role="tablist" aria-label="快传模式">
              <button
                class="qs-mode-tab"
                :class="{ active: shareMode === 'lan' }"
                role="tab"
                :aria-selected="shareMode === 'lan'"
                @click="switchMode('lan')"
              >
                局域网直连
              </button>
              <button
                class="qs-mode-tab"
                :class="{ active: shareMode === 'relay' }"
                role="tab"
                :aria-selected="shareMode === 'relay'"
                @click="switchMode('relay')"
              >
                远程中转
              </button>
            </div>

            <template v-if="shareMode === 'lan'">
              <div class="qs-card-title">
                <Icon name="send" :size="13" />
                手机扫码配对
              </div>
              <div class="qs-qr-wrap" :data-invite="status.pairUrl">
                <div v-if="status.qrSvg" class="qs-qr" v-html="status.qrSvg" />
                <div v-else class="qs-qr-empty">正在生成二维码…</div>
              </div>
              <div class="qs-stable-tag" :class="{ fallback: !status.stableUrl }">
                <Icon :name="status.stableUrl ? 'check' : 'alert'" :size="11" />
                {{ status.stableUrl ? "固定二维码 · 长期有效 · 重启或换 IP 免重扫" : "固定域名不可用，当前使用局域网 IP" }}
              </div>
              <div class="qs-code-row">
                <span class="qs-code-label">配对码</span>
                <button class="qs-code" title="点击复制固定配对码" @click="copyWithToast(status.pairCode, '已复制固定配对码')">
                  {{ formatCode(status.pairCode) }}
                </button>
                <button
                  class="qs-reset-pair"
                  type="button"
                  title="重置配对二维码与配对码（已配对设备保持连接）"
                  :disabled="resettingPair"
                  @click="resetPair"
                >
                  <Icon name="refresh" :size="10" />
                  {{ resettingPair ? "重置中" : "重置" }}
                </button>
              </div>
              <div class="qs-url-row" :title="status.primaryUrl">
                <span class="qs-code-label">{{ status.stableUrl ? "固定地址" : "地址" }}</span>
                <code>{{ status.primaryUrl.replace("http://", "") }}</code>
                <button class="icon-btn" title="复制访问地址" @click="copyUrl"><Icon name="copy" :size="13" /></button>
              </div>
              <button class="qs-copy-invite" title="复制长期有效的配对链接，手机收藏后打开即可自动配对" @click="copyInvite">
                <Icon name="send" :size="11" />
                复制固定配对链接（手机收藏后长期可用）
              </button>
              <div v-if="status.stableUrl || status.urls.length > 1" class="qs-alt-urls">
                <span>{{ status.stableUrl ? "IP 备用" : "其他网卡" }}</span>
                <button
                  v-for="u in (status.stableUrl ? status.urls.slice(0, 3) : status.urls.slice(1, 3))"
                  :key="u"
                  title="复制这个 IP 地址"
                  @click="copyWithToast(u, '已复制 IP 地址')"
                >
                  {{ u.replace("http://", "") }}
                </button>
              </div>
              <p class="qs-hint">
                同一 Wi-Fi 扫码配对；旧码失效可点重置。<br />建议在路由器为电脑绑定固定 IP，长期连接更稳。
              </p>
            </template>

            <template v-else>
              <div class="qs-card-title">
                <Icon name="zap" :size="13" />
                远程中转收件
              </div>
              <template v-if="relayConfigured">
                <template v-if="relayRoom">
                  <div class="qs-qr-wrap qs-qr-relay" :data-relay-invite="relayRoom.shareUrl">
                    <div v-if="relayRoom.qrSvg" class="qs-qr" v-html="relayRoom.qrSvg" />
                    <div v-else class="qs-qr-empty">正在生成二维码…</div>
                  </div>
                  <div class="qs-countdown">
                    <span>远程链接{{ relaySecondsLeft > 0 ? `剩 ${relayExpiryLabel}` : "已过期" }}</span>
                  </div>
                  <div class="qs-url-row">
                    <span class="qs-code-label">中转</span>
                    <code>{{ relayHost }}</code>
                    <button class="icon-btn" title="复制远程收件链接" @click="copyRelayLink">
                      <Icon name="copy" :size="13" />
                    </button>
                  </div>
                  <button class="qs-copy-invite" @click="copyRelayLink">
                    <Icon name="send" :size="11" />
                    复制远程收件链接（发给手机）
                  </button>
                  <p v-if="status.relayError" class="qs-relay-err">{{ status.relayError }}</p>
                  <div class="qs-relay-actions">
                    <button class="qs-mini-btn" :disabled="relayCreating" @click="createRelayRoom(false)">
                      <Icon name="refresh" :size="11" />
                      {{ relayCreating ? "生成中…" : "刷新二维码" }}
                    </button>
                    <button class="qs-mini-btn" :disabled="relayCreating" @click="dropRelayRoom">停用</button>
                  </div>
                  <p class="qs-hint">手机在移动网络 / 任意外网扫码即可上传；电脑自动收件，收件后中转站文件立即删除。</p>
                </template>
                <template v-else>
                  <p v-if="!status.running" class="qs-mini-empty">先开启快传服务，再生成远程收件二维码</p>
                  <button v-else class="qs-relay-create" :disabled="relayCreating" @click="createRelayRoom(false)">
                    <Icon name="zap" :size="13" />
                    {{ relayCreating ? "正在连接中转站…" : "生成远程收件二维码" }}
                  </button>
                  <p v-if="status.relayError" class="qs-relay-err">{{ status.relayError }}</p>
                  <p class="qs-hint">中转站：{{ relayHost }} · 链接 24 小时内有效，上传后电脑端自动收件。</p>
                </template>
                <details class="qs-relay-cfg">
                  <summary>修改中转站配置</summary>
                  <input
                    v-model="relayUrlInput"
                    class="qs-relay-input"
                    placeholder="https://qt-relay.example.workers.dev"
                    spellcheck="false"
                  />
                  <input
                    v-model="relayKeyInput"
                    class="qs-relay-input"
                    type="password"
                    :placeholder="status.relayKeySet ? '访问密钥已保存（留空保持不变）' : '访问密钥（可选）'"
                  />
                  <div class="qs-relay-actions">
                    <button class="qs-mini-btn" :disabled="relaySaving" @click="saveRelay(false)">
                      {{ relaySaving ? "保存中…" : "保存并刷新" }}
                    </button>
                    <button v-if="status.relayKeySet" class="qs-mini-btn" :disabled="relaySaving" @click="saveRelay(true)">
                      清除密钥
                    </button>
                  </div>
                </details>
              </template>
              <template v-else>
                <p class="qs-hint">
                  手机没连同一个 Wi-Fi？配置一个中转站（Cloudflare Worker + R2 单文件模板在仓库 <code>relay/</code> 目录），手机扫码上传，电脑自动从中间站下载收件。
                </p>
                <input
                  v-model="relayUrlInput"
                  class="qs-relay-input"
                  placeholder="https://qt-relay.example.workers.dev"
                  spellcheck="false"
                />
                <input
                  v-model="relayKeyInput"
                  class="qs-relay-input"
                  type="password"
                  placeholder="访问密钥（可选，与 Worker 的 RELAY_KEY 一致）"
                />
                <button class="qs-relay-create" :disabled="relaySaving || !status.running" @click="saveRelay(false)">
                  <Icon name="zap" :size="13" />
                  {{ relaySaving ? "正在保存…" : "保存中转站并生成二维码" }}
                </button>
                <p v-if="!status.running" class="qs-hint">请先开启快传服务。</p>
              </template>
            </template>
          </section>

          <section class="qs-card qs-devices">
            <div class="qs-card-title">
              <Icon name="lock" :size="13" />
              已配对设备
              <span class="qs-badge">{{ devices.length }}</span>
            </div>
            <div v-if="!devices.length" class="qs-mini-empty">还没有设备，用手机扫码即可配对</div>
            <div v-for="d in devices" :key="d.id" class="qs-dev">
              <span class="qs-dev-ic"><Icon name="send" :size="13" /></span>
              <div class="qs-dev-main">
                <b>{{ d.name }}</b>
                <span>{{ platformLabel(d.platform) }} · 最近 {{ fmtAgo(d.lastSeenAt) }}</span>
              </div>
              <button class="icon-btn danger" title="移除设备" @click="removeDevice(d)">
                <Icon name="trash" :size="13" />
              </button>
            </div>
            <div class="qs-savedir" :title="status.filesDir">保存到 {{ status.filesDir }}</div>
          </section>
        </aside>

        <!-- 右列：发到手机 + 收件箱 -->
        <div class="qs-main">
          <section class="qs-card qs-send">
            <div class="qs-send-head">
              <div class="qs-card-title">
                <Icon name="arrow-up-right" :size="13" />
                发送到手机
              </div>
              <span class="qs-send-sub">在手机网页「电脑发来」查看</span>
              <div class="spacer" />
              <span v-if="outbox.length" class="qs-out-count">发件箱 {{ outbox.length }} 条</span>
              <button v-if="outbox.length" class="link-btn" @click="clearOutbox">清空</button>
            </div>
            <div class="qs-send-body">
              <textarea
                v-model="sendText"
                class="qs-send-input"
                placeholder="输入文字或粘贴链接，Ctrl+Enter 快速发送…"
                spellcheck="false"
                @keydown.ctrl.enter="sendTextToPhone"
              />
              <div class="qs-send-actions">
                <button class="btn-primary sm" :disabled="!sendText.trim() || sending" @click="sendTextToPhone">
                  <Icon name="send" :size="12" />
                  发送
                </button>
                <button class="btn-ghost sm" :disabled="sendingFiles" @click="sendFiles">
                  <Icon name="plus" :size="12" />
                  选择文件
                </button>
              </div>
            </div>
            <div v-if="outbox.length" class="qs-outbox">
              <div v-for="it in outbox" :key="it.id" class="qs-out-row">
                <span class="qs-out-kind" :style="{ color: kindMeta(it.kind).color }">{{ kindLabel(it.kind) }}</span>
                <span class="qs-out-title" :title="it.title">{{ it.title }}</span>
                <button class="icon-btn danger" title="从发件箱删除" @click="removeOutbox(it)">
                  <Icon name="close" :size="11" />
                </button>
              </div>
            </div>
          </section>

          <section class="qs-card qs-inbox">
          <div class="qs-inbox-head">
            <div class="qs-card-title">
              收到的内容
              <span class="qs-badge accent">{{ inbox.length }}</span>
              <span v-if="unreadCount" class="qs-unread-chip">{{ unreadCount }} 条未读</span>
            </div>
            <div class="spacer" />
            <button class="link-btn" :disabled="!unreadCount" @click="markAllRead">全部已读</button>
            <button class="link-btn" :disabled="!inbox.length" @click="clearRead">清空已读</button>
          </div>
          <div class="qs-filters">
            <button
              v-for="k in kindOptions"
              :key="k.id"
              class="qs-filter"
              :class="{ active: filter === k.id }"
              @click="filter = k.id"
            >
              {{ k.label }}
              <i v-if="countOf(k.id) && k.id !== 'all'">{{ countOf(k.id) }}</i>
            </button>
          </div>

          <div class="qs-list">
            <div v-if="!inbox.length" class="qs-empty">
              <div class="qs-empty-ic"><Icon name="send" :size="24" /></div>
              <div class="qs-empty-title">等待手机发来内容</div>
              <div class="qs-empty-sub">手机扫码后，把网页链接、文字、相册图片或文件发过来，会立刻出现在这里。</div>
            </div>
            <div v-else-if="!filteredInbox.length" class="qs-empty">
              <div class="qs-empty-title">没有「{{ kindOptions.find((k) => k.id === filter)?.label }}」类型的内容</div>
            </div>
            <div
              v-for="item in filteredInbox"
              :key="item.id"
              class="qs-item"
              :class="{ unread: !item.read, pinned: item.pinned }"
              @click="onRowClick(item)"
            >
              <div class="qs-item-thumb" :class="`k-${item.kind}`">
                <img v-if="item.kind === 'image'" :src="fileUrl(item.id)" :alt="item.title" loading="lazy" />
                <Icon v-else :name="kindMeta(item.kind).icon" :size="18" />
              </div>
              <div class="qs-item-body">
                <div class="qs-item-title-row">
                  <span v-if="!item.read" class="qs-dot" title="未读" />
                  <span class="qs-item-title">{{ item.title }}</span>
                  <span v-if="item.pinned" class="qs-item-pin" title="已置顶"><Icon name="pin" :size="11" /></span>
                </div>
                <div v-if="item.kind === 'link'" class="qs-item-sub url">
                  {{ item.text && item.text !== item.url ? item.text + " · " : "" }}{{ item.url }}
                </div>
                <div v-else-if="item.kind === 'text'" class="qs-item-sub">{{ item.text }}</div>
                <div v-else class="qs-item-sub">{{ item.fileName }} · {{ fmtSize(item.size) }}</div>
                <div class="qs-item-meta">
                  <span>{{ item.sourceName || "手机" }}</span>
                  <span>·</span>
                  <span>{{ fmtTime(item.createdAt) }}</span>
                  <span v-if="item.kind === 'image'" class="qs-open-hint">点击放大</span>
                </div>
              </div>
              <div class="qs-item-actions" @click.stop>
                <button
                  class="icon-btn"
                  :title="item.kind === 'image' ? '预览图片' : item.kind === 'file' ? '打开' : '复制'"
                  @click.stop="primaryAction(item)"
                >
                  <Icon :name="item.kind === 'image' ? 'zoom-in' : item.kind === 'file' ? 'arrow-up-right' : 'copy'" :size="13" />
                </button>
                <button v-if="item.url" class="icon-btn" title="在浏览器打开链接" @click.stop="openItem(item)">
                  <Icon name="arrow-up-right" :size="13" />
                </button>
                <button
                  v-if="item.kind === 'file' || item.kind === 'image'"
                  class="icon-btn"
                  title="另存为"
                  @click.stop="saveAs(item)"
                >
                  <Icon name="save" :size="13" />
                </button>
                <button class="icon-btn" title="保存到备忘录" @click.stop="saveToNote(item)">
                  <Icon name="note" :size="13" />
                </button>
                <button
                  class="icon-btn"
                  :class="{ on: item.pinned }"
                  :title="item.pinned ? '取消置顶' : '置顶'"
                  @click.stop="togglePin(item)"
                >
                  <Icon name="pin" :size="13" />
                </button>
                <button class="icon-btn danger" title="删除" @click.stop="deleteItem(item)">
                  <Icon name="trash" :size="13" />
                </button>
              </div>
            </div>
          </div>
          <div class="qs-inbox-foot">
            收到的文件保存在本地 · 单文件上限 {{ status.maxFileMb }} MB · 远程中转收件后立即删除中间站副本
          </div>
          </section>
        </div>
      </div>
    </template>

    <!-- 图片灯箱 -->
    <div v-if="preview" class="qs-lightbox">
      <div class="qs-lb-top">
        <div class="qs-lb-info">
          <b>{{ preview.title }}</b>
          <span>{{ preview.fileName }} · {{ fmtSize(preview.size) }}</span>
        </div>
        <div class="qs-lb-actions">
          <button class="icon-btn" title="缩小 (-)" @click="nudgeZoom(1 / 1.2)"><Icon name="zoom-out" :size="14" /></button>
          <button class="qs-lb-pct" title="适应窗口" @click="fitZoom">{{ Math.round(zoom * 100) }}%</button>
          <button class="icon-btn" title="放大 (+)" @click="nudgeZoom(1.2)"><Icon name="zoom-in" :size="14" /></button>
          <button class="icon-btn" title="适应窗口 (0)" @click="fitZoom"><Icon name="fit" :size="14" /></button>
          <span class="qs-lb-sep" />
          <button class="btn-ghost sm" @click="copyPreview"><Icon name="copy" :size="12" />复制图片</button>
          <button class="btn-ghost sm" @click="savePreview"><Icon name="save" :size="12" />另存为</button>
          <button class="icon-btn" title="关闭 (Esc)" @click="closePreview"><Icon name="close" :size="15" /></button>
        </div>
      </div>
      <div
        class="qs-lb-stage"
        :class="{ zoomed: zoom > 1, dragging }"
        @wheel.prevent="onWheel"
        @pointerdown="onPointerDown"
        @pointermove="onPointerMove"
        @pointerup="onPointerUp"
        @pointercancel="onPointerUp"
        @dblclick="toggleDoubleZoom"
      >
        <img
          class="qs-lb-img"
          :src="fileUrl(preview.id)"
          :alt="preview.title"
          :style="{ transform: `translate(${panX}px, ${panY}px) scale(${zoom})` }"
          draggable="false"
        />
      </div>
      <div class="qs-lb-foot">滚轮缩放 · 放大后拖动平移 · 双击切换 100% / 200% · Esc 关闭</div>
    </div>
  </div>
</template>

<style scoped>
.qs-view {
  position: relative;
  padding: 0 16px 12px;
  gap: 10px;
  min-height: 0;
}

/* 顶部状态条 */
.qs-top {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 2px 0;
  min-height: 32px;
}
.qs-status {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  font-size: 12.5px;
  color: var(--text-dim);
}
.qs-live-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--muted);
  flex: none;
}
.qs-status.live .qs-live-dot {
  background: var(--green);
  box-shadow: 0 0 0 4px rgba(69, 224, 160, 0.14), 0 0 12px rgba(69, 224, 160, 0.7);
}
.qs-status-text {
  font-weight: 600;
  color: var(--text);
  white-space: nowrap;
}
.qs-status-sub {
  color: var(--muted);
  font-size: 11.5px;
}
.qs-top-url {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 26px;
  padding: 0 9px;
  border-radius: 8px;
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 11.5px;
  color: #a9d8ff;
  background: rgba(56, 189, 248, 0.1);
  border: 1px solid rgba(56, 189, 248, 0.22);
  transition: background 0.12s ease, border-color 0.12s ease;
}
.qs-top-url:hover {
  background: rgba(56, 189, 248, 0.18);
  border-color: rgba(56, 189, 248, 0.4);
}

/* 未开启空状态 */
.qs-off {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  text-align: center;
  padding: 10px 20px 30px;
}
.qs-off-art {
  display: flex;
  align-items: center;
  gap: 0;
  margin-bottom: 4px;
}
.qs-off-phone,
.qs-off-pc {
  width: 72px;
  height: 72px;
  border-radius: 22px;
  display: grid;
  place-items: center;
  position: relative;
  border: 1px solid rgba(255, 255, 255, 0.14);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.18), 0 16px 34px rgba(0, 0, 0, 0.35);
}
.qs-off-phone {
  background: linear-gradient(145deg, #2a9fe0, #2b6fff);
  color: #fff;
}
.qs-off-pc {
  background: linear-gradient(145deg, #7c6cff, #9b6dff);
  color: #fff;
}
.qs-off-beam {
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 0 10px;
}
.qs-off-beam i {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: linear-gradient(135deg, #6fd5ff, #a78bfa);
  opacity: 0.35;
  animation: qs-pulse 1.6s ease-in-out infinite;
}
.qs-off-beam i:nth-child(2) {
  animation-delay: 0.2s;
}
.qs-off-beam i:nth-child(3) {
  animation-delay: 0.4s;
}
@keyframes qs-pulse {
  0%,
  100% {
    opacity: 0.25;
    transform: scale(0.85);
  }
  50% {
    opacity: 1;
    transform: scale(1.2);
  }
}
.qs-off-title {
  font-size: 19px;
  font-weight: 700;
  letter-spacing: 0.3px;
}
.qs-off-desc {
  margin: 0;
  max-width: 520px;
  font-size: 12.5px;
  line-height: 1.7;
  color: var(--text-dim);
}
.qs-off-btn {
  height: 38px;
  padding: 0 22px;
  font-size: 13.5px;
  border-radius: 11px;
  margin-top: 4px;
}
.qs-off-notes {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-top: 12px;
  font-size: 11.5px;
  color: var(--muted);
}
.qs-off-notes span {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  justify-content: center;
}
.qs-off-notes svg {
  flex: none;
  color: var(--text-dim);
}

/* 待确认配对 */
.qs-pending {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 10px 12px;
  border-radius: 13px;
  background: linear-gradient(135deg, rgba(246, 189, 92, 0.12), rgba(124, 140, 255, 0.08));
  border: 1px solid rgba(246, 189, 92, 0.35);
  box-shadow: 0 8px 22px rgba(0, 0, 0, 0.18);
}
.qs-pending-head {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  font-weight: 650;
  color: var(--gold);
}
.qs-pending-pulse {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--gold);
  box-shadow: 0 0 0 4px rgba(246, 189, 92, 0.18);
  animation: qs-blink 1.2s ease-in-out infinite;
}
@keyframes qs-blink {
  50% {
    opacity: 0.4;
  }
}
.qs-pending-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.qs-pending-info {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: baseline;
  gap: 8px;
}
.qs-pending-info b {
  font-size: 13px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.qs-pending-info span {
  font-size: 11.5px;
  color: var(--muted);
  white-space: nowrap;
}

/* 主体两列 */
.qs-grid {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 292px minmax(0, 1fr);
  gap: 10px;
}
.qs-main {
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.qs-side {
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-right: 2px;
}
.qs-card {
  flex: none;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid var(--border);
  border-radius: 14px;
  padding: 11px 12px;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05);
}
.qs-card-title {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  font-weight: 650;
  color: var(--text-dim);
  letter-spacing: 0.3px;
  margin-bottom: 9px;
}
.qs-card-title svg {
  color: var(--accent);
}
.qs-badge {
  font-size: 10.5px;
  font-weight: 600;
  padding: 1px 6px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.08);
  color: var(--text-dim);
}
.qs-badge.accent {
  background: rgba(124, 140, 255, 0.2);
  color: #c2ccff;
}

/* 二维码卡片 */
.qs-pair {
  display: flex;
  flex-direction: column;
  align-items: stretch;
}
.qs-mode-tabs {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 4px;
  padding: 3px;
  margin-bottom: 10px;
  border-radius: 11px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border);
}
.qs-mode-tab {
  height: 30px;
  border-radius: 8px;
  font-size: 12px;
  font-weight: 600;
  color: var(--muted);
  transition: color 0.12s ease, background 0.12s ease, box-shadow 0.12s ease;
}
.qs-mode-tab:hover {
  color: var(--text);
}
.qs-mode-tab.active {
  color: #fff;
  background: linear-gradient(135deg, rgba(56, 189, 248, 0.24), rgba(124, 140, 255, 0.28));
  box-shadow: inset 0 0 0 1px rgba(124, 160, 255, 0.35), 0 4px 12px rgba(0, 0, 0, 0.22);
}
.qs-qr-relay {
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.35), 0 0 0 4px rgba(56, 189, 248, 0.16);
}
.qs-relay-input {
  width: 100%;
  height: 34px;
  margin-top: 7px;
  padding: 0 10px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border);
  color: var(--text);
  font-size: 12px;
  outline: none;
  transition: border-color 0.12s ease, box-shadow 0.12s ease;
}
.qs-relay-input:focus {
  border-color: rgba(124, 160, 255, 0.55);
  box-shadow: 0 0 0 3px rgba(124, 140, 255, 0.12);
}
.qs-relay-create {
  width: 100%;
  height: 36px;
  margin-top: 8px;
  border-radius: 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  font-size: 12px;
  font-weight: 600;
  color: #eaf4ff;
  background: linear-gradient(135deg, rgba(56, 189, 248, 0.25), rgba(124, 140, 255, 0.32));
  border: 1px solid rgba(124, 160, 255, 0.36);
  transition: filter 0.12s ease, transform 0.12s ease;
}
.qs-relay-create:hover:not(:disabled) {
  filter: brightness(1.12);
}
.qs-relay-create:disabled {
  opacity: 0.55;
  cursor: default;
}
.qs-relay-actions {
  display: flex;
  gap: 6px;
  margin-top: 8px;
}
.qs-mini-btn {
  height: 28px;
  padding: 0 10px;
  border-radius: 8px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
  color: var(--text-dim);
  background: rgba(255, 255, 255, 0.055);
  border: 1px solid var(--border);
  transition: color 0.12s ease, background 0.12s ease, border-color 0.12s ease;
}
.qs-mini-btn:hover:not(:disabled) {
  color: #fff;
  background: rgba(124, 140, 255, 0.16);
  border-color: rgba(124, 160, 255, 0.35);
}
.qs-mini-btn:disabled {
  opacity: 0.5;
  cursor: default;
}
.qs-relay-err {
  margin: 8px 0 0;
  padding: 7px 9px;
  border-radius: 8px;
  font-size: 11px;
  line-height: 1.45;
  color: #ffc9c9;
  background: rgba(248, 113, 113, 0.1);
  border: 1px solid rgba(248, 113, 113, 0.26);
}
.qs-relay-cfg {
  margin-top: 10px;
  padding-top: 8px;
  border-top: 1px dashed var(--border);
}
.qs-relay-cfg summary {
  cursor: pointer;
  font-size: 11px;
  color: var(--muted);
  user-select: none;
}
.qs-relay-cfg summary:hover {
  color: var(--text-dim);
}
.qs-qr-wrap {
  align-self: center;
  width: 150px;
  height: 150px;
  padding: 8px;
  border-radius: 16px;
  background: #fff;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.35), 0 0 0 4px rgba(124, 140, 255, 0.14);
  display: grid;
  place-items: center;
}
.qs-qr {
  width: 100%;
  height: 100%;
  display: grid;
  place-items: center;
}
.qs-qr :deep(svg) {
  width: 100%;
  height: 100%;
  display: block;
}
.qs-qr-empty {
  color: #64708f;
  font-size: 11.5px;
}
.qs-countdown {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 9px;
  font-size: 11px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.qs-cdbar {
  flex: 1;
  height: 4px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.08);
  overflow: hidden;
}
.qs-cdbar b {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, #38bdf8, #7c8cff);
  transition: width 0.4s linear;
}
.qs-stable-tag {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 9px;
  font-size: 10.5px;
  line-height: 1.45;
  color: #86e3bd;
}
.qs-stable-tag svg {
  flex: none;
}
.qs-stable-tag.fallback {
  color: #f6c67a;
}
.qs-reset-pair {
  flex: none;
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 24px;
  padding: 0 8px;
  border-radius: 7px;
  font-size: 10.5px;
  color: var(--muted);
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid rgba(255, 255, 255, 0.08);
  transition: color 0.12s ease, border-color 0.12s ease, background 0.12s ease;
}
.qs-reset-pair:hover:not(:disabled) {
  color: #ffd0d0;
  border-color: rgba(255, 123, 123, 0.35);
  background: rgba(255, 123, 123, 0.1);
}
.qs-reset-pair:disabled {
  opacity: 0.55;
}
.qs-code-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 9px;
}
.qs-code-label {
  flex: none;
  font-size: 11px;
  color: var(--muted);
  width: 34px;
}
.qs-code {
  flex: none;
  min-width: 122px;
  height: 30px;
  padding: 0 10px;
  border-radius: 9px;
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 16.5px;
  font-weight: 700;
  letter-spacing: 2px;
  white-space: nowrap;
  color: #fff;
  background: linear-gradient(135deg, rgba(56, 189, 248, 0.22), rgba(124, 140, 255, 0.24));
  border: 1px solid rgba(124, 160, 255, 0.35);
  transition: filter 0.12s ease;
}
.qs-code:hover {
  filter: brightness(1.15);
}
.qs-code-tip {
  flex: 1;
  min-width: 0;
  text-align: right;
  font-size: 10.5px;
  color: var(--muted);
  white-space: nowrap;
}
.qs-url-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 7px;
  padding: 4px 4px 4px 0;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.18);
  border: 1px solid var(--border);
}
.qs-url-row .qs-code-label {
  width: auto;
  padding-left: 8px;
  white-space: nowrap;
}
.qs-url-row code {
  flex: 1;
  min-width: 0;
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 11px;
  color: #a9d8ff;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  user-select: text;
}
.qs-url-row .icon-btn {
  width: 24px;
  height: 24px;
}
.qs-copy-invite {
  align-self: flex-start;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin-top: 6px;
  padding: 2px 4px;
  border-radius: 6px;
  font-size: 11px;
  color: #9fc9ff;
  transition: color 0.12s ease, background 0.12s ease;
}
.qs-copy-invite:hover {
  color: #cfe4ff;
  background: rgba(56, 189, 248, 0.1);
}
.qs-alt-urls {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 6px;
  margin-top: 5px;
  font-size: 10.5px;
  color: var(--muted);
}
.qs-alt-urls button {
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 10.5px;
  color: var(--text-dim);
  padding: 1px 5px;
  border-radius: 5px;
  background: rgba(255, 255, 255, 0.05);
}
.qs-alt-urls button:hover {
  color: #a9d8ff;
  background: rgba(56, 189, 248, 0.12);
}
.qs-hint {
  margin: 8px 0 0;
  font-size: 11px;
  line-height: 1.55;
  color: var(--muted);
}

/* 设备列表 */
.qs-mini-empty {
  font-size: 11.5px;
  color: var(--muted);
  padding: 2px 0 4px;
}
.qs-dev {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 2px;
  border-radius: 9px;
}
.qs-dev:hover {
  background: rgba(255, 255, 255, 0.035);
}
.qs-dev-ic {
  width: 28px;
  height: 28px;
  border-radius: 9px;
  display: grid;
  place-items: center;
  flex: none;
  color: #8fd4ff;
  background: rgba(56, 189, 248, 0.12);
  border: 1px solid rgba(56, 189, 248, 0.2);
}
.qs-dev-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  line-height: 1.35;
}
.qs-dev-main b {
  font-size: 12.5px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.qs-dev-main span {
  font-size: 10.5px;
  color: var(--muted);
}
.qs-savedir {
  margin-top: 6px;
  padding-top: 7px;
  border-top: 1px dashed rgba(255, 255, 255, 0.08);
  font-size: 10.5px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 发送到手机 */
.qs-send {
  padding: 9px 12px 10px;
}
.qs-send-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 7px;
  min-height: 20px;
}
.qs-send-head .qs-card-title {
  margin-bottom: 0;
}
.qs-send-sub {
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.qs-out-count {
  flex: none;
  font-size: 11px;
  color: var(--text-dim);
  white-space: nowrap;
}
.qs-send-body {
  display: flex;
  gap: 8px;
}
.qs-send-input {
  flex: 1;
  min-width: 0;
  height: 60px;
  resize: none;
  padding: 7px 10px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.2);
  border: 1px solid var(--border);
  outline: none;
  color: var(--text);
  font-size: 12.5px;
  line-height: 1.5;
}
.qs-send-input:focus {
  border-color: rgba(124, 140, 255, 0.55);
  box-shadow: 0 0 0 3px rgba(124, 140, 255, 0.1);
}
.qs-send-input::placeholder {
  color: var(--muted);
}
.qs-send-actions {
  flex: none;
  width: 96px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.qs-send-actions button {
  flex: 1;
  height: auto;
  padding: 0 8px;
  white-space: nowrap;
}
.qs-outbox {
  margin-top: 7px;
  padding-top: 6px;
  border-top: 1px dashed rgba(255, 255, 255, 0.08);
  max-height: 72px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.qs-out-row {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 21px;
  flex: none;
}
.qs-out-row .icon-btn {
  width: 20px;
  height: 20px;
  flex: none;
}
.qs-out-kind {
  flex: none;
  font-size: 10px;
  font-weight: 600;
  padding: 0 5px;
  border-radius: 5px;
  background: rgba(255, 255, 255, 0.06);
}
.qs-out-title {
  flex: 1;
  min-width: 0;
  font-size: 11.5px;
  color: var(--text-dim);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 收件箱 */
.qs-inbox {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 11px 12px 8px;
}
.qs-inbox-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 22px;
}
.qs-inbox-head .qs-card-title {
  margin-bottom: 0;
}
.qs-unread-chip {
  font-size: 10.5px;
  padding: 1px 7px;
  border-radius: 999px;
  color: #ffd9a0;
  background: rgba(246, 189, 92, 0.14);
  border: 1px solid rgba(246, 189, 92, 0.28);
}
.qs-filters {
  flex: none;
  display: flex;
  gap: 5px;
  margin: 8px 0;
  flex-wrap: wrap;
}
.qs-filter {
  height: 26px;
  padding: 0 10px;
  border-radius: 8px;
  font-size: 12px;
  color: var(--text-dim);
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid transparent;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  transition: background 0.12s ease, color 0.12s ease;
}
.qs-filter:hover {
  background: var(--panel-hover);
  color: var(--text);
}
.qs-filter.active {
  color: #fff;
  background: rgba(124, 140, 255, 0.24);
  border-color: rgba(124, 140, 255, 0.4);
}
.qs-filter i {
  font-style: normal;
  font-size: 10.5px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.qs-filter.active i {
  color: #c8d1ff;
}
.qs-list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding-right: 2px;
}
.qs-empty {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 7px;
  color: var(--muted);
  text-align: center;
  padding: 20px 24px;
  min-height: 160px;
}
.qs-empty.big {
  flex: 1;
  font-size: 12.5px;
}
.qs-empty-ic {
  width: 46px;
  height: 46px;
  border-radius: 14px;
  display: grid;
  place-items: center;
  color: #8fd4ff;
  background: rgba(56, 189, 248, 0.1);
  border: 1px solid rgba(56, 189, 248, 0.2);
  margin-bottom: 2px;
}
.qs-empty-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-dim);
}
.qs-empty-sub {
  font-size: 11.5px;
  line-height: 1.6;
  max-width: 320px;
}

.qs-item {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 8px 8px 8px 9px;
  border-radius: 11px;
  background: rgba(255, 255, 255, 0.035);
  border: 1px solid rgba(255, 255, 255, 0.06);
  cursor: pointer;
  flex: none;
  transition: background 0.12s ease, border-color 0.12s ease;
}
.qs-item:hover {
  background: rgba(255, 255, 255, 0.065);
  border-color: rgba(124, 140, 255, 0.32);
}
.qs-item.unread {
  background: rgba(124, 140, 255, 0.075);
  border-color: rgba(124, 140, 255, 0.22);
}
.qs-item.pinned {
  border-color: rgba(246, 189, 92, 0.28);
}
.qs-item-thumb {
  width: 42px;
  height: 42px;
  border-radius: 10px;
  flex: none;
  display: grid;
  place-items: center;
  overflow: hidden;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid rgba(255, 255, 255, 0.06);
}
.qs-item-thumb.k-link {
  color: #7cb8ff;
  background: rgba(56, 140, 248, 0.12);
}
.qs-item-thumb.k-text {
  color: #b8c0da;
  background: rgba(255, 255, 255, 0.06);
}
.qs-item-thumb.k-image {
  color: #45e0a0;
  background: rgba(69, 224, 160, 0.1);
}
.qs-item-thumb.k-file {
  color: #f6bd5c;
  background: rgba(246, 189, 92, 0.1);
}
.qs-item-thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.qs-item-body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.qs-item-title-row {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
}
.qs-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent);
  flex: none;
  box-shadow: 0 0 6px rgba(124, 140, 255, 0.8);
}
.qs-item-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.qs-item-pin {
  flex: none;
  color: var(--gold);
  display: inline-grid;
  place-items: center;
}
.qs-item-sub {
  font-size: 11.5px;
  color: var(--text-dim);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  user-select: text;
}
.qs-item-sub.url {
  color: #8fb8e8;
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 11px;
}
.qs-item-meta {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 10.5px;
  color: var(--muted);
}
.qs-open-hint {
  margin-left: 4px;
  color: #7fb8dd;
}
.qs-item-actions {
  flex: none;
  display: flex;
  align-items: center;
  gap: 1px;
  opacity: 0;
  transition: opacity 0.12s ease;
}
.qs-item:hover .qs-item-actions,
.qs-item.unread .qs-item-actions {
  opacity: 1;
}
.qs-item-actions .icon-btn {
  width: 25px;
  height: 25px;
  border-radius: 7px;
}
.qs-item-actions .icon-btn.on {
  color: var(--gold);
}
.qs-item-actions .icon-btn.danger:hover {
  color: var(--red);
  background: rgba(255, 128, 128, 0.12);
}
.qs-inbox-foot {
  flex: none;
  padding-top: 7px;
  margin-top: 5px;
  border-top: 1px solid rgba(255, 255, 255, 0.06);
  font-size: 10.5px;
  color: var(--muted);
  text-align: center;
}

/* 图片灯箱 */
.qs-lightbox {
  position: absolute;
  inset: 0;
  z-index: 45;
  display: flex;
  flex-direction: column;
  background: rgba(6, 9, 18, 0.94);
  backdrop-filter: blur(8px);
  border-radius: 0 0 18px 0;
}
.qs-lb-top {
  flex: none;
  height: 46px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 0 10px 0 16px;
  border-bottom: 1px solid var(--border);
  background: rgba(255, 255, 255, 0.03);
}
.qs-lb-info {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}
.qs-lb-info b {
  font-size: 13px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.qs-lb-info span {
  font-size: 11.5px;
  color: var(--muted);
  white-space: nowrap;
}
.qs-lb-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}
.qs-lb-pct {
  min-width: 54px;
  height: 28px;
  padding: 0 8px;
  border-radius: 8px;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color: var(--text-dim);
  background: var(--panel);
  border: 1px solid var(--border);
}
.qs-lb-pct:hover {
  background: var(--panel-hover);
  color: var(--text);
}
.qs-lb-sep {
  width: 1px;
  height: 18px;
  background: var(--border);
  margin: 0 4px;
}
.qs-lb-stage {
  flex: 1;
  min-height: 0;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 14px;
  touch-action: none;
  cursor: zoom-in;
}
.qs-lb-stage.zoomed {
  cursor: grab;
}
.qs-lb-stage.zoomed.dragging {
  cursor: grabbing;
}
.qs-lb-img {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  border-radius: 10px;
  box-shadow: 0 18px 60px rgba(0, 0, 0, 0.55);
  background: #0a0d18;
  user-select: none;
  transform-origin: center center;
  transition: transform 0.06s linear;
  will-change: transform;
  pointer-events: none;
}
.qs-lb-stage.dragging .qs-lb-img {
  transition: none;
}
.qs-lb-foot {
  flex: none;
  height: 30px;
  display: grid;
  place-items: center;
  font-size: 11px;
  color: var(--muted);
  border-top: 1px solid var(--border);
}
</style>