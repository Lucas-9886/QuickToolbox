// QuickToolbox Relay — 单文件 Cloudflare Worker（+ R2）远程中转站
//
// 部署（无需 Wrangler）：
//   1. 在 Cloudflare 控制台创建一个 R2 存储桶（例如 quicktoolbox-relay）
//   2. 新建 Worker，把本文件全部内容粘贴进去，部署
//   3. Worker → 设置 → 绑定：R2 存储桶，变量名填 BUCKET，选择上面的桶
//   4. （强烈建议）添加环境变量/Secret：RELAY_KEY = 任意长随机密钥（电脑端填同一个）
//   5. 可选：添加 Cron 触发器（如 17 * * * *）自动清理过期房间
//
// 安全模型：
//   - 电脑端创建房间需携带 RELAY_KEY（若配置）；上传链接只包含一次性 roomId + uploadToken（放在 # 片段）
//   - 电脑端持有 adminToken 才能列出 / 下载 / 删除；R2 中只存 token 的 SHA-256
//   - 房间默认 24 小时（最长 48 小时）过期，过期自动拒绝访问并惰性清理
//   - 单文件上限 50 MB，文本上限 256 KB，每房间最多 60 条
//   - 本服务只做加密传输通道内的临时存储转发：请通过 HTTPS（*.workers.dev 或自定义域名）访问

const MAX_FILE_BYTES = 50 * 1024 * 1024;
const MAX_TEXT_BYTES = 256 * 1024;
const MAX_ITEMS_PER_ROOM = 60;
const DEFAULT_TTL_HOURS = 24;
const MAX_TTL_HOURS = 48;
const ROOM_RE = /^[a-f0-9]{24,40}$/;
const ITEM_RE = /^[a-f0-9]{16,32}$/;

