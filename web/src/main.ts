import "./style.css";
import { renderHome } from "./home";
import { mountMinesweeper } from "./games/minesweeper";
import { mountSignpost } from "./games/signpost";
import { mountSolitaire } from "./games/solitaire";
import { mountSudoku } from "./games/sudoku";
import { renderLicenses } from "./licenses";
import { initWasm } from "./wasm";
import { initTheme } from "./theme";

initTheme();

// Dally no longer keeps best times; clear any left from earlier versions.
try {
  localStorage.removeItem("dally.minesweeper.best");
} catch {
  // Blocked storage holds nothing to clear.
}

type Unmount = () => void;

const app = document.getElementById("app")!;
let unmount: Unmount | null = null;

async function route() {
  unmount?.();
  unmount = null;
  app.replaceChildren();
  const path = location.hash.replace(/^#\/?/, "");
  switch (path) {
    case "minesweeper":
      await initWasm();
      unmount = mountMinesweeper(app);
      break;
    case "sudoku":
      await initWasm();
      unmount = mountSudoku(app);
      break;
    case "solitaire":
      await initWasm();
      unmount = mountSolitaire(app);
      break;
    case "signpost":
      await initWasm();
      unmount = mountSignpost(app);
      break;
    case "licenses":
      renderLicenses(app);
      break;
    default:
      renderHome(app);
  }
}

// Swallow the browser context menu app-wide (right-click flags mines).
document.addEventListener("contextmenu", (e) => e.preventDefault());
window.addEventListener("hashchange", route);
route();

// The web version keeps its files on the device so it plays offline
// (web/service-worker.js). The native apps ship with theirs, so only browsers ask.
// Browsers allow this only over https or on localhost; elsewhere it quietly fails.
if (import.meta.env.PROD && "serviceWorker" in navigator && !("__TAURI_INTERNALS__" in window)) {
  window.addEventListener("load", () => {
    navigator.serviceWorker.register("/sw.js").catch(() => {});
  });
}
