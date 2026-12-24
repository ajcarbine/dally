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
      // Cloudflare's headers file and error page aren't part of the app, and the worker
      // doesn't keep itself.
      const paths = walk(outDir)
        .map((file) => relative(outDir, file).split("\\").join("/"))
        .filter((path) => !["_headers", "404.html", "sw.js"].includes(path))
        .sort();
      const hash = createHash("sha256");
      const files: Record<string, string> = {};
      for (const path of paths) {
        const contents = readFileSync(join(outDir, path));
        hash.update(path).update(contents);
        // index.html is saved as "/", the address Cloudflare serves it at.
        const url = path === "index.html" ? "/" : `/${path}`;
        files[url] = `sha256-${createHash("sha256").update(contents).digest("base64")}`;
      }
      const source = readFileSync(join(root, "service-worker.js"), "utf8")
        .replace("__DALLY_VERSION__", hash.digest("hex").slice(0, 16))
        .replace("__DALLY_FILES__", JSON.stringify(files, null, 2));
      writeFileSync(join(outDir, "sw.js"), source);
    },
  };
}

function walk(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory() ? walk(join(dir, entry.name)) : [join(dir, entry.name)],
  );
}
