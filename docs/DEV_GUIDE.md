# 迭代开发手册（DEV_GUIDE）

给下一次继续开发的人 / AI 看的操作手册。先读 `README.md` 了解功能，再读 `docs/ARCHITECTURE.md` 了解设计，然后按本文动手。

## 1. 项目位置与文档地图

| 内容 | 位置 |
| --- | --- |
| 项目根目录（唯一事实来源） | `D:\QuickToolbox` |
| 功能说明 / 使用说明 | `README.md` |
| 架构、窗口模型、命令 / 事件契约、设计决策、插件新增步骤 | `docs/ARCHITECTURE.md` |
| 版本计划 / 待办 | `docs/ROADMAP.md` |
| 版本变更记录 | `CHANGELOG.md` |
| 界面截图 | `docs/screenshots\*.png` |
| 运行时数据（不提交 Git） | `%APPDATA%\com.quicktoolbox.desktop\` |

## 2. 本机开发环境

| 组件 | 位置 | 说明 |
| --- | --- | --- |
| Node.js | `D:\nodejs` | 已加入用户 PATH |
| Rust（rustup / cargo） | `D:\rust\rustup`、`D:\rust\cargo` | 用户环境变量 `RUSTUP_HOME` / `CARGO_HOME` 已持久化 |
| VS 生成工具（MSVC + Windows SDK） | `D:\VSBuildTools`，缓存 `D:\VSBuildToolsCache` | Windows SDK 由微软安装器强制在 C 盘（约 1.68 GB），无法重定向 |
| Git | `D:\CodeTools\Git\cmd\git.exe` | 仓库本地已配置提交身份 |
| 前端依赖 | `D:\QuickToolbox\node_modules` | 不入库 |

> 若在新终端里 `cargo` / `node` 找不到，重开终端或执行 `. .\scripts\dev-env.ps1` 在当前会话加载环境变量。

快捷脚本：

- `scripts/dev-env.ps1`：在当前 PowerShell 会话加载本机 D 盘工具链环境（dot-source：`. .\scripts\dev-env.ps1`）
- `scripts/check.ps1`：一键质量闸门（类型检查 → 前端构建 → Rust 单元测试）

## 3. 日常开发命令

```powershell
cd D:\QuickToolbox

npm run typecheck        # vue-tsc --noEmit（必须 0 错误）
npm run dev              # 仅前端页面（浏览器里看 UI，无 Tauri API，仅供样式调试）
npm run tauri:dev        # 完整开发模式（热更新；会编译 Rust 调试版）

cd src-tauri
cargo check              # 快速编译检查（必须 0 警告）
cargo test --lib         # 单元测试（当前 12 个）
```

完整检查：`.\scripts\check.ps1`（退出码 0 才算通过）。

> 若在受限终端里 `npm` 不可用，可直接用：
> `& "D:\nodejs\node.exe" node_modules\@tauri-apps\cli\tauri.js build`
> 以及 `node_modules\vue-tsc\bin\vue-tsc.js --noEmit`。

## 4. 发布构建与发版步骤

```powershell
cd D:\QuickToolbox
.\scripts\dev-env.ps1        # 可选
npm run tauri:build          # 约 1~2 分钟，生成 exe 与 NSIS 安装包
```

产物：

- 可执行文件：`src-tauri\target\release\quick-toolbox.exe`（约 4.9 MB，便携版，可直接运行）
- 安装包：`src-tauri\target\release\bundle\nsis\QuickToolbox_<version>_x64-setup.exe`（约 1.9 MB，NSIS，currentUser，简体中文 / 英文）

发版检查清单：

1. 更新版本号（三处保持一致）：`package.json`、`src-tauri\Cargo.toml`、`src-tauri\tauri.conf.json`
2. 更新 `CHANGELOG.md`（新增版本段落），勾掉 `docs/ROADMAP.md` 已完成项
3. `.\scripts\check.ps1` 全部通过
4. `npm run tauri:build` 成功，用真机冒烟清单（第 6 节）过一遍
5. Git 提交并打标签：`git tag -a v<version> -m "QuickToolbox <version>"`

## 5. 需求 → 迭代工作流

1. 从 `docs/ROADMAP.md` 选一项（或用户提出的新需求），先在这里记录
2. 涉及数据模型 / 命令 / 事件改动时，同步更新 `docs/ARCHITECTURE.md` 对应契约
3. 改代码：
   - Rust：`src-tauri\src\{store,clipboard,notes,translate,lib}.rs`；纯逻辑写单元测试（`cargo test --lib`）
   - 前端：`src\plugins\<插件>\*View.vue` + `src\plugins\registry.ts` + `src\core\{types,api}.ts`
   - 新增插件严格按 `docs/ARCHITECTURE.md` 第 7 节步骤
4. 跑 `.\scripts\check.ps1`
5. `npm run tauri:build` 后真机验收（第 6 节），改 `CHANGELOG.md`
6. `git add -A && git commit`；截图更新到 `docs\screenshots\`

## 6. 真机冒烟验收清单

> 测试完记得清理：退出程序 → 删除 `%APPDATA%\com.quicktoolbox.desktop`（会清空测试数据）→ 重新启动一次生成干净数据。

- [ ] 启动后进程常驻托盘，**主窗口尚未创建**（`tauri.conf.json` 的 `windows` 为空，首次呼出时才创建）；无 WebView2 进程，单进程 WS ≈ 15 MB / Private ≈ 3.4 MB
- [ ] 复制一段新文字，约 1.5 秒内写入 `data.json`（注意：与当前剪贴板相同的内容会被去重跳过；冷启动后等 ≥ 5 秒再测，避免把启动瞬间剪贴板当基线）
- [ ] 连按两下 `Ctrl`（间隔 160ms 左右）呼出主面板；焦点在面板内时再双击 `Ctrl` 可隐藏；隐藏约 3.2s 后窗口被销毁、WebView2 进程退出，再双击可重新创建呼出（释放后单进程 WS ≈ 28 MB / Private ≈ 7 MB）
- [ ] 连按 `Ctrl+A` 两次不会误触呼出（中间按了其它键应取消双击计数）
- [ ] 设置：快捷键录制器可录制 `Ctrl+Alt+K` 等组合键并生效（显示「当前生效」）；预设 chips 可切回「双击 Ctrl / 双击 Alt / 双击 Shift」；组合键被占用时报可读错误且旧方式继续可用
- [ ] 设置：勾选「开机自动启动」保存 → 注册表 `HKCU:\Software\Microsoft\Windows\CurrentVersion\Run` 出现 `QuickToolbox` 值（指向当前 exe）；取消勾选保存 → 值被删除；`data.json` 的 `autoStart` 同步变化
- [ ] 设置：切换翻译引擎时显示对应配置（彩云 Token / 百度 AppID+密钥 / DeepL / 大模型预设）；条数上限、失焦隐藏、隐藏后释放界面保存后立即生效
- [ ] 首页输入关键词：出现匹配条目 + 三个动作行；`Enter` 触发翻译并写入翻译历史；`Esc` 清空 / 收起
- [ ] 插件市场：左侧栏心形图标或托盘「插件市场」进入；点「计算器」爱心 → 首页卡片与左侧栏出现计算器（4 个收藏）；再点灭 → 回到 3 个；「恢复默认」回到 clip/notes/translator；未收藏的小工具仍在市场中可随时加回
- [ ] 剪贴板视图：搜索、类型筛选、收藏、复制、删除、清空
- [ ] 剪贴板图片：复制一张图片 → 出现在「图片」分类；点缩略图打开灯箱 → 滚轮缩放 / 拖动 / 双击 100%·200% → 灯箱内复制与置顶 → `Esc` 只关闭灯箱
- [ ] 悬停条目点「置顶」：生成居中便签窗（`pin-<id>`），拖动 / 缩放正常，总在最前按钮可切换且重开程序后恢复，复制按钮写回剪贴板，关闭后 `data.json` 中对应 pin 被移除
- [ ] 备忘录：新建 → 输入标题与正文 → 底部出现「已保存 HH:mm:ss」，重启后内容仍在
- [ ] 翻译：中→英、英→中自动方向正确，默认 `via 彩云小译`（无代理下也应成功），译文可复制；断网时给出可读错误信息
- [ ] 小工具：首页搜索 `sqrt(2)*3` 出现 `= 4.24264068712` 结果行且 Enter 复制；时间戳 / 编解码 / JSON / 密码生成 页面功能正常（JSON 错误能定位到行、列；密码长度与字符集选项即时生效）
- [ ] 失焦自动隐藏生效（窗口失焦后约 150ms 隐藏；刚呼出后的 600ms 宽限内不会误藏）

## 7. 本机复测 / 自动化注意点

- 用 PowerShell 模拟鼠标、截屏前必须先调用 `SetProcessDPIAware()`；本机 3840×2160 @ 200% 缩放，不声明会坐标偏差 2 倍
- 主窗口逻辑尺寸 920×620（物理 1848×1252），屏幕居中；首次呼出前 `FindWindow("Tauri Window","QuickToolbox")` 找不到窗口属正常；便签窗默认逻辑 360×260
- 主窗口由 Rust 动态创建（`MAIN_LABEL = "main"`），隐藏释放后再次呼出会重建；`tauri.conf.json` 里不要重新加静态窗口，否则会破坏低内存模式
- 默认呼出方式是「双击 Ctrl」（`GetAsyncKeyState` 25ms 轮询）；自动化时 `keybd_event` 需保持按下 ≥ 35ms 再抬起，两次点击间隔约 160ms 最稳。不要用瞬时按下+抬起模拟（可能短于轮询周期）
- `Alt+Space` 在本机被 uTools 占用，不要在测试里假设 `Alt+Space` 是本程序快捷键
- 结束进程不要用 `taskkill` / `Stop-Process`（沙箱里可能挂起），用后台任务里 `$p.Kill()`
- 模拟粘贴中文时用 `Set-Clipboard` + `Ctrl+V`，不要用 `SendKeys`（当前中文输入法会触发候选栏）
- 程序自身日志：临时排查可在 `src-tauri\src\lib.rs` 的窗口命令里写 `%TEMP%\qt-pin-debug.log`，**提交前务必删掉调试日志**

## 8. 已知坑（踩过的）

| 现象 | 根因 | 正确做法 |
| --- | --- | --- |
| 置顶便签窗白屏 / 主界面卡死 | 在同步 Tauri 命令里调用 `WebviewWindowBuilder::build()`，等待主线程事件循环 → 死锁 | 所有创建 / 操作窗口的命令必须是 `async fn`；启动恢复放独立线程延迟执行 |
| 便签窗恢复后识别不到 | 依赖 URL 查询串 | 用窗口 label `pin-<pinId>` 识别 |
| 便签窗大小异常 | 逻辑像素 / 物理像素混用 | `width` / `height` 用逻辑像素；`Resized` 按 `scale_factor` 换算；`x` / `y` 保持物理像素 |
| 首页统计显示旧数据 | 窗口隐藏启动时事件早于页面加载 | 监听窗口聚焦 + `clipboard-changed` 事件刷新 |
| `Alt+Space` 呼出的是 uTools | 快捷键被占用 | 默认 `DoubleCtrl`（不占系统热键）+ 组合键失败回退探测，首页显示实际生效键 |
| 双击 Ctrl 第一次能呼出、之后无反应 / 键盘钩子失联 | `WH_KEYBOARD_LL` 回调超时会被 Windows 静默卸载（且无法感知） | 不要回退到低级键盘钩子；使用现有 `GetAsyncKeyState` 25ms 轮询（`double_tap` 模块）。轮询扫描其它按键时要跳过通用修饰键 VK：`0x10` Shift / `0x11` Ctrl / `0x12` Alt，否则 Ctrl 自己会被当成「其它键」 |
| 隐藏释放窗口后整个程序退出 | 销毁最后一个窗口触发默认退出 | 保留 `RunEvent::ExitRequested` 中的 `prevent_exit()`（仅在 `code.is_none()` 时）；退出走 `app.exit(0)` |
| 首次呼出瞬间就被失焦隐藏 | 新窗口尚未拿到前台焦点 | 保留 `LAST_SHOW_MS` + `mark_shown()` 的 600ms 失焦宽限 |
| 首次构建后找不到主窗口声明 | 已改为按需创建 | 主窗口只在 `create_main_window()` 中动态创建，`tauri.conf.json` 的 `windows` 保持 `[]` |
| NSIS 打包偶发 `拒绝访问 (os error 5)` | 杀毒 / 文件占用瞬时冲突 | 重试一次 `tauri:build` 即可 |

## 9. 数据与调试

- 数据目录：`%APPDATA%\com.quicktoolbox.desktop\`
  - `data.json`：设置（含 `autoStart / releaseOnHide / favoritePlugins`）、剪贴板历史、备忘录、翻译历史、置顶窗位置
  - `images\<itemId>.png`：剪贴板图片原图
- 开机自启注册表：`HKCU:\Software\Microsoft\Windows\CurrentVersion\Run` 值名 `QuickToolbox`（值与 `data.json` 的 `autoStart` 应保持一致；测试时先备份用户真实数据目录）
- 重置数据：退出程序后删除整个数据目录即可
- 查看/修改数据前先退出程序，避免内存数据覆盖文件（程序退出时会原子写回）