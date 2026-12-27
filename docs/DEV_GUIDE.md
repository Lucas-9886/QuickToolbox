# 迭代开发手册（DEV_GUIDE）

给下一次继续开发的人 / AI 看的操作手册。先读 `README.md` 了解功能，再读 `docs/ARCHITECTURE.md` 了解设计，然后按本文动手。

## 1. 项目位置与文档地图

| 内容 | 位置 |
| --- | --- |
| 项目根目录 | 仓库根目录（随 clone 位置，唯一事实来源） |
| 功能说明 / 使用说明 | `README.md` |
| 插件接入指南 & AI 提示词 | `docs/ADD_PLUGIN.md` |
| 架构、窗口模型、命令 / 事件契约、设计决策 | `docs/ARCHITECTURE.md` |
| 版本计划 / 待办 | `docs/ROADMAP.md` |
| 版本变更记录 | `CHANGELOG.md` |
| 界面截图 | `docs/screenshots/*.png` |
| 运行时数据（不提交 Git） | `%APPDATA%\com.quicktoolbox.desktop\` |

## 2. 开发环境

| 组件 | 版本 / 要求 | 说明 |
| --- | --- | --- |
| Node.js | ≥ 20 | 前端依赖安装、Vite 与 Tauri CLI |
| Rust | stable（`x86_64-pc-windows-msvc`） | `rustc -V` / `cargo -V` 可查 |
| VS 生成工具 | C++ 工作负载 + Windows SDK | Rust MSVC 链接所需 |
| Git | 任意较新版本 | 版本管理 |
| 前端依赖 | `<repo>\node_modules` | 不入库 |

> 如果工具链安装在自定义目录，可在当前 PowerShell 会话加载对应环境变量（可参考并修改 `scripts/dev-env.ps1`），或重开一个终端。

快捷脚本：

- `scripts/dev-env.ps1`：可选的环境加载脚本（按你的本机工具链路径调整后 dot-source：`. .\scripts\dev-env.ps1`）
- `scripts/check.ps1`：一键质量闸门（类型检查 → 前端构建 → Rust 单元测试）

## 3. 日常开发命令

```powershell
cd <你的仓库目录>

npm run typecheck        # vue-tsc --noEmit（必须 0 错误）
npm run dev              # 仅前端页面（浏览器里看 UI，无 Tauri API，仅供样式调试）
npm run tauri:dev        # 完整开发模式（热更新；会编译 Rust 调试版）

