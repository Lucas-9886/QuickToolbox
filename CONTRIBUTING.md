# 参与贡献

感谢你愿意一起把 QuickToolbox 做得更好！无论是修 Bug、补文档、提新工具，还是分享使用体验，都欢迎。

## 提交 Issue

- **Bug 反馈**：请说明系统版本（Windows 10/11）、QuickToolbox 版本、复现步骤、期望行为与实际行为；涉及界面问题时附截图更好。
- **新功能 / 新工具**：先描述使用场景与核心交互，确认符合「本地优先、轻量、键盘友好」的产品方向。
- 请不要在 Issue 中粘贴真实的剪贴板 / 备忘录隐私数据。

## 提交 Pull Request

1. Fork 仓库并从 `main` 创建分支：`feat/<name>` 或 `fix/<name>`。
2. 开发前先读 `docs/ARCHITECTURE.md` 与 `docs/DEV_GUIDE.md`；新增插件严格按 `docs/ADD_PLUGIN.md` 执行。
3. 不引入遥测、不上传用户数据、不默认依赖外部 CDN / 字体；非必要不新增第三方依赖。
4. 视觉保持 Aurora Glass 设计语言：优先复用 `src/styles/global.css` 的变量与公共类，组件私有样式写 `<style scoped>`。
5. 本地检查必须全部通过：

   ```powershell
   npm run typecheck
   .\scripts\check.ps1
   ```

6. 提交信息建议遵循 Conventional Commits（如 `feat: 新增正则测试插件`、`fix: 修复灯箱缩放抖动`），一个 PR 聚焦一件事。
7. 若改动用户可见行为，请同步更新 `README.md` / `CHANGELOG.md`；涉及架构决策时同步 `docs/ARCHITECTURE.md`。

## 用 AI 开发新工具

可以直接让 AI 编码助手按 `docs/ADD_PLUGIN.md` 第 6 节的提示词接入开发，并在 PR 中注明使用了大模型辅助。请对 AI 生成的代码进行人工审查，确认没有引入网络上报、危险命令或无关改动。

## 许可

提交贡献即表示你同意以 [MIT License](LICENSE) 授权你的贡献。