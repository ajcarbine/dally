import { defineConfig } from "vite";

// The web app lives in web/; Tauri loads web/dist (or the dev server).
export default defineConfig({
  root: "web",
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { outDir: "dist", emptyOutDir: true, target: "es2022" },
});