cd src-tauri
cargo check              # 快速编译检查
cargo test --lib         # 单元测试（当前 17 个）
```

完整检查：`.\scripts\check.ps1`（退出码 0 才算通过）。

## 4. 发布构建与发版步骤

```powershell
cd <你的仓库目录>
. .\scripts\dev-env.ps1      # 可选：工具链在自定义目录时
npm run tauri:build          # 约 1~2 分钟，生成 exe 与 NSIS 安装包
```

产物：

- 可执行文件：`src-tauri\target\release\quick-toolbox.exe`（约 6.2 MB，便携版，可直接运行）
- 安装包：`src-tauri\target\release\bundle\nsis\QuickToolbox_<version>_x64-setup.exe`（约 2.4 MB，NSIS，currentUser，简体中文 / 英文）

发版检查清单：

1. 更新版本号（保持一致：`package.json`、`package-lock.json` 两处、`src-tauri\Cargo.toml`、`src-tauri\Cargo.lock` 包条目、`src-tauri\tauri.conf.json`、`README.md` 安装包名）
2. 更新 `CHANGELOG.md`（新增版本段落），勾掉 `docs/ROADMAP.md` 已完成项
3. `.\scripts\check.ps1` 全部通过
4. `npm run tauri:build` 成功，用真机冒烟清单（第 6 节）过一遍
5. Git 提交并打标签：`git tag -a v<version> -m "QuickToolbox <version>"`

## 5. 需求 → 迭代工作流

1. 从 `docs/ROADMAP.md` 选一项（或用户提出的新需求），先在这里记录
2. 涉及数据模型 / 命令 / 事件改动时，同步更新 `docs/ARCHITECTURE.md` 对应契约
3. 改代码：
   - Rust：`src-tauri\src\{store,clipboard,notes,translate,lib}.rs` 与 `quickshare\`；纯逻辑写单元测试（`cargo test --lib`）
   - 前端：`src\plugins\<插件>\*View.vue` + `src\plugins\registry.ts`（import 视图并在 `PLUGINS` 加一条含 `view`/`stat` 的清单）+ 需要时 `src\core\{types,api}.ts`
   - 新增插件严格按 `docs/ADD_PLUGIN.md` 接入：纯前端小工具只需「视图 + registry 一条」；`App.vue` / `HomeView.vue` / `MarketView.vue` / `types.ts` 不再需要为每个插件改动
4. 跑 `.\scripts\check.ps1`
5. `npm run tauri:build` 后真机验收（第 6 节），改 `CHANGELOG.md`
6. `git add -A && git commit`；截图更新到 `docs\screenshots\`

## 6. 真机冒烟验收清单

> 测试完记得清理：退出程序 → 删除 `%APPDATA%\com.quicktoolbox.desktop`（会清空测试数据）→ 重新启动一次生成干净数据。

- [ ] 手动双击启动（快捷方式 / exe，无参数）：**主窗口自动弹出并聚焦**，首页正常显示；隐藏后进程常驻托盘、约 3.2s 后释放 WebView（无 WebView2 进程，单进程 WS ≈ 15 MB / Private ≈ 3.4 MB），再次双击或双击 Ctrl 可重新呼出
- [ ] 开机自启静默启动（`quick-toolbox.exe --autostart`）：**不弹出窗口**，仅托盘图标与单进程（无 WebView2 进程）；此时再次双击 exe 会通过单实例回调弹出主窗口
- [ ] 复制一段新文字，约 1.5 秒内写入 `data.json`（注意：与当前剪贴板相同的内容会被去重跳过；冷启动后等 ≥ 5 秒再测，避免把启动瞬间剪贴板当基线）
- [ ] 连按两下 `Ctrl`（间隔 160ms 左右）呼出主面板；焦点在面板内时再双击 `Ctrl` 可隐藏；隐藏约 3.2s 后窗口被销毁、WebView2 进程退出，再双击可重新创建呼出（释放后单进程 WS ≈ 28 MB / Private ≈ 7 MB）
- [ ] 连按 `Ctrl+A` 两次不会误触呼出（中间按了其它键应取消双击计数）
- [ ] 设置：快捷键录制器可录制 `Ctrl+Alt+K` 等组合键并生效（显示「当前生效」）；预设 chips 可切回「双击 Ctrl / 双击 Alt / 双击 Shift」；组合键被占用时报可读错误且旧方式继续可用
- [ ] 设置：勾选「开机自动启动」保存 → 注册表 `HKCU:\Software\Microsoft\Windows\CurrentVersion\Run` 出现 `QuickToolbox` 值（`"当前 exe 路径" --autostart`）；取消勾选保存 → 值被删除；`data.json` 的 `autoStart` 同步变化；若旧版无参数值存在，启动时会按 `autoStart=true` 自动重写为带 `--autostart`
- [ ] 设置：切换翻译引擎时显示对应配置（彩云 Token / 百度 AppID+密钥 / DeepL / 大模型预设）；条数上限、失焦隐藏、隐藏后释放界面保存后立即生效
- [ ] 首页输入关键词：出现匹配条目 + 三个动作行；`Enter` 触发翻译并写入翻译历史；`Esc` 清空 / 收起
- [ ] 插件市场：左侧栏心形图标或托盘「插件市场」进入；点亮「汇率转换」爱心 → toast 提示已添加，卡片保持「已在主菜单」，左侧栏与首页出现「汇率转换」，**重载页面 / 重启程序后仍保留**；点灭爱心可移出，再点可加回；「恢复默认」回到 剪贴板 / 备忘录 / 翻译 / 截屏 四个核心插件；未收藏的小工具仍在市场中可随时加回
- [ ] 剪贴板视图：标签页计数正确；收藏条目置顶且为金色样式；选中行有高亮与左侧发光条并显示操作按钮；图片行显示 `宽 × 高 px`；搜索、收藏、复制、删除、清空正常
- [ ] 剪贴板键盘优先：点侧栏进入剪贴板后 `↑/↓` 移动选中（自动滚动）、`Home/End` 首尾、`Enter` 复制、`空格` 在选中行是图片时打开灯箱 / 文本时打开全文预览（Esc 或空格关闭）、`Ctrl+1~9` 快复制、`Ctrl+D` 收藏、`Delete` 删除、`Ctrl+F` 或 `/` 聚焦搜索；搜索框内 `↑/↓` 移动列表、`Enter` 复制、`Esc` 先清空再失焦
- [ ] 图片灯箱：滚轮以指针为中心缩放（指针下的像素保持不动）；放大后拖动平移且有边界约束/惯性；`适应` / `1:1` 按钮与激活态、百分比与像素尺寸显示正确；双击在适应↔1:1 切换（小图→200%）；多张图片用左右箭头或 `←/→/[ ]/PageUp/PageDown` 循环切换；`+/-/0/1` 快捷键；`Ctrl+C` 复制、`Ctrl+P` 置顶；点击图片外遮罩关闭、拖动后不误关闭
- [ ] 置顶图片窗：截屏 `Ctrl+P` 或剪贴板图片置顶后，窗口按截屏/图片原屏幕显示尺寸 1:1 打开（如 200% 屏 1000×600 px → 500×300 逻辑窗），只显示图片本身：**无标题栏、无边框、无圆角裁切、无深色画布留白，缩放条与右上角控制条默认透明，悬停才出现**，初始缩放 100%；滚轮定点缩放；放大后拖动平移（窗口位置不变）；未放大时按住图片拖动整个窗口；双击适应↔1:1；四边/四角把手可 8 向拉伸窗口；总在最前 / 复制 / 关闭正常；文字便签置顶仍保留 34px 标题栏；关闭后 `pins` 记录移除、重启后恢复（旧 ≤420×340 图片置顶自动迁移为 1:1）
- [ ] 悬停条目点「置顶」：生成居中便签窗（`pin-<id>`），拖动 / 缩放正常，总在最前按钮可切换且重开程序后恢复，复制按钮写回剪贴板，关闭后 `data.json` 中对应 pin 被移除
- [ ] 备忘录：新建 → 输入标题与正文 → 底部出现「已保存 HH:mm:ss」，重启后内容仍在
- [ ] 翻译：中→英、英→中自动方向正确，默认 `via 彩云小译`（无代理下也应成功），译文可复制；断网时给出可读错误信息
- [ ] 小工具：首页搜索 `sqrt(2)*3` 出现 `= 4.24264068712` 结果行且 Enter 复制；时间戳 / 编解码 / JSON / 密码生成 页面功能正常（JSON 错误能定位到行、列；密码长度与字符集选项即时生效）
- [ ] 截屏入口：首页/侧栏出现「截屏」（5 个收藏时首页为一行五列紧凑卡片），工作台四个入口（区域 / 整屏 / 延时 3 秒 / 延时 5 秒）、快捷键表、保存位置（默认目录或 `QUICKTOOLBOX_SCREENSHOT_DIR`）与「打开目录」正常；托盘右键有「截屏」项
- [ ] 截屏热键：默认 `Ctrl+Alt+A` 打开覆盖层（`QuickToolbox · 截屏`，物理铺满鼠标所在屏）；**覆盖层打开时再次按截屏热键或 Esc/右键都能取消**；再次按热键能重新打开（无 label 冲突、无重入）
- [ ] 截屏识别与框选：悬停高亮真实窗口边界并显示标题与尺寸；单击选中整窗；拖动自由框选；8 个手柄缩放、拖动选区内部移动；选区尺寸标签实时更新
- [ ] 放大镜取色：指针悬停/拖动时出现像素放大镜（15×15 → 90px CSS），显示 HEX 与像素坐标；移到文字笔画上能看到像素块与真实色值
- [ ] 截屏标注：矩形 / 椭圆 / 箭头 / 画笔 / 荧光笔 / 马赛克 / 序号各画一笔；文字工具点击后出现虚线输入框并**保持焦点**，可粘贴中文、Enter 提交、overlay 不关闭；调色盘 8 色 + 自定义、三档粗细生效；Ctrl+Z / Ctrl+Shift+Z 可撤销重做；右键取消
- [ ] 截屏出口：Enter 复制 → 覆盖层关闭，剪贴板历史新增图片条目（尺寸 = 选区物理像素）；Ctrl+P 钉桌面 → 出现 `QuickToolbox · 置顶` 纯图窗口，窗口逻辑尺寸 = 选区物理像素 ÷ 显示器缩放比（1:1 原显示大小），无标题栏且图片四边贴齐，`pins` 记录 +1；Ctrl+S 另存 PNG → 居中显示「保存截屏」对话框且不被覆盖层遮挡，保存文件到默认目录且尺寸/标注正确，取消后覆盖层仍在
- [ ] 延时截屏：工作台点「延时 3 秒」→ 主面板隐藏，顶部出现倒计时卡片（SVG 环递减，Esc 取消有效）；倒计时结束自动进入覆盖层；倒计时过程中再次触发截屏热键可取消
- [ ] 截屏设置：设置 → 截屏 分组显示当前键帽与生效键；预设切换（如 F1）保存后新热键立即生效、旧热键失效、`activeShotHotkey` 同步；「关闭」后仅面板/托盘可用；截屏热键与主面板热键相同时拒绝保存并提示
- [ ] 快传：插件市场点亮「快传」爱心 → 打开 → 开启局域网快传；显示固定域名地址 `http://quicktoolbox.local:17890`（mDNS 不可用时回退局域网 IP 并提示）、长期有效的固定二维码、固定 6 位配对码（「重置」按钮可轮换）、固定配对链接与 IP 备用；同 Wi-Fi 手机扫码或打开固定链接自动配对；新手机输入固定配对码仍需电脑端允许；手机发送链接/文字/多张图片/文件，电脑端实时出现并可复制（进剪贴板历史）、灯箱缩放、另存、存备忘录、置顶、筛选、清空已读（保留置顶）；电脑发送文字/文件到手机「电脑发来」可打开/复制/下载/内联看图；**电脑重启 / 关闭应用再打开后服务自动恢复在同一端口与固定地址，配对链接与配对码不变，手机端由「重连中…」自动恢复「已连接」且无需重新配对**；重复打开固定链接不新增重复设备；点「重置」后旧二维码 / 链接 / 配对码失效，但已配对设备保持连接；停止/重新开启服务后已配对设备保留；Windows 防火墙允许专用网络（TCP + UDP 5353）
- [ ] 快传远程中转：本地调试可运行 `node relay/dev-server.mjs --port 17999 --key my-secret`；快传左栏切到「远程中转」，填 `http://127.0.0.1:17999` 与 `my-secret` 保存 → 自动生成 24 小时二维码 + 中转域名行；手机（任意网络）扫码上传链接、文字与 2 MB 以上图片 → 电脑端约 1–2 秒内进入同一收件箱、来源显示「远程中转」、图片可灯箱预览；本地中转站内存桶中条目与 blob 被立即删除、仅余 `room.json`；点「刷新二维码」旧房间被删并生成新链接；点「停用」/停止快传后远端房间立即删除；错误访问密钥有可读提示；界面不显示已保存的访问密钥明文；`relay/README.md` 的 Cloudflare 部署步骤在真实账号上按需复测（R2 绑定变量名必须为 `BUCKET`，可选 Secret `RELAY_KEY`，定时清理 Cron `0 * * * *`）
- [ ] 汇率转换：插件市场点亮「汇率转换」爱心 → 打开即显示 **人民币 → 美元**、金额 `1` 与实时结果；金额输入 / 快捷金额（1、100、1,000、10,000、100,000）即时换算；点击中间按钮互换后结果重算，再互换回来；打开基准 / 目标货币选择器可用中文名、代码或英文名搜索，目标选择器禁用当前基准与回退源缺失货币；点击热门货币行设为兑换目标；`Enter` 或「复制结果」复制数字并写入「最近换算」，点击历史记录恢复货币对与金额；「刷新」成功后提示「汇率已更新」；断网 / 接口不可用时展示最近缓存并出现「离线缓存」提示；汇率条显示来源与更新时间；32 种货币均可用
- [ ] 失焦自动隐藏生效（窗口失焦后约 150ms 隐藏；刚呼出后的 600ms 宽限内不会误藏）

