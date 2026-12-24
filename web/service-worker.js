// Dally's service worker. It keeps every file of one build on the device, so the
// games play with no connection once the site has been opened. The build
// (vite.config.ts) fills in VERSION and FILES and writes this out as /sw.js. FILES
// has each file's address and the hash of its contents.

const VERSION = "__DALLY_VERSION__";
const FILES = __DALLY_FILES__;
const CACHE = `dally-${VERSION}`;

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches
      .open(CACHE)
      // Skip the browser's own cache, and check each file's hash. Just after a deploy the
      // site can still answer with an old file. Then nothing is saved, and the browser
      // tries again later.
      .then((cache) =>
        cache.addAll(
          Object.entries(FILES).map(([url, integrity]) => new Request(url, { cache: "reload", integrity })),
        ),
      ),
  );
  // No skipWaiting() here: a newer build waits until no page is using this one, or
  // until someone asks for it on the home screen (web/src/update.ts).
});

self.addEventListener("message", (event) => {
  if (event.data === "update") self.skipWaiting();
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys.filter((key) => key.startsWith("dally-") && key !== CACHE).map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (event) => {
  const request = event.request;
  if (request.method !== "GET" || new URL(request.url).origin !== location.origin) return;
  // Every page is index.html, saved as "/": the games route on the URL's #hash.
  const key = request.mode === "navigate" ? "/" : request;
  event.respondWith(
    caches
      .open(CACHE)
      .then((cache) => cache.match(key))
      .then((cached) => cached ?? fetch(request)),
  );
});
