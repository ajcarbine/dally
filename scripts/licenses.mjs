// Writes web/public/licenses.txt: the licenses of Dally and of everything compiled into it.
// The app shows it under Licenses. Under `tauri build` it also covers the native shell's
// libraries for the platform being built.
import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (...path) => readFileSync(join(root, ...path), "utf8");

const mit = (holder) => `MIT License

Copyright (c) ${holder}

${read("LICENSE").split("\n").slice(4).join("\n")}`;

/** Every crate compiled into `name` for one platform. Macros only run while building. */
function crates(name, platform) {
  const args = ["metadata", "--format-version", "1", "--locked", "--filter-platform", platform];
  const { packages, resolve } = JSON.parse(execFileSync("cargo", args, { cwd: root, maxBuffer: 1 << 28 }));
  const byId = new Map(packages.map((p) => [p.id, p]));
  const deps = new Map(resolve.nodes.map((n) => [n.id, n.deps]));
  const isMacro = (p) => p.targets.some((t) => t.kind.includes("proc-macro"));
  const seen = new Set();
  const queue = packages.filter((p) => p.name === name && !p.source).map((p) => p.id);
  for (const id of queue) {
    if (seen.has(id)) continue;
    seen.add(id);
    for (const d of deps.get(id)) {
      if (d.dep_kinds.some((k) => k.kind === null) && !isMacro(byId.get(d.pkg))) queue.push(d.pkg);
    }
  }
  // Those without a source are Dally's own.
  return [...seen].map((id) => byId.get(id)).filter((p) => p.source);
}

/** The license texts a crate comes with. Where it offers a choice, take MIT. */
function ownTexts(p) {
  const dir = dirname(p.manifest_path);
  let files = readdirSync(dir, { withFileTypes: true })
    .filter((f) => f.isFile() && /^(un)?licen[cs]e|^copying|^notice/i.test(f.name))
    .map((f) => f.name)
    .sort();
  if (!/ AND /.test(p.license ?? "")) {
    const chosen = files.filter((f) => /mit/i.test(f));
    if (chosen.length) files = chosen;
  }
  return files.map((f) => readFileSync(join(dir, f), "utf8"));
}

function texts(p, all) {
  const own = ownTexts(p);
  if (own.length) return own;
  // Some crates leave the file out. Use their sibling's, or the standard text they name.
  const sibling = all.find((q) => q !== p && q.repository && q.repository === p.repository && ownTexts(q).length);
  if (sibling) return ownTexts(sibling);
  if (/\bMIT\b/.test(p.license ?? "")) return [mit(p.authors.join(", ") || `the ${p.name} authors`)];
  const same = all.find((q) => q !== p && q.license === p.license && ownTexts(q).length);
  if (same) return ownTexts(same);
  throw new Error(`No license text found for ${p.name} ${p.version} (${p.license})`);
}

const native = process.env.TAURI_ENV_TARGET_TRIPLE;
const platforms = native === "universal-apple-darwin" ? ["aarch64-apple-darwin", "x86_64-apple-darwin"] : native ? [native] : [];
const found = [crates("dally-wasm", "wasm32-unknown-unknown"), ...platforms.map((t) => crates("dally-app", t))].flat();
const libraries = [...new Map(found.map((p) => [p.id, p])).values()].sort((a, b) => a.name.localeCompare(b.name));

// Many crates share a text word for word, so list them together above it.
const groups = new Map();
const add = (name, text) => {
  const tidy = text.replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "").replace(/^\n+|\n+$/g, "");
  groups.set(tidy, [...(groups.get(tidy) ?? []), name]);
};
add("The Rust standard library", mit("The Rust Project Contributors"));
add("Vite", read("node_modules/vite/LICENSE.md").split(/^# Licenses of bundled/m)[0]);
for (const p of libraries) {
  // The MPL asks that people be told where the source is.
  const source = /MPL/.test(p.license ?? "") ? ` (source: https://crates.io/crates/${p.name}/${p.version})` : "";
  for (const text of texts(p, libraries)) add(`${p.name} ${p.version}${source}`, text);
}

const rule = "=".repeat(40);
const section = (title, text) => `${rule}\n${title}\n${rule}\n\n${text.trim()}\n`;
const out = [
  section("Dally", read("LICENSE")),
  section("Dally's card backs", read("web/src/card-backs/LICENSE")),
  section("Dally's face cards and aces", read("web/src/card-fronts/LICENSE")),
  section("Dally's bubbles", read("web/src/bubble-sets/LICENSE")),
  section("Dally's lights", read("web/src/lights/LICENSE")),
  section("Dally's blocks", read("web/src/blocks/LICENSE")),
  section("Dally's Mancala boards and stones", read("web/src/stones/LICENSE")),
  section("Dally's Mahjong tiles", read("web/src/tiles/LICENSE")),
  section("Dally's pinball tables", read("web/src/tables/LICENSE")),
  section("Dally's icon", read("src-tauri/icons/LICENSE")),
  section("Card recordings", read("web/src/card-sounds/LICENSE")),
  section("Simon Tatham's Portable Puzzle Collection (Minesweeper's and Signpost's generators and solvers)", read("THIRD_PARTY_LICENSE-puzzles.txt")),
  ...[...groups].map(([text, names]) => section(names.join("\n"), text)),
].join("\n");

mkdirSync(join(root, "web/public"), { recursive: true });
writeFileSync(join(root, "web/public/licenses.txt"), out);
console.log(`Licenses: ${libraries.length} libraries, ${Math.round(Buffer.byteLength(out) / 1024)} kB`);