## 7. 真机复测 / 自动化注意点

- 用 PowerShell 模拟鼠标、截屏前必须先调用 `SetProcessDPIAware()`；高分屏（如 3840×2160 @ 200% 缩放）不声明会坐标偏差 2 倍
- 主窗口逻辑尺寸 920×620（物理 1848×1252），屏幕居中；手动启动时窗口在约 1–2 秒内创建，开机自启（`--autostart`）或首次呼出前 `FindWindow("Tauri Window","QuickToolbox")` 找不到窗口属正常；文字便签窗默认逻辑 360×260，图片置顶窗按原图显示尺寸 1:1（最小 16×16）
- 主窗口由 Rust 动态创建（`MAIN_LABEL = "main"`），隐藏释放后再次呼出会重建；`tauri.conf.json` 里不要重新加静态窗口，否则会破坏低内存模式
- 启动显示策略（v0.8.2）：`setup` 末尾用 `launched_by_autostart(std::env::args())` 判断 `--autostart`；无参数（手动双击）调用 `show_main()`；开机自启注册参数由 `tauri_plugin_autostart::init(..., Some(vec![AUTOSTART_ARG]))` 写入。自动化首启 CDP 时只启动一次 exe 即可，窗口会自动弹出（旧版需启动两次）
- 默认呼出方式是「双击 Ctrl」（`GetAsyncKeyState` 15ms 轮询）；自动化时 `keybd_event` 需保持按下 ≥ 45ms 再抬起，两次点击间隔约 160ms 最稳。不要用瞬时按下+抬起模拟（可能短于轮询周期）
- 若测试机装有 uTools，`Alt+Space` 可能被其占用，不要在测试里假设 `Alt+Space` 是本程序快捷键
- 结束进程不要用 `taskkill` / `Stop-Process`（可能挂起）；优先 `$p.Kill()`，若 `.Kill()` 也超时（截屏覆盖层 / WebView2 退出慢时偶尔出现）改用 Win32 `OpenProcess + TerminateProcess` 强杀 PID
- 截屏自动化：`Ctrl+Alt+A` 用 `keybd_event` 依次按下 Ctrl/Alt/A 再逆序抬起（每次保持 ≥ 35ms）；等待覆盖层就绪用 `FindWindow("Tauri Window","QuickToolbox · 截屏")` 并确认 `IsWindowVisible`（创建时可先隐藏，前端加载截图完成后才显示）；坐标统一用物理像素（`SetProcessDPIAware`）；例如 200% 缩放下 2000,1200 物理 = 1000,600 CSS
- 剪贴板查看器自动化：滚轮用 `mouse_event(0x0800, 0, 0, ±120, 0)`（每次之间 sleep 60ms，给 rAF 平滑留时间）；灯箱/置顶窗拖动用「按下 → 分步 `SetCursorPos` → 抬起」；置顶窗右下角把手在窗口内 `(R-10, B-10)` 物理像素附近，拖到目标位置即触发 `startResizeDragging`，之后用 `GetWindowRect` 核对新尺寸；置顶窗位置/尺寸会被 `Resized`/`Moved` 持久化，测试前备份用户数据
- 文档截图脱敏：`docs/screenshots/clipboard*.png` 与 `pin.png` 使用演示数据与自绘演示图片生成（不要直接截真实剪贴板内容）；演示数据生成前先备份 `%APPDATA%\com.quicktoolbox.desktop`，截完恢复
- 截屏文字工具测试：点击后等 ~500ms 再 `Set-Clipboard` + Ctrl+V 粘贴，等 300ms 再 Enter；不要用 `SendKeys` 中文；若覆盖层在 Enter 后消失，多半是输入框没拿到焦点（返回 `onPointerUp/pointerup` 打开逻辑检查）
- 模拟粘贴中文时用 `Set-Clipboard` + `Ctrl+V`，不要用 `SendKeys`（当前中文输入法会触发候选栏）；注意 `Set-Clipboard` 写入的内容会被应用剪贴板监听记录，测试完从备份恢复用户数据
- 程序自身日志：临时排查可在 `src-tauri\src\lib.rs` 或 `screenshot.rs` 写 `%TEMP%\qt-*.log`，**提交前务必删掉调试日志**
- 测试截屏前备份 `%APPDATA%\com.quicktoolbox.desktop`；复制 / 贴图 / 文字粘贴都会改动剪贴板历史或系统剪贴板；恢复后在 `data.json` 的 `favoritePlugins` 中补上 `screenshot` 并确保 `screenshotHotkey = "Ctrl+Alt+A"`
- 快传自动化：可给进程设置 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`，手动启动 exe 会自动弹出主窗口（v0.8.2 起首启即可，不必再启动第二次），用 CDP 驱动真实 WebView2 界面（读 DOM、点击、截图）；手机端可用无头 Chrome/Edge 直接打开 `http://quicktoolbox.local:<port>/#pair=<pairSecret>`（Chrome 自带 mDNS，可验证真实固定域名；旧测试用的 `127.0.0.1:17890` 仍可用）并用 CDP `DOM.setFileInputFiles` 驱动文件上传；测试前备份用户数据并清理 `D:\QuickToolbox\QuickShare`（或设置 `QUICKTOOLBOX_QUICKSHARE_DIR` 指向临时目录），结束时恢复 `data.json` 并删除测试生成的 `QuickShare` 文件
- 快传常连自动化（v0.9.0）：`quickshare_status` 应返回 `stableUrl = http://quicktoolbox.local:<port>`、`primaryUrl = stableUrl`、`pairUrl = <stableUrl>/#pair=<64hex>`、`pairExpiresAt = 0`，`data.json.quickshare.pairSecret / pairCode` 已持久化；可用 Node `dgram` 从 WLAN 接口（绑定本地 ephemeral 端口后 `setMulticastInterface(wlanIp)`）向 `224.0.0.251:5353` 发 `quicktoolbox.local` A 查询，响应 hex 应包含 WLAN IP 的四字节；手机重连测试要真正结束 quick-toolbox 进程并等待 ≥ 3.5s（手机页 `api()` 超时）观察 `#conn` 变为「重连中…」且 `#mainView` 不隐藏，再启动 exe 等待自动恢复「已连接」；固定链接重开 / 电脑重启前后 `quickshare_devices` 数量不变
- 快传生成演示截图时，把进程环境变量 `COMPUTERNAME` 设为 `QuickPC` 并预置演示数据（设备 `iPhone 15`、收件箱 4 条、发件箱 3 条）；LAN IP 在文档截图中用图像编辑替换为示例 `192.168.1.24`（避免公开真实内网地址）；固定域名 `quicktoolbox.local` 保留不脱敏
- 截屏交互自动化：v0.7.0 起指针事件目标是 `.shot-event-layer`（全屏透明事件层，覆盖层最上层），不要向 `.shot-selection-box` / 旧 `.shot-interactive-canvas` 派发事件；CDP `Input.dispatchMouseEvent` 的坐标是覆盖层 CSS 像素（1920×1080 @200% 屏），截屏物理像素 / 导出尺寸需乘 `devicePixelRatio`；可查询 `.shot-mask`（4 块）、`.shot-handle`（8 个，选择工具且无标注时）、`.shot-anno-canvas`（有标注时才 `display !== none`，`width/height` = 选区物理像素）；性能探测用 rAF 统计，目标为拖动选区 p95 ≤ 8 ms 且无 >20 ms 帧
- 汇率转换自动化：通过 CDP 打开插件市场 `.rail-btn[title="插件市场"]` → 找到包含 `.mc-name` 为「汇率转换」的 `.market-card`，点 `.mc-heart` 收藏后点 `.link-btn` 打开 `.cur-view`；在测试前清理 `localStorage` 的 `qt-currency-rates-v1` / `qt-currency-history` 并刷新，确保验证「默认 CNY → USD、金额 1」与历史为空；用 `window.__TAURI_INTERNALS__.invoke('currency_rates',{base:'CNY',force:false})` 获取后端汇率核对界面结果；测试会写入系统剪贴板（复制结果）与 `localStorage`，结束时清理这两个 key 并恢复 `%APPDATA%\com.quicktoolbox.desktop`
- 远程中转自动化：可在测试脚本进程内 `import { createRelayServer, MemoryBucket } from "file:///D:/QuickToolbox/relay/dev-server.mjs"` 启动临时中转站（如 `127.0.0.1:17999` + `test-secret-key`），直接检查 `bucket.map` 验证条目 / blob 清理与 `room.json` 删除；通过 CDP 在 WebView2 主窗口调用 `quickshare_set_relay / quickshare_create_relay_room / quickshare_inbox` 并读取 `.qs-mode-tab / .qs-qr-relay / [data-relay-invite]` 验证界面；模拟手机上传的文本 / 链接请加随机后缀（如时间戳），因为文本/链接有 60 秒内容去重，重复内容不会生成新的收件箱条目；测试结束恢复 `%APPDATA%\com.quicktoolbox.desktop` 并删除测试生成的 `QuickShare\files\<id>.*`（保留用户真实文件）

