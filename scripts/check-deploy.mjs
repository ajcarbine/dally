// Checks that a site serves exactly what's in web/dist, and an error for a missing file.
// A new deploy takes a little while to reach everywhere, so it keeps trying for a few
// minutes. CI runs it after each deploy: node scripts/check-deploy.mjs https://dally.wedeftly.com
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const TRIES = 20;
const WAIT = 15_000;

const site = process.argv[2];
if (!site) {
  console.error("Usage: node scripts/check-deploy.mjs <site>");
  process.exit(1);
}
const dist = join(dirname(fileURLToPath(import.meta.url)), "..", "web", "dist");

const get = (path) => fetch(new URL(path, site), { signal: AbortSignal.timeout(30_000) });

/** What's wrong with the site's copy of a file, if anything. */
async function checkFile(file) {
  const response = await get(file === "index.html" ? "/" : `/${file}`);
  const body = Buffer.from(await response.arrayBuffer());
  if (!response.ok) return `status ${response.status}`;
  if (!body.equals(readFileSync(join(dist, file)))) return `not the file that was built (${response.headers.get("content-type")})`;
}

/** A new address each time, so a saved answer can't hide a problem. */
async function checkMissing() {
  const response = await get(`/assets/missing-${Date.now()}.js`);
  await response.arrayBuffer();
  if (response.status !== 404) return `status ${response.status}, not 404`;
  const caching = response.headers.get("cache-control") ?? "";
  if (!caching.includes("no-store")) return `404 can be kept: "${caching}"`;
}

const checks = new Map([["a missing file", checkMissing]]);
for (const entry of readdirSync(dist, { recursive: true, withFileTypes: true })) {
  const file = relative(dist, join(entry.parentPath, entry.name)).split("\\").join("/");
  // Cloudflare reads _headers and 404.html rather than serving them at their own addresses.
  if (entry.isFile() && file !== "_headers" && file !== "404.html") checks.set(file, () => checkFile(file));
}
const total = checks.size;

for (let attempt = 1; ; attempt++) {
  const problems = [];
  await Promise.all(
    [...checks].map(async ([name, check]) => {
      const problem = await check().catch((error) => String(error.cause ?? error));
      if (problem) problems.push(`${name}: ${problem}`);
      else checks.delete(name);
    }),
  );
  if (!problems.length) break;
  console.log(`Try ${attempt} of ${TRIES}:\n  ${problems.sort().join("\n  ")}`);
  if (attempt === TRIES) process.exit(1);
  await sleep(WAIT);
}
console.log(`${site} passed all ${total} checks`);
