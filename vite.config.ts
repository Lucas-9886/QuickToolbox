import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import { fileURLToPath, URL } from "node:url";

// Tauri 2 前端构建配置
// 参考：https://v2.tauri.app/start/frontend/vite/
export default defineConfig(async () => ({
  plugins: [vue()],

  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
    },
  },

  // 防止 Vite 清除 Tauri 窗口的报错信息
  clearScreen: false,

  server: {
    // Tauri 期望固定端口，端口被占用时直接报错而不是自动切换
    port: 1420,
    strictPort: true,
    host: false,
    watch: {
      // 不要监听 Rust 源码目录
      ignored: ["**/src-tauri/**"],
    },
  },

  // 生产环境去掉资源路径前缀，适配 Tauri 内嵌 WebView
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari13",
    minify: !process.env.TAURI_ENV_DEBUG ? "esbuild" : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
}));