## 8. 已知坑（踩过的）

| 现象 | 根因 | 正确做法 |
| --- | --- | --- |
| 置顶便签窗白屏 / 主界面卡死 | 在同步 Tauri 命令里调用 `WebviewWindowBuilder::build()`，等待主线程事件循环 → 死锁 | 所有创建 / 操作窗口的命令必须是 `async fn`；启动恢复放独立线程延迟执行 |
| 便签窗恢复后识别不到 | 依赖 URL 查询串 | 用窗口 label `pin-<pinId>` 识别 |
| 便签窗大小异常 | 逻辑像素 / 物理像素混用 | `width` / `height` 用逻辑像素；`Resized` 按 `scale_factor` 换算；`x` / `y` 保持物理像素 |
| 首页统计显示旧数据 | 窗口隐藏启动时事件早于页面加载 | 监听窗口聚焦 + `clipboard-changed` 事件刷新 |
| `Alt+Space` 呼出的是 uTools | 快捷键被占用 | 默认 `DoubleCtrl`（不占系统热键）+ 组合键失败回退探测，首页显示实际生效键 |
| 双击 Ctrl 第一次能呼出、之后无反应 / 键盘钩子失联 | `WH_KEYBOARD_LL` 回调超时会被 Windows 静默卸载（且无法感知） | 不要回退到低级键盘钩子；使用现有 `GetAsyncKeyState` 15ms 轮询（`double_tap` 模块）。轮询扫描其它按键时要跳过通用修饰键 VK：`0x10` Shift / `0x11` Ctrl / `0x12` Alt，否则 Ctrl 自己会被当成「其它键」 |
| 隐藏释放窗口后整个程序退出 | 销毁最后一个窗口触发默认退出 | 保留 `RunEvent::ExitRequested` 中的 `prevent_exit()`（仅在 `code.is_none()` 时）；退出走 `app.exit(0)` |
| 首次呼出瞬间就被失焦隐藏 | 新窗口尚未拿到前台焦点 | 保留 `LAST_SHOW_MS` + `mark_shown()` 的 600ms 失焦宽限 |
| 首次构建后找不到主窗口声明 | 已改为按需创建 | 主窗口只在 `create_main_window()` 中动态创建，`tauri.conf.json` 的 `windows` 保持 `[]` |
| 双击打开应用只出现托盘小图标、窗口不弹出（v0.8.1 及更早） | `setup` 从不调用 `show_main`，单实例回调只在第二个实例时触发；手动首启没有第二次回调，窗口不会创建 | 自启注册带 `--autostart`；`setup` 末尾对手动启动（无该参数）显式 `show_main()`，自启保持静默；见 v0.8.2 |
| 旧版升级后开机登录误弹主窗口 | 旧 Run 注册表值不带 `--autostart`，被当作手动启动 | 启动时若 `settings.autoStart=true` 调用 `app.autolaunch().enable()` 重写 Run 项为带参数的新命令行 |
| NSIS 打包偶发 `拒绝访问 (os error 5)` | 杀毒 / 文件占用瞬时冲突 | 重试一次 `tauri:build` 即可 |
| 截屏第二次按热键又开一层 / 主面板莫名被隐藏 / 覆盖层卡住 | 新会话线程开头调用 `cleanup_session` 把 `CAPTURING` 提前复位，导致第二次热键被当成全新截屏并发重入，`shot-overlay-0` label 冲突创建失败 | 新会话开始只调用 `clear_session_cache()` 释放旧内存帧；不要动 `CAPTURING`，取消 / 关闭时才 `cleanup_session(..., true)` |
| 文字工具输入框一出现就消失，Enter 把覆盖层复制关闭 | `pointerdown` 里创建并 `focus()` 输入框，同一次点击的 mousedown 默认焦点切换在 pointerup/click 时把焦点抢回画布触发 `blur → commitText` | 在 `pointerup` 里（本次点击焦点稳定后）再 `openTextEditor()` 并 `nextTick + 80ms` 兜底聚焦；输入框 `@pointerdown.stop` |
| 放大镜/取色永远不显示 | 放大镜容器 `v-if="magInfo"`，但 `updateMagnifier` 依赖容器内 `magCanvas` ref，首次调用时 ref 为 null 直接 return，死锁 | 放大镜容器改为 `v-show` 常驻 DOM，画布始终挂载 |
| 另存为对话框看不到（只看到「处理中…」） | 覆盖层是 always-on-top 全屏窗口，未设 owner 的系统对话框被压在下面 | `rfd::FileDialog::set_parent(覆盖层窗口)`；再用后台线程 `FindWindowW("#32770","保存截屏") + SetWindowPos` 居中到鼠标所在显示器 |
| 自定义协议加载的截图导致 canvas 被污染 / `getImageData` 抛错 | 响应缺少 CORS 头或未加 `crossOrigin="anonymous"` | `qtshot` 响应带 `Access-Control-Allow-Origin: *`；`new Image(); img.crossOrigin="anonymous"`；加载后先 `getImageData(0,0,1,1)` 主动触发并 toast 报错 |
| 点侧栏进入剪贴板后，空格 / 回车不触发预览 / 复制 | 侧栏按钮仍保持焦点，列表快捷键里 `closest("button")` 把事件让给了按钮默认行为 | 列表 `onControl` 只判断 `.clipboard-view` 内控件；方向键移动选中时对侧栏 / 视图内非搜索框元素 `blur()` |
| 置顶无边框窗边缘拖不动 / 图片拖不动 | 无边框透明窗原生边缘不响应 resize；旧实现只有标题栏 34px 可拖 | 自绘 8 向 `.pin-resize` 把手调用 `startResizeDragging`（并在 capabilities 加 `allow-start-resize-dragging`）；适应态拖动图片调用 `startDragging()` 移动整窗，放大态交给 `imageViewer` 平移 |
| 灯箱滚轮缩放后图片跑丢 / 跳动 | 直接在 `transform-origin:center` 上乘 scale 且不约束平移 | 使用指针锚点公式更新 target 偏移并 clamp 到 `±(图片*zoom-舞台)/2`，rAF 平滑到目标值 |
| 灯箱双击缩放时先触发关闭 | 点击遮罩关闭与图片点击冲突 | 通过 `insideDisplayedImage()` 判断点击是否在图片范围内，拖动超过 4px 标记 `moved` 不关闭；图片本身 `pointer-events:none` 由舞台统一接收 |
| 快传自动启动后端口 / 配对码不刷新 | `quickshare_status` 仅在内存服务运行中才生成配对凭据，前端每秒检查过期并触发刷新 | 开启状态写入 `quickshare.enabled`，`autostart_if_enabled` 启动时异步恢复服务；前端每秒倒计时，到期调用 `refreshAll()` 由后端轮换二维码与配对码；服务停止时保留设备但清空配对凭据与失败计数 |
| 快传手机页刷新后回到配对页 | 手机端令牌仅存同源 `localStorage`，来源包含 IP + 端口 | 电脑 IP/端口变化或设备被移除后需重新配对；页面加载先 `/api/v1/ping` 校验，401 自动回到配对页 |
| 快传文件名带前导点 / 路径被截断 | 文件名清洗 `trim_matches('.')`、去除路径分隔符与非法字符；落盘名改为 `<itemId>.<ext>` | 测试里不要假设原文件名原样保留；HTTP 响应只返回清洗后的安全文件名，不返回本地路径 |
| 首页收藏到 6 个时最后一张卡片落单 | `HomeView` 之前把 `.cards` 类名上限设为 5 | 已改为 `Math.min(plugins.length, 6)` 并在 `theme-aurora.css` 增加 `.cards.count-6` 三列两行紧凑布局 |
| 截屏拖动选区卡顿（v0.6.1） | 整屏透明交互 canvas 每帧 `clearRect` + 四块暗化 + 边框 / 手柄 / 窗口高亮重绘，4K 透明图层合成 ~30 ms/帧，JS 本身 <0.2 ms | v0.7.0 已拆为静态 base canvas + DOM 蒙版 / 选框 / 手柄 + 选区大小的局部标注画布 + 透明事件层；不要再把交互绘制加回全屏 canvas |
| 远程中转创建房间提示密钥错误 / 401 | Worker 未配置 `RELAY_KEY` 但客户端填了密钥（或两边不一致） | 保持 Worker Secret `RELAY_KEY` 与 QuickToolbox 中填写的访问密钥一致；`clear_key` 清除后 Worker 无密钥则留空 |
| 远程中转 500 `BUCKET is not defined` | Worker 没有绑定 R2 或变量名不是 `BUCKET` | 在 Cloudflare Worker Settings → Bindings 添加 R2 bucket，Variable name 必须是 `BUCKET` |
| 远程中转页面打不开 / 超时 | 中国大陆网络访问 `*.workers.dev` 不稳定或中转地址写错（含末尾查询串） | 给 Worker 绑定自定义域名并使用 `https://域名`；`normalize_relay_url` 会去掉末尾 `/`、查询串与片段；本地调试只接受 `http://127.0.0.1:<port>` 这类自建地址 |
| 远程中转测试重复上传同一条文字/链接收不到 | 收件箱文本/链接有 60 秒内容去重，复用 `store_incoming_item(..., Some(hash))` | 测试内容加时间戳随机后缀；文件/图片没有文本去重（但同一文件重试下载会在收件箱新增一条，正常生产路径收件后立即删远端条目） |
| 停止快传后轮询还在跑 / 房间残留 | 轮询任务需跟随 `Service.generation` 生命周期 | `start_server` 在 `set_started` 后读取 `current_generation()` 派生 `poll_loop`；`stop` / `on_server_exit` 会递增 generation、清空本地 `relay_rooms` 并异步删除远端房间；`poll_loop` 每轮及处理每条前都检查 `relay_active(generation)` 与房间仍存在 |
| 汇率接口某个源超时 / 限流 | 免费公开源无 SLA，且单源可能缺少 TWD、RUB、AED 等货币 | 后端按 open.er-api → Frankfurter → currency-api 顺序回退，全部失败时返回内存旧缓存并标记 `stale`；前端 `localStorage` 再做一层离线兜底；目标选择器只禁用当前数据源缺失的货币并给出原因提示；不要把展示汇率用于结算 |
| 汇率测试里复制结果后历史条数没增加 | 最近换算按 `from + to + amount` 去重，相同组合不会新增条目 | 测试用不同金额或不同货币对；历史持久化在 `localStorage['qt-currency-history']`，单独清理可重置 |
| 新插件在插件市场点亮爱心后马上弹回「未加入主菜单」，主菜单也没有（v0.8.0 的汇率转换） | 后端 `update_settings` 曾硬编码 `KNOWN_PLUGINS` 白名单过滤 `favoritePlugins`，新增插件漏改后被静默丢弃；E2E 只等前端乐观状态，未校验后端返回值 | 不要在 Rust 后端维护插件白名单：`store::sanitize_favorite_plugins` 只做去空白/去空/去重/保序，计划展示由前端 `PLUGINS` 决定；新增插件只改前端注册表，并用 `get_settings().favoritePlugins` + 页面重载后的侧栏/首页做端到端验证 |
| 快传电脑重启或过一段时间手机就断连、要重新扫码 | DHCP 换 IP 导致旧页面 origin 失效且 `localStorage` 按 origin 隔离；二维码 / 配对码 120s 轮换；手机页网络错误直接跳回配对页或静默吞错 | v0.9.0 改用 mDNS 固定域名 `quicktoolbox.local` + 持久 `pairSecret`/`pairCode` + 手机页会话保持 / 3.5s 超时 / 自动重连；不要重新引入按时间轮换配对凭证或按 IP 写死二维码 |
| 手机打开 `http://quicktoolbox.local:17890` 失败，但 IP 地址可访问 | mDNS（UDP 5353）被 Windows 防火墙拦截，或手机系统 / 浏览器过旧不支持 `.local`（Android 需 2021-11 后的 DNS Resolver 更新，iOS 原生支持） | 在 Windows 防火墙允许 QuickToolbox 的专用网络 TCP+UDP（含 UDP 5353）；界面会显示「固定域名不可用」并自动回退 IP 地址与 IP 二维码；可让手机改用 IP 或检查路由器是否开启 AP 隔离 / 组播过滤（IGMP Snooping / Multicast 隔离） |
| 快传电脑关机后手机页长时间仍显示「已连接」 | 无超时的 `fetch` 在 TCP 静默丢包时可能挂起数十秒 | `mobile.html` 的 `api()` 用 `AbortController` 3.5s 超时，超时 / 网络错误只把状态改为「重连中…」并保留会话，2.5s 轮询与 `online/visibilitychange/pageshow` 自动重试 |
| 快传固定配对链接泄露怎么办 | 固定配对密钥长期有效，任何拿到链接的同网设备都可以直接配对 | 界面配对码行右侧「重置」即时轮换 `pairSecret` 与 `pairCode`（旧链接 401），已配对设备令牌不受影响；重置后重新收藏新固定链接即可 |
| 快传重启后端口跳到 17891，手机书签失效 | 17890 被其它程序占用时 `bind_listener` 会自动顺延端口 | 保持 17890 不被其它程序占用（或重启占用者）；界面与状态会显示实际端口，手机重新打开新端口固定链接即可 |

