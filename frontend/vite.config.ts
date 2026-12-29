import { defineConfig } from "vite";

// Tauri 2 expects the dev server on http://localhost:1420
// (see desktop/tauri-app/tauri.conf.json `devUrl`).
export default defineConfig({
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
  },
  preview: {
    port: 1420,
    strictPort: true,
  },
  build: {
    target: "es2022",
    sourcemap: false,
    // Panel chunks land in PHASE-06/07; the shell chunk stays small.
    chunkSizeWarningLimit: 600,
  },
});
