import "./style.css";
import { renderHome } from "./home";
import { mountMinesweeper } from "./games/minesweeper";
import { mountSignpost } from "./games/signpost";
import { mountSolitaire } from "./games/solitaire";
import { mountSudoku } from "./games/sudoku";
import { renderLicenses } from "./licenses";
import { initWasm } from "./wasm";
import { initTheme } from "./theme";
import { isStale, startUpdates } from "./update";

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

const path = () => location.hash.replace(/^#\/?/, "");

async function route() {
  // Another tab moved to a newer version while a game was open here.
  if (isStale()) return location.reload();
  unmount?.();
  unmount = null;
  app.replaceChildren();
  switch (path()) {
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
// (web/service-worker.js).
window.addEventListener("load", () => startUpdates(() => path() === ""));
