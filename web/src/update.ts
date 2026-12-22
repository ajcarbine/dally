// Gets the newest version of the web app (web/service-worker.js). The native apps
// come with their files, and the dev server has no worker, so neither shows this.
import { icons } from "./icons";

type State = "idle" | "checking" | "current" | "failed" | "ready" | "updating";

const TEXT: Partial<Record<State, string>> = {
  checking: "Checking",
  current: "Up to date",
  failed: "Couldn't check",
  updating: "Updating",
};

let registration: ServiceWorkerRegistration | undefined;
let state: State = "idle";
let stale = false;
let paint = () => {};

function set(next: State) {
  state = next;
  paint();
}

/** A newer version has taken over, so this page should reload once no game is open. */
export const isStale = () => stale;

/** Browsers allow this only over https or on localhost; elsewhere it quietly fails. */
export async function startUpdates(onHome: () => boolean) {
  if (!import.meta.env.PROD || !("serviceWorker" in navigator) || "__TAURI_INTERNALS__" in window) return;
  const workers = navigator.serviceWorker;
  // On the first visit a worker takes over too, but with the version already open.
  let controlled = workers.controller !== null;
  workers.addEventListener("controllerchange", () => {
    if (controlled) {
      stale = true;
      if (onHome()) location.reload();
    }
    controlled = true;
  });
  try {
    registration = await workers.register("/sw.js");
  } catch {
    return;
  }
  if (registration.waiting) state = "ready";
  registration.addEventListener("updatefound", () => {
    // A failed background download is tried again next time.
    downloaded().catch(() => {});
  });
  // An installed app can stay open for days, so look again whenever it's brought back.
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) registration?.update().catch(() => {});
  });
  paint();
}

/** Wait for the version being downloaded, if any. Returns whether one is ready to use. */
async function downloaded(): Promise<boolean> {
  const worker = registration?.installing;
  // With nothing active yet, this is the first visit's own download.
  if (worker && registration?.active) {
    await new Promise<void>((done) => {
      const settled = () => worker.state !== "installing" && done();
      worker.addEventListener("statechange", settled);
      settled();
    });
    if (worker.state === "redundant") throw new Error("Download failed");
  }
  if (!registration?.waiting) return false;
  if (state !== "updating") set("ready");
  return true;
}

function apply() {
  set("updating");
  registration?.waiting?.postMessage("update");
}

async function check() {
  if (state === "checking" || state === "updating") return;
  if (registration?.waiting) return apply();
  set("checking");
  try {
    await registration?.update();
    if (await downloaded()) apply();
    else set("current");
  } catch {
    set("failed");
  }
}

export const updateHtml = `<div class="update" hidden><span role="status"></span><button class="btn"></button></div>`;

export function bindUpdate(root: HTMLElement) {
  const box = root.querySelector<HTMLElement>(".update")!;
  const status = box.querySelector("span")!;
  const button = box.querySelector("button")!;
  // The last answer may be old by now.
  if (state === "current" || state === "failed") state = "idle";
  paint = () => {
    const ready = state === "ready";
    box.hidden = !registration;
    box.classList.toggle("busy", state === "checking" || state === "updating");
    status.textContent = TEXT[state] ?? "";
    button.className = ready ? "btn primary" : "btn ghost";
    button.innerHTML = ready ? "Update" : icons.refresh;
    button.title = ready ? "" : "Check for updates";
    if (ready) button.removeAttribute("aria-label");
    else button.setAttribute("aria-label", "Check for updates");
  };
  button.addEventListener("click", check);
  paint();
}