const RELAY_HTML = `<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="theme-color" content="#080b17">
<title>QuickToolbox 远程快传</title>
<style>
:root { color-scheme: dark; --bg:#080b17; --text:#eef2ff; --muted:#8e9ab8; --line:rgba(255,255,255,.12); --card:rgba(255,255,255,.06); --accent:#7c8cff; --cyan:#38bdf8; }
* { box-sizing: border-box; -webkit-tap-highlight-color: transparent; }
html, body { margin: 0; padding: 0; min-height: 100%; }
body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei UI", sans-serif; color: var(--text); background:
  radial-gradient(60% 45% at 15% 0%, rgba(56,189,248,.20), transparent 65%),
  radial-gradient(55% 45% at 90% 10%, rgba(168,85,247,.22), transparent 65%),
  radial-gradient(50% 40% at 50% 100%, rgba(99,102,241,.16), transparent 70%), var(--bg);
  padding: calc(16px + env(safe-area-inset-top)) 14px calc(24px + env(safe-area-inset-bottom)); }
.wrap { max-width: 520px; margin: 0 auto; }
.head { display: flex; align-items: center; gap: 10px; margin: 4px 2px 14px; }
.logo { width: 32px; height: 32px; border-radius: 10px; background: linear-gradient(145deg, #38bdf8, #7c8cff 55%, #c084fc); box-shadow: 0 8px 22px rgba(124,140,255,.38); flex: none; display:grid; place-items:center; color:#fff; font-weight:800; font-size:14px; }
.title { font-size: 16px; font-weight: 700; letter-spacing: .2px; }
.sub { font-size: 11.5px; color: var(--muted); margin-top: 2px; }
.pill { margin-left: auto; font-size: 11px; color: #bfe3ff; background: rgba(56,189,248,.12); border: 1px solid rgba(56,189,248,.28); padding: 5px 9px; border-radius: 999px; white-space: nowrap; }
.pill.bad { color: #ffc5cc; background: rgba(255,92,108,.12); border-color: rgba(255,92,108,.34); }
.card { background: var(--card); border: 1px solid var(--line); border-radius: 16px; padding: 13px; margin-bottom: 11px; box-shadow: inset 0 1px 0 rgba(255,255,255,.07), 0 12px 32px rgba(0,0,0,.25); backdrop-filter: blur(14px); }
.label { font-size: 12px; font-weight: 650; color: #cfd7f2; margin-bottom: 8px; display: flex; align-items: center; gap: 6px; }
.label i { width: 6px; height: 6px; border-radius: 50%; background: linear-gradient(135deg,#38bdf8,#7c8cff); display: inline-block; }
textarea { width: 100%; min-height: 96px; resize: vertical; border: 1px solid var(--line); border-radius: 12px; background: rgba(6,9,20,.55); color: var(--text); padding: 10px 11px; font: inherit; font-size: 14px; line-height: 1.5; outline: none; }
textarea:focus { border-color: rgba(124,140,255,.65); box-shadow: 0 0 0 3px rgba(124,140,255,.14); }
.row { display: flex; align-items: center; gap: 9px; margin-top: 9px; }
.hint { font-size: 11px; color: var(--muted); flex: 1; line-height: 1.4; }
.btn { border: 0; border-radius: 11px; padding: 9px 15px; font: inherit; font-size: 13px; font-weight: 650; color: #fff; background: linear-gradient(135deg, #38bdf8, #7c8cff); box-shadow: 0 8px 20px rgba(80,120,255,.28); cursor: pointer; flex: none; }
.btn:disabled { opacity: .45; cursor: default; }
.btn.ghost { background: rgba(255,255,255,.08); border: 1px solid var(--line); box-shadow: none; color: #dbe3fb; }
.file-input { display: none; }
.file-row { display: flex; align-items: center; gap: 9px; padding: 8px 0; border-top: 1px solid rgba(255,255,255,.07); }
.file-row:first-child { border-top: 0; }
.file-ic { width: 32px; height: 32px; border-radius: 9px; background: rgba(124,140,255,.18); color:#c7d2fe; display:grid; place-items:center; font-size: 12px; font-weight:700; flex:none; }
.file-main { flex: 1; min-width: 0; }
.file-name { font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.file-meta { font-size: 10.5px; color: var(--muted); margin-top: 3px; display: flex; justify-content: space-between; gap: 8px; }
.bar { height: 4px; border-radius: 999px; background: rgba(255,255,255,.09); overflow: hidden; margin-top: 5px; }
.bar b { display: block; height: 100%; width: 0; border-radius: 999px; background: linear-gradient(90deg,#38bdf8,#7c8cff); transition: width .15s linear; }
.file-state { font-size: 11px; color: #9fb8ff; flex: none; }
.file-state.ok { color: #7ee2b8; }
.file-state.err { color: #ff9aa6; }
.notice { display: none; margin: 0 2px 10px; padding: 8px 11px; border-radius: 10px; font-size: 12px; line-height: 1.45; background: rgba(255,92,108,.12); border: 1px solid rgba(255,92,108,.3); color: #ffccd2; }
.recent { display: none; }
.recent-row { display: flex; gap: 8px; padding: 7px 0; border-top: 1px solid rgba(255,255,255,.06); font-size: 12px; color: #dbe3fb; }
.recent-row:first-child { border-top: 0; }
.recent-kind { color: #8fb8ff; flex: none; }
.recent-text { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.foot { text-align: center; font-size: 10.5px; color: #5e6a88; margin-top: 14px; line-height: 1.6; }
</style>
</head>
<body>
<div class="wrap">
  <div class="head">
    <div class="logo">QT</div>
    <div>
      <div class="title">QuickToolbox 远程快传</div>
      <div class="sub">在手机上发送，电脑端自动收件</div>
    </div>
    <div id="roomStatus" class="pill">连接中…</div>
  </div>
  <div id="notice" class="notice"></div>

  <div class="card">
    <div class="label"><i></i>发送链接或文字</div>
    <textarea id="msgInput" placeholder="粘贴网页链接，或输入想发到电脑的文字…"></textarea>
    <div class="row">
      <div class="hint">整段是 http(s) 网址时会自动识别为链接</div>
      <button id="sendBtn" class="btn">发送</button>
    </div>
  </div>

  <div class="card">
    <div class="label"><i></i>发送图片或文件</div>
    <input id="fileInput" class="file-input" type="file" multiple>
    <div class="row" style="margin-top:0">
      <div class="hint">支持相册图片与任意文件，单个不超过 50 MB</div>
      <button id="pickBtn" class="btn ghost">选择文件</button>
    </div>
    <div id="fileList"></div>
  </div>

  <div id="recentCard" class="card recent">
    <div class="label"><i></i>本次已发送</div>
    <div id="recentList"></div>
  </div>
  <div class="foot">传输经过中转站临时存储，电脑端收件后即删除<br>请勿转发本页面链接给他人</div>
</div>
<script>
(function () {
  var path = location.pathname.split('/').filter(Boolean);
  var roomId = path[path.length - 1] || '';
  var token = String(location.hash || '').replace(/^#/, '');
  var statusEl = document.getElementById('roomStatus');
  var noticeEl = document.getElementById('notice');
  var inputEl = document.getElementById('msgInput');
  var sendBtn = document.getElementById('sendBtn');
  var pickBtn = document.getElementById('pickBtn');
  var fileInput = document.getElementById('fileInput');
  var fileList = document.getElementById('fileList');
  var recentCard = document.getElementById('recentCard');
  var recentList = document.getElementById('recentList');
  var roomOk = false;

  function showNotice(msg) {
    noticeEl.textContent = msg || '';
    noticeEl.style.display = msg ? 'block' : 'none';
  }
  function fmtSize(n) {
    if (n >= 1048576) return (n / 1048576).toFixed(1) + ' MB';
    if (n >= 1024) return Math.round(n / 1024) + ' KB';
    return n + ' B';
  }
  function api(path, opts) {
    opts = opts || {};
    var headers = Object.assign({}, opts.headers || {}, { 'X-Upload-Token': token });
    return fetch(path, Object.assign({}, opts, { headers: headers })).then(function (res) {
      return res.text().then(function (t) {
        var data = null;
        try { data = t ? JSON.parse(t) : null; } catch (e) { data = null; }
        if (!res.ok) {
          var msg = data && data.error && data.error.message ? data.error.message : ('请求失败（' + res.status + '）');
          throw new Error(msg);
        }
        return data;
      });
    });
  }
  function loadStatus() {
    if (!roomId) { statusEl.textContent = '链接无效'; statusEl.className = 'pill bad'; return; }
    fetch('/api/v1/rooms/' + encodeURIComponent(roomId)).then(function (res) {
      return res.json().then(function (d) { return { ok: res.ok, status: res.status, data: d }; });
    }).then(function (r) {
      if (!r.ok) {
        roomOk = false;
        statusEl.textContent = r.status === 410 ? '已过期' : '房间不存在';
        statusEl.className = 'pill bad';
        showNotice(r.data && r.data.error ? r.data.error.message : '房间已失效，请在电脑端重新生成二维码');
        return;
      }
      roomOk = true;
      var left = Math.max(0, r.data.expiresAt - Date.now());
      var hours = Math.floor(left / 3600000);
      var mins = Math.floor((left % 3600000) / 60000);
      statusEl.textContent = hours > 0 ? ('有效 · 剩 ' + hours + ' 小时') : ('有效 · 剩 ' + mins + ' 分钟');
      statusEl.className = 'pill';
      if (!token) {
        roomOk = false;
        showNotice('上传凭证缺失：请重新扫描电脑端二维码');
      }
    }).catch(function () {
      statusEl.textContent = '中转站离线';
      statusEl.className = 'pill bad';
    });
  }
  function addRecent(kind, text) {
    recentCard.style.display = 'block';
    var row = document.createElement('div');
    row.className = 'recent-row';
    var k = document.createElement('span');
    k.className = 'recent-kind';
    k.textContent = kind === 'file' ? '文件' : kind === 'image' ? '图片' : kind === 'link' ? '链接' : '文字';
    var t = document.createElement('span');
    t.className = 'recent-text';
    t.textContent = text;
    row.appendChild(k); row.appendChild(t);
    recentList.insertBefore(row, recentList.firstChild);
  }
  function sendMessage() {
    var text = inputEl.value.trim();
    if (!text) { showNotice('请输入链接或文字'); return; }
    if (!roomOk) { showNotice('当前房间不可用，请重新扫码'); return; }
    var isLink = /^https?:\\/\\/\\S+$/i.test(text);
    var payload = {
      kind: isLink ? 'link' : 'text',
      text: text,
      url: isLink ? text : '',
      title: isLink ? text.slice(0, 120) : text.split('\\n')[0].slice(0, 80)
    };
    sendBtn.disabled = true;
    showNotice('');
    api('/api/v1/rooms/' + encodeURIComponent(roomId) + '/items', {
      method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload)
    }).then(function () {
      addRecent(payload.kind, payload.title || text);
      inputEl.value = '';
    }).catch(function (e) { showNotice(e.message || '发送失败'); })
    .finally(function () { sendBtn.disabled = false; });
  }
  function uploadOne(file) {
    var row = document.createElement('div');
    row.className = 'file-row';
    var ic = document.createElement('div'); ic.className = 'file-ic'; ic.textContent = '↑';
    var main = document.createElement('div'); main.className = 'file-main';
    var name = document.createElement('div'); name.className = 'file-name'; name.textContent = file.name;
    var meta = document.createElement('div'); meta.className = 'file-meta';
    var size = document.createElement('span'); size.textContent = fmtSize(file.size);
    var state = document.createElement('span'); state.className = 'file-state'; state.textContent = '等待…';
    meta.appendChild(size); meta.appendChild(state);
    var bar = document.createElement('div'); bar.className = 'bar'; var fill = document.createElement('b'); bar.appendChild(fill);
    main.appendChild(name); main.appendChild(meta); main.appendChild(bar);
    row.appendChild(ic); row.appendChild(main); row.appendChild(state);
    fileList.insertBefore(row, fileList.firstChild);
    if (file.size > 50 * 1024 * 1024) {
      state.textContent = '超过 50 MB'; state.className = 'file-state err';
      return Promise.resolve();
    }
    state.textContent = '0%';
    return new Promise(function (resolve) {
      var xhr = new XMLHttpRequest();
      var kind = (file.type || '').indexOf('image/') === 0 ? 'image' : 'file';
      var url = '/api/v1/rooms/' + encodeURIComponent(roomId) + '/files?name=' + encodeURIComponent(file.name) + '&kind=' + kind;
      xhr.open('POST', url, true);
      xhr.setRequestHeader('X-Upload-Token', token);
      xhr.setRequestHeader('Content-Type', file.type || 'application/octet-stream');
      xhr.upload.onprogress = function (ev) {
        if (ev.lengthComputable) {
          var p = Math.round((ev.loaded / ev.total) * 100);
          fill.style.width = p + '%';
          state.textContent = p + '%';
        }
      };
      xhr.onload = function () {
        if (xhr.status >= 200 && xhr.status < 300) {
          fill.style.width = '100%';
          state.textContent = '已送达'; state.className = 'file-state ok';
          addRecent(kind, file.name);
        } else {
          var msg = '上传失败';
          try { var d = JSON.parse(xhr.responseText); if (d.error && d.error.message) msg = d.error.message; } catch (e) {}
          state.textContent = msg; state.className = 'file-state err';
        }
        resolve();
      };
      xhr.onerror = function () {
        state.textContent = '网络错误'; state.className = 'file-state err';
        resolve();
      };
      xhr.send(file);
    });
  }
  function uploadFiles(files) {
    if (!roomOk) { showNotice('当前房间不可用，请重新扫码'); return; }
    showNotice('');
    var chain = Promise.resolve();
    for (var i = 0; i < files.length; i++) {
      (function (f) { chain = chain.then(function () { return uploadOne(f); }); })(files[i]);
    }
    chain.then(function () { fileInput.value = ''; });
  }
  sendBtn.addEventListener('click', sendMessage);
  inputEl.addEventListener('keydown', function (e) { if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') sendMessage(); });
  pickBtn.addEventListener('click', function () { fileInput.click(); });
  fileInput.addEventListener('change', function () { uploadFiles(fileInput.files); });
  loadStatus();
  setInterval(loadStatus, 60000);
})();
</script>
</body>
</html>`;

const enc = new TextEncoder();

function json(data, status = 200, extraHeaders = {}) {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      'content-type': 'application/json; charset=utf-8',
      'cache-control': 'no-store',
      'x-content-type-options': 'nosniff',
      ...extraHeaders,
    },
  });
}

function err(status, code, message) {
  return json({ error: { code, message } }, status);
}

function html(body, status = 200) {
  return new Response(body, {
    status,
    headers: {
      'content-type': 'text/html; charset=utf-8',
      'cache-control': 'no-store',
      'x-content-type-options': 'nosniff',
      'x-frame-options': 'DENY',
    },
  });
}

function randomHex(bytes = 24) {
  const arr = new Uint8Array(bytes);
  crypto.getRandomValues(arr);
  let out = '';
  for (const b of arr) out += b.toString(16).padStart(2, '0');
  return out;
}

async function sha256Hex(text) {
  const digest = await crypto.subtle.digest('SHA-256', enc.encode(text));
  let out = '';
  for (const b of new Uint8Array(digest)) out += b.toString(16).padStart(2, '0');
  return out;
}

function timingSafeEqual(a, b) {
  if (typeof a !== 'string' || typeof b !== 'string' || a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
}

function sanitizeFileName(raw) {
  const base = String(raw || '').split(/[\\/]/).pop().trim().replace(/^\.+|\.+$/g, '');
  const cleaned = base.replace(/[\u0000-\u001f<>:"|?*]/g, '').trim();
  return (cleaned || 'file').slice(0, 180);
}

function inferMime(name) {
  const lower = String(name || '').toLowerCase();
  const map = {
    png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp',
    bmp: 'image/bmp', svg: 'image/svg+xml', pdf: 'application/pdf', txt: 'text/plain; charset=utf-8',
    md: 'text/markdown; charset=utf-8', json: 'application/json', zip: 'application/zip',
    mp4: 'video/mp4', mov: 'video/quicktime', mp3: 'audio/mpeg', doc: 'application/msword',
    docx: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    xls: 'application/vnd.ms-excel', xlsx: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    ppt: 'application/vnd.ms-powerpoint', pptx: 'application/vnd.openxmlformats-officedocument.presentationml.presentation',
  };
  const ext = lower.includes('.') ? lower.split('.').pop() : '';
  return map[ext] || 'application/octet-stream';
}

function isImageName(name, hintKind, mime) {
  const lower = String(name || '').toLowerCase();
  const ext = lower.includes('.') ? lower.split('.').pop() : '';
  if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp'].includes(ext)) return true;
  if (hintKind === 'image' && !ext) return true;
  return String(mime || '').toLowerCase().startsWith('image/') && ext !== 'svg' && hintKind !== 'file';
}

function roomPrefix(roomId) { return `rooms/${roomId}/`; }
function roomKey(roomId) { return `rooms/${roomId}/room.json`; }
function itemsPrefix(roomId) { return `rooms/${roomId}/items/`; }
function itemKey(roomId, itemId) { return `rooms/${roomId}/items/${itemId}.json`; }
function blobKey(roomId, itemId) { return `rooms/${roomId}/blobs/${itemId}`; }

async function readRoom(env, roomId) {
  if (!ROOM_RE.test(roomId)) return null;
  const obj = await env.BUCKET.get(roomKey(roomId));
  if (!obj) return null;
  try { return await obj.json(); } catch { return null; }
}

async function deleteRoomObjects(env, roomId) {
  const prefix = roomPrefix(roomId);
  let cursor;
  const keys = [];
  do {
    const res = await env.BUCKET.list({ prefix, cursor });
    for (const obj of res.objects || []) keys.push(obj.key);
    cursor = res.truncated ? res.cursor : undefined;
  } while (cursor);
  if (keys.length) await env.BUCKET.delete(keys);
}

async function cleanupExpired(env) {
  const now = Date.now();
  const toDelete = [];
  let cursor;
  do {
    const res = await env.BUCKET.list({ prefix: 'rooms/', cursor });
    for (const obj of res.objects || []) {
      if (!obj.key.endsWith('/room.json')) continue;
      const roomId = obj.key.split('/')[1];
      if (!ROOM_RE.test(roomId)) { toDelete.push(obj.key); continue; }
      const roomObj = await env.BUCKET.get(obj.key);
      let room = null;
      try { room = roomObj ? await roomObj.json() : null; } catch {}
      if (!room || !room.expiresAt || room.expiresAt <= now) toDelete.push(roomId);
    }
    cursor = res.truncated ? res.cursor : undefined;
  } while (cursor);
  for (const roomId of new Set(toDelete)) {
    if (ROOM_RE.test(roomId)) await deleteRoomObjects(env, roomId);
    else await env.BUCKET.delete(roomId);
  }
  return toDelete.length;
}

async function requireRoom(env, roomId) {
  const room = await readRoom(env, roomId);
  if (!room) return { error: err(404, 'ROOM_NOT_FOUND', '中转房间不存在，请在电脑端重新生成二维码') };
  if (room.expiresAt <= Date.now()) {
    await deleteRoomObjects(env, roomId).catch(() => {});
    return { error: err(410, 'ROOM_EXPIRED', '中转房间已过期，请在电脑端重新生成二维码') };
  }
  return { room };
}

async function checkToken(provided, expectedHash) {
  if (!provided || !expectedHash) return false;
  return timingSafeEqual(await sha256Hex(String(provided)), String(expectedHash));
}

function headerToken(req, name) {
  return req.headers.get(name) || '';
}

async function checkRelayKey(req, env) {
  const key = env.RELAY_KEY || '';
  if (!key) return true;
  const auth = req.headers.get('authorization') || '';
  const provided = auth.replace(/^Bearer\s+/i, '').trim();
  return timingSafeEqual(provided, key);
}

async function listItems(env, roomId) {
  const res = await env.BUCKET.list({ prefix: itemsPrefix(roomId) });
  const items = [];
  for (const obj of res.objects || []) {
    if (!obj.key.endsWith('.json')) continue;
    const o = await env.BUCKET.get(obj.key);
    if (!o) continue;
    try {
      const it = await o.json();
      if (it && it.id) items.push(it);
    } catch {}
  }
  items.sort((a, b) => (a.createdAt || 0) - (b.createdAt || 0));
  return items;
}

function publicItem(it) {
  return {
    id: it.id, kind: it.kind, title: it.title || '', text: it.text || '', url: it.url || '',
    fileName: it.fileName || '', mime: it.mime || '', size: it.size || 0, createdAt: it.createdAt || 0,
    hasBlob: !!it.hasBlob,
  };
}

async function createRoom(req, env) {
  if (!(await checkRelayKey(req, env))) {
    return err(401, 'RELAY_AUTH_REQUIRED', '中转站访问密钥错误（请检查电脑端的中转站密钥）');
  }
  let body = {};
  try { body = await req.json(); } catch {}
  const ttlRaw = Number(body && body.ttlHours);
  const ttlHours = Math.min(MAX_TTL_HOURS, Math.max(1, Number.isFinite(ttlRaw) ? ttlRaw : DEFAULT_TTL_HOURS));
  const now = Date.now();
  const roomId = randomHex(16);
  const uploadToken = randomHex(32);
  const adminToken = randomHex(32);
  const room = {
    roomId,
    uploadHash: await sha256Hex(uploadToken),
    adminHash: await sha256Hex(adminToken),
    createdAt: now,
    expiresAt: now + Math.round(ttlHours * 3600 * 1000),
  };
  await env.BUCKET.put(roomKey(roomId), JSON.stringify(room), { httpMetadata: { contentType: 'application/json' } });
  return json({ roomId, uploadToken, adminToken, expiresAt: room.expiresAt, uploadPath: `/r/${roomId}` });
}

async function postTextItem(req, env, roomId) {
  const { room, error } = await requireRoom(env, roomId);
  if (error) return error;
  if (!(await checkToken(headerToken(req, 'x-upload-token'), room.uploadHash))) {
    return err(401, 'UPLOAD_TOKEN_INVALID', '上传凭证无效，请重新扫描电脑端二维码');
  }
  let body;
  try { body = await req.json(); } catch { return err(400, 'BAD_JSON', '请求格式错误'); }
  const kind = body && body.kind === 'link' ? 'link' : 'text';
  const text = String((body && body.text) || '').trim();
  const url = String((body && body.url) || '').trim();
  if (new TextEncoder().encode(text).length > MAX_TEXT_BYTES) return err(413, 'TEXT_TOO_LARGE', '文本内容过大（上限 256 KB）');
  if (!text && !url) return err(400, 'EMPTY_CONTENT', '内容不能为空');
  if (kind === 'link') {
    if (!/^https?:\/\/\S+$/i.test(url)) return err(400, 'INVALID_URL', '链接格式不正确（仅支持 http / https）');
    if (url.length > 4096) return err(400, 'URL_TOO_LONG', '链接过长');
  }
  const existing = await listItems(env, roomId);
  if (existing.length >= MAX_ITEMS_PER_ROOM) return err(429, 'ROOM_FULL', '房间待收条目已达上限，请先在电脑端收件或刷新二维码');
  let title = String((body && body.title) || '').trim().slice(0, 240);
  if (!title) title = kind === 'link' ? url.slice(0, 120) : text.split('\n')[0].slice(0, 80);
  const now = Date.now();
  const item = {
    id: randomHex(12),
    kind,
    title,
    text: text || url,
    url: kind === 'link' ? url : '',
    fileName: '',
    mime: '',
    size: new TextEncoder().encode(text || url).length,
    createdAt: now,
    hasBlob: false,
  };
  await env.BUCKET.put(itemKey(roomId, item.id), JSON.stringify(item), { httpMetadata: { contentType: 'application/json' } });
  return json({ ok: true, item: publicItem(item) });
}

async function postFileItem(req, env, roomId, url) {
  const { room, error } = await requireRoom(env, roomId);
  if (error) return error;
  if (!(await checkToken(headerToken(req, 'x-upload-token'), room.uploadHash))) {
    return err(401, 'UPLOAD_TOKEN_INVALID', '上传凭证无效，请重新扫描电脑端二维码');
  }
  const rawName = sanitizeFileName(url.searchParams.get('name') || 'file');
  const hintKind = url.searchParams.get('kind') || '';
  const declaredMime = (req.headers.get('content-type') || '').split(';')[0].trim();
  const mime = declaredMime && declaredMime !== 'application/octet-stream' ? declaredMime : inferMime(rawName);
  const kind = isImageName(rawName, hintKind, mime) ? 'image' : 'file';
  const lenHeader = req.headers.get('content-length');
  if (lenHeader && Number(lenHeader) > MAX_FILE_BYTES) {
    return err(413, 'FILE_TOO_LARGE', '文件超过 50 MB 上限');
  }
  const existing = await listItems(env, roomId);
  if (existing.length >= MAX_ITEMS_PER_ROOM) return err(429, 'ROOM_FULL', '房间待收条目已达上限，请先在电脑端收件或刷新二维码');
  if (!req.body) return err(400, 'EMPTY_BODY', '文件内容为空');

  const itemId = randomHex(12);
  let total = 0;
  let tooLarge = false;
  const limiter = new TransformStream({
    transform(chunk, controller) {
      total += chunk.byteLength || 0;
      if (total > MAX_FILE_BYTES) {
        tooLarge = true;
        controller.error(new Error('FILE_TOO_LARGE'));
        return;
      }
      controller.enqueue(chunk);
    },
  });
  try {
    await env.BUCKET.put(blobKey(roomId, itemId), req.body.pipeThrough(limiter), {
      httpMetadata: { contentType: mime },
    });
  } catch (e) {
    await env.BUCKET.delete(blobKey(roomId, itemId)).catch(() => {});
    if (tooLarge) return err(413, 'FILE_TOO_LARGE', '文件超过 50 MB 上限');
    return err(400, 'UPLOAD_FAILED', '上传中断或失败');
  }
  if (total <= 0) {
    await env.BUCKET.delete(blobKey(roomId, itemId)).catch(() => {});
    return err(400, 'EMPTY_BODY', '文件内容为空');
  }
  const item = {
    id: itemId,
    kind,
    title: rawName,
    text: '',
    url: '',
    fileName: rawName,
    mime,
    size: total,
    createdAt: Date.now(),
    hasBlob: true,
  };
  try {
    await env.BUCKET.put(itemKey(roomId, itemId), JSON.stringify(item), { httpMetadata: { contentType: 'application/json' } });
  } catch (e) {
    await env.BUCKET.delete(blobKey(roomId, itemId)).catch(() => {});
    return err(500, 'STORE_FAILED', '保存条目失败');
  }
  return json({ ok: true, item: publicItem(item) });
}

async function route(request, env) {
  const url = new URL(request.url);
  const method = request.method.toUpperCase();
  const path = url.pathname;

  if (method === 'GET' && (path === '/' || path === '/health')) {
    const hasKey = !!(env.RELAY_KEY && String(env.RELAY_KEY).trim());
    return json({ ok: true, service: 'quicktoolbox-relay', version: 1, configured: hasKey });
  }

  const roomMatch = /^\/r\/([a-f0-9]{24,40})\/?$/.exec(path);
  if (method === 'GET' && roomMatch) {
    return html(RELAY_HTML);
  }

  if (method === 'POST' && path === '/api/v1/rooms') {
    return createRoom(request, env);
  }

  const statusMatch = /^\/api\/v1\/rooms\/([a-f0-9]{24,40})$/.exec(path);
  if (statusMatch) {
    const roomId = statusMatch[1];
    if (method === 'GET') {
      const { room, error } = await requireRoom(env, roomId);
      if (error) return error;
      return json({ exists: true, expiresAt: room.expiresAt });
    }
    if (method === 'DELETE') {
      const { room, error } = await requireRoom(env, roomId);
      if (error) return error;
      if (!(await checkToken(headerToken(request, 'x-admin-token'), room.adminHash))) {
        return err(401, 'ADMIN_TOKEN_INVALID', '管理凭证无效');
      }
      await deleteRoomObjects(env, roomId);
      return json({ ok: true });
    }
  }

  const itemsMatch = /^\/api\/v1\/rooms\/([a-f0-9]{24,40})\/items$/.exec(path);
  if (itemsMatch) {
    const roomId = itemsMatch[1];
    if (method === 'POST') return postTextItem(request, env, roomId);
    if (method === 'GET') {
      const { room, error } = await requireRoom(env, roomId);
      if (error) return error;
      if (!(await checkToken(headerToken(request, 'x-admin-token'), room.adminHash))) {
        return err(401, 'ADMIN_TOKEN_INVALID', '管理凭证无效');
      }
      const items = await listItems(env, roomId);
      return json({ items: items.map(publicItem) });
    }
  }

  const filesMatch = /^\/api\/v1\/rooms\/([a-f0-9]{24,40})\/files$/.exec(path);
  if (method === 'POST' && filesMatch) {
    return postFileItem(request, env, filesMatch[1], url);
  }

  const blobMatch = /^\/api\/v1\/rooms\/([a-f0-9]{24,40})\/items\/([a-f0-9]{16,32})\/blob$/.exec(path);
  if (method === 'GET' && blobMatch && ITEM_RE.test(blobMatch[2])) {
    const [, roomId, itemId] = blobMatch;
    const { room, error } = await requireRoom(env, roomId);
    if (error) return error;
    if (!(await checkToken(headerToken(request, 'x-admin-token'), room.adminHash))) {
      return err(401, 'ADMIN_TOKEN_INVALID', '管理凭证无效');
    }
    const metaObj = await env.BUCKET.get(itemKey(roomId, itemId));
    if (!metaObj) return err(404, 'ITEM_NOT_FOUND', '条目不存在');
    let meta = null;
    try { meta = await metaObj.json(); } catch {}
    const blob = await env.BUCKET.get(blobKey(roomId, itemId));
    if (!blob) return err(404, 'BLOB_NOT_FOUND', '文件不存在');
    const headers = new Headers({
      'content-type': (meta && meta.mime) || 'application/octet-stream',
      'content-length': String(blob.size),
      'cache-control': 'no-store',
      'x-content-type-options': 'nosniff',
      'content-disposition': 'attachment',
    });
    return new Response(blob.body, { status: 200, headers });
  }

  const itemMatch = /^\/api\/v1\/rooms\/([a-f0-9]{24,40})\/items\/([a-f0-9]{16,32})$/.exec(path);
  if (method === 'DELETE' && itemMatch && ITEM_RE.test(itemMatch[2])) {
    const [, roomId, itemId] = itemMatch;
    const { room, error } = await requireRoom(env, roomId);
    if (error) return error;
    if (!(await checkToken(headerToken(request, 'x-admin-token'), room.adminHash))) {
      return err(401, 'ADMIN_TOKEN_INVALID', '管理凭证无效');
    }
    await env.BUCKET.delete([itemKey(roomId, itemId), blobKey(roomId, itemId)]);
    return json({ ok: true });
  }

  return err(404, 'NOT_FOUND', '接口不存在');
}

export default {
  async fetch(request, env) {
    try {
      if (!env || !env.BUCKET) return err(500, 'NO_BUCKET', 'Worker 未绑定 R2 存储桶（变量名需为 BUCKET）');
      return await route(request, env);
    } catch (e) {
      return err(500, 'INTERNAL_ERROR', String((e && e.message) || e));
    }
  },
  async scheduled(event, env, ctx) {
    ctx.waitUntil(cleanupExpired(env).catch(() => {}));
  },
};

export { RELAY_HTML };