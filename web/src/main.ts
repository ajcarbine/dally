import "./style.css";
import { initAppearance } from "./appearance";
import { GAMES } from "./games";
import { renderHome } from "./home";
import { renderLicenses } from "./licenses";
import { initWasm } from "./wasm";
import { initSound } from "./sound";
import { initTheme } from "./theme";
import { isStale, startUpdates } from "./update";

initTheme();
initSound();
initAppearance();

// Dally no longer keeps best times; clear any left from earlier versions.
try {
  localStorage.removeItem("dally.minesweeper.best");
} catch {
  // Blocked storage holds nothing to clear.
}

type Unmount = () => void;

const app = document.getElementById("app")!;
let unmount: Unmount | null = null;

const path = () => location.hash.replace(/^#\/?/, "");

async function route() {
  // Another tab moved to a newer version while a game was open here.
  if (isStale()) return location.reload();
  unmount?.();
  unmount = null;
  app.replaceChildren();
  const game = GAMES.find((g) => g.id === path());
  if (game) {
    await initWasm();
    unmount = game.mount(app);
  } else if (path() === "licenses") {
    renderLicenses(app);
  } else {
    renderHome(app);
  }
}

// Swallow the browser context menu app-wide (right-click flags mines).
document.addEventListener("contextmenu", (e) => e.preventDefault());
window.addEventListener("hashchange", route);
route();

// The web version keeps its files on the device so it plays offline
// (web/service-worker.js).
window.addEventListener("load", () => startUpdates(() => path() === ""));
