import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { defineConfig, type Plugin } from "vite";

// The web app lives in web/; Tauri loads web/dist (or the dev server).
export default defineConfig({
  root: "web",
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { outDir: "dist", emptyOutDir: true, target: "es2022" },
  plugins: [serviceWorker()],
});

/**
 * Writes dist/sw.js from web/service-worker.js, filled in with every file in the
 * build and a version that changes whenever any of them does.
 */
function serviceWorker(): Plugin {
  let root = "";
  let outDir = "";
  return {
    name: "dally-service-worker",
    apply: "build",
    configResolved(config) {
      root = config.root;
      outDir = resolve(config.root, config.build.outDir);
    },
    writeBundle() {
      // Cloudflare's headers file isn't served, and the worker doesn't keep itself.
      const paths = walk(outDir)
        .map((file) => relative(outDir, file).split("\\").join("/"))
        .filter((path) => path !== "_headers" && path !== "sw.js")
        .sort();
      const hash = createHash("sha256");
      for (const path of paths) hash.update(path).update(readFileSync(join(outDir, path)));
      // index.html is saved as "/", the address Cloudflare serves it at.
      const urls = paths.map((path) => (path === "index.html" ? "/" : `/${path}`));
      const source = readFileSync(join(root, "service-worker.js"), "utf8")
        .replace("__DALLY_VERSION__", hash.digest("hex").slice(0, 16))
        .replace("__DALLY_FILES__", JSON.stringify(urls, null, 2));
      writeFileSync(join(outDir, "sw.js"), source);
    },
  };
}

function walk(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory() ? walk(join(dir, entry.name)) : [join(dir, entry.name)],
  );
}