## 9. 数据与调试

- 数据目录：`%APPDATA%\com.quicktoolbox.desktop\`
  - `data.json`：设置（含 `hotkey / screenshotHotkey / autoStart / releaseOnHide / favoritePlugins`）、剪贴板历史、备忘录、翻译历史、置顶窗位置、快传状态（`enabled / port / devices / inbox / outbox / relayUrl / relayKey / pairSecret / pairCode`；`relayKey`、`pairSecret` 只在本机保存且不回传前端）
  - `images\<itemId>.png`：剪贴板图片原图（截屏复制 / 钉桌面也会写入）
- 快传文件目录：`D:\QuickToolbox\QuickShare\files\<itemId>.<ext>`（存在 `D:\QuickToolbox` 时；否则 `%APPDATA%\com.quicktoolbox.desktop\quickshare\files`；可用 `QUICKTOOLBOX_QUICKSHARE_DIR` 覆盖）；`data.json` 里保存文件名 / 路径 / 大小 / 来源设备等元数据；删除条目或清空已读/发件箱时同步删文件
- 快传局域网服务默认 `0.0.0.0:17890`（占用时顺延 10 个端口），仅展示私有 IPv4，优先物理 Wi-Fi / 以太网，存在物理网卡时隐藏 VMware / 虚拟网桥地址；v0.9.0 起同时通过 `mdns-sd`（0.23）注册 `_quicktoolbox._tcp.local.` 与 `quicktoolbox.local` A 记录（虚拟网卡地址由 mdns-sd 按查询来源接口回应），服务停止 / 应用退出时关闭广播；固定配对凭证 `pairSecret`（64hex）与 `pairCode`（6 位）存 `data.json.quickshare`，首次状态查询时生成；手机页 `localStorage['qt_share_session_v1']` 保存会话（固定域名 origin 下 IP 变化不丢）
- 远程中转：中转站地址与密钥保存在 `data.json` 的 `quickshare.relayUrl / relayKey`；本地调试 `node relay/dev-server.mjs --port 17999 --key my-secret`（内存存储，退出清空，默认 TTL 24h / 最大 48h，单文件 50 MB、文本 256 KB、每房间 60 条）；Cloudflare 部署见 `relay/README.md`；客户端每轮约 1.2 秒轮询，过期房间返回 410 后自动从本地移除并显示错误；远端条目在收件后立即删除，刷新 / 停用 / 停止快传也会删除远端房间
- 汇率转换：无需 API Key，后端内存缓存 `HashMap<base, (Instant, CurrencyRates)>`（10 分钟 TTL，进程退出清空）；前端 `localStorage` 键 `qt-currency-rates-v1`（最近 8 个基准货币，单条含 `base / rates / updatedAt / fetchedAt / provider / cached / stale`）与 `qt-currency-history`（最近 8 条换算记录）；数据源为 `https://open.er-api.com/v6/latest/{BASE}`、`https://api.frankfurter.app/latest?from={BASE}`、`https://cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@latest/v1/currencies/{base}.json`，仅基准货币代码随 URL 发出，金额与换算历史不会离开本机
- 截屏缓存（v0.6.1 起）：冻结帧以快速 PNG（fdeflate Fast + Up 滤波）常驻 `ShotSession.frames` 内存，经 `qtshot://<token>/mon<idx>.png` 回传，不再写 `%TEMP%\quicktoolbox-shot`；会话结束 / 取消时随 `SESSION` 释放。若旧版本残留过 `%TEMP%\quicktoolbox-shot`，可直接删除
- 截屏默认保存目录：系统「图片」目录下的 `QuickToolbox\Screenshots`（若存在 `D:\QuickToolbox` 便携目录则优先其 `Screenshots` 子目录；可用 `QUICKTOOLBOX_SCREENSHOT_DIR` 指定；文件名 `QuickShot_YYYYMMDD_HHMMSS.png`，可在工作台「打开目录」）
- 开机自启注册表：`HKCU:\Software\Microsoft\Windows\CurrentVersion\Run` 值名 `QuickToolbox`，值为 `"<exe 路径>" --autostart`（与 `data.json` 的 `autoStart` 应保持一致；测试时先备份用户真实数据目录）
- 重置数据：退出程序后删除整个数据目录即可
- 查看/修改数据前先退出程序，避免内存数据覆盖文件（程序退出时会原子写回）