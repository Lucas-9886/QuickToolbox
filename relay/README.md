# QuickToolbox Relay（远程中转站）

手机不在同一个 Wi-Fi（例如用 4G / 5G 移动网络）时，QuickToolbox 的**远程中转**模式会让手机先把链接、文字、图片或文件上传到中转站，电脑端轮询下载到本地收件箱，并在收件后立即删除中转站副本。默认的局域网直连模式不受影响，继续完全离线、不经过任何服务器。

本目录提供一个**单文件 Cloudflare Worker + R2** 参考实现，按用量在 Cloudflare 免费额度内通常为 $0：

- `cloudflare-worker.mjs`：Worker 本体，内嵌手机端上传网页（单文件、无外部资源、Aurora Glass 风格），可直接粘贴到 Cloudflare Dashboard 部署，无需 Wrangler。
- `dev-server.mjs`：本地 / 自托管调试服务器（内存 R2 模拟），与 Worker 使用同一套 API。

## 1. 部署到 Cloudflare（推荐，约 5 分钟）

1. 登录 [Cloudflare Dashboard](https://dash.cloudflare.com/) → **Storage & Databases → R2**，新建一个存储桶（例如 `quicktoolbox-relay`）。R2 免费额度包含每月 10 GB 存储与不计出站流量的读取。
2. 进入 **Compute (Workers) → Create → Create Worker**，名称例如 `qt-relay`，创建后点 **Edit code**，把 `relay/cloudflare-worker.mjs` 的全部内容粘贴覆盖并 **Deploy**。
3. 在 Worker 的 **Settings → Bindings → Add → R2 bucket** 添加绑定：
   - **Variable name** 必须是 `BUCKET`
   - **R2 bucket** 选择第 1 步创建的桶
4. （强烈建议）在 **Settings → Variables and Secrets** 添加加密 Secret：
   - 名称：`RELAY_KEY`
   - 值：自定义一串足够长的随机密钥（例如 `openssl rand -hex 24`）
   - 电脑端在 QuickToolbox 的「远程中转」配置里填同一个访问密钥即可。
5. （可选）在 **Settings → Trigger Events → Cron Triggers** 添加 `0 * * * *`（每小时）：Worker 的 `scheduled` 回调会清理过期房间。不配置也不会泄露数据——过期房间在访问时会返回 `410` 并被清理，且 QuickToolbox 停止快传时也会主动删除房间。

> 中国大陆网络访问 `*.workers.dev` 可能不稳定。建议在 Worker 的 **Settings → Domains & Routes → Add → Custom Domain** 绑定你自己的域名（需已托管在 Cloudflare），再把 QuickToolbox 里的中转站地址写成 `https://你的域名`。公网中转站请使用 HTTPS。

部署完成后，可在浏览器打开 `https://<你的中转站>/health`，看到 `{"ok":true,"service":"quicktoolbox-relay",...}` 即部署成功。

## 2. 在 QuickToolbox 里使用

1. 打开 **快传** 插件并开启快传服务（局域网直连服务仍需运行，作为本机收件与收件箱宿主）。
2. 左侧卡片顶部切到 **远程中转**，填入中转站地址（如 `https://qt-relay.example.com`）和访问密钥（如果 Worker 配置了 `RELAY_KEY`），保存。
3. 自动生成 24 小时有效的远程收件二维码；手机在移动网络 / 任意外网扫码即可打开上传页，发送链接、文字、图片或文件。
4. 电脑端约每 1.2 秒轮询一次：文本 / 链接直接写入收件箱；文件 / 图片以 `.part` 流式下载、校验大小后转正并进入收件箱，随后删除中转站上的条目与 blob。
5. 点击 **刷新二维码** 会创建新房间并删除旧房间；点击 **停用** 会立即删除远端房间；停止快传服务也会清理所有远端房间。

## 3. 本地调试 / 自托管

无需 Cloudflare 账号即可本地验证完整链路：

```powershell
node relay/dev-server.mjs --port 17999 --key my-secret
```

然后在 QuickToolbox → 快传 → 远程中转 中填写：

- 中转站地址：`http://127.0.0.1:17999`
- 访问密钥：`my-secret`

`dev-server.mjs` 仅把所有数据放在内存 `Map` 中，进程退出即清空，适合本机调试或可信内网临时自托管。若需要公网自托管，请把它放在 HTTPS 反向代理（Caddy / Nginx）之后，替换持久化存储（或直接使用上面的 Cloudflare Worker + R2），不要直接暴露明文 HTTP 到公网。

## 4. 协议与安全模型

| 项目 | 说明 |
| --- | --- |
| 创建房间 | `POST /api/v1/rooms`，若 Worker 配置了 `RELAY_KEY` 需带 `Authorization: Bearer <RELAY_KEY>`；返回 `roomId`、`uploadToken`、`adminToken`、`expiresAt` |
| 手机上传页 | `GET /r/{roomId}`（上传凭证放在链接 `#` 片段 `#<uploadToken>`，不会发到服务器日志的查询串里） |
| 手机上传 | `POST /api/v1/rooms/{roomId}/items`（链接 / 文字，`X-Upload-Token`）与 `POST /api/v1/rooms/{roomId}/files?name=&kind=`（流式二进制，`X-Upload-Token`） |
| 电脑轮询 | `GET /api/v1/rooms/{roomId}/items`（`X-Admin-Token`），`GET .../items/{itemId}/blob` 流式下载，`DELETE .../items/{itemId}` 单条删除，`DELETE /api/v1/rooms/{roomId}` 删除房间 |
| 房间状态 | `GET /api/v1/rooms/{roomId}` 公开返回 `{ exists, expiresAt }`，供手机上传页展示有效期 |
| 凭证存储 | 中转站只存 `SHA-256` 哈希，不存明文 token；上传凭证与管理员凭证相互独立；比较用常量时间实现 |
| 默认限制 | 单文件 ≤ 50 MB、文本 ≤ 256 KB、每房间 ≤ 60 条、房间 TTL 默认 24 小时（创建时可传 `ttlHours`，最大 48 小时） |
| 错误码 | 过期房间 `410`，不存在 `404`，凭证错误 `401`，超限 `413 / 400`，统一返回 `{ "error": { "code", "message" } }` |
| 数据清理 | 电脑收到每条内容后立即删除对应远端条目与 blob；刷新 / 停用 / 停止快传会删除远端房间；R2 内只存房间元数据、条目元数据与临时 blob |

**信任边界说明**：这是「存储转发」模型，不是端到端加密。中转站运营者（即你自己部署的 Cloudflare 账号或自托管服务器）在文件被电脑收取前理论上可看到内容。请不要通过公共 / 不可信的中转站发送敏感文件；对隐私要求极高的场景优先使用局域网直连模式。链接中的 `#<uploadToken>` 不会随 HTTP 请求发往服务器，但仍请勿把二维码或远程收件链接转发给无关的人。

## 5. 结构

```text
relay/
├─ cloudflare-worker.mjs   Cloudflare Worker（ES Module）+ 内嵌手机上传页；依赖绑定变量 BUCKET、可选 Secret RELAY_KEY
├─ dev-server.mjs          Node 24 本地调试 / 自托管参考实现（MemoryBucket + createRelayServer + CLI）
└─ README.md               本文件
```

QuickToolbox 客户端实现位于 `src-tauri/src/quickshare/relay.rs`：`create_room` / `list_items` / `download_blob` / `process_one` / `delete_room` / `poll_loop`；房间状态保存在内存 `Service.relay_rooms`，中转站地址与访问密钥持久化在 `data.json` 的 `quickshare.relayUrl / relayKey`（密钥不回传给前端）。