# Dally

Small puzzle and card games built once and run everywhere. The game logic is written in Rust and compiled to WebAssembly. The UI is a lightweight TypeScript web app. [Tauri](https://tauri.app) wraps it as a native app for macOS, Windows, Linux, Android and iOS.

```
crates/
  minesweeper/   Pure-Rust game core: Tatham's no-guess generator + solver, game state, tests
  wasm/          wasm-bindgen bindings (one thin wrapper per game)
web/             Vite + TypeScript UI (no framework); loads the .wasm
  src/games/     One module per game screen
src-tauri/       Native shell (bundles web/dist into a desktop/mobile app)
```

The same `.wasm` runs in every target: browsers, and the system WebView that Tauri uses (WKWebView on Apple platforms, WebView2 on Windows, Android System WebView).

## Prerequisites

- Rust with the WASM target: `rustup target add wasm32-unknown-unknown`
- `wasm-bindgen-cli` **0.2.130** (must match the crate): `cargo install wasm-bindgen-cli --version 0.2.130`
- Node 20+, then `npm install`

## Running

```bash
npm run dev            # web, at http://localhost:5173
npm test               # Rust core tests
npm run build          # production web build → web/dist
npm run tauri dev      # macOS desktop app with hot reload
npm run tauri build    # macOS .app / .dmg
```

### Android

Install Android Studio (SDK and NDK), set `ANDROID_HOME` and `NDK_HOME`, then:

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
npm run tauri android init
npm run tauri android dev
```

### iOS

This needs the full Xcode app, not just the Command Line Tools:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
npm run tauri ios init
npm run tauri ios dev
```

## Minesweeper

- **Generation.** `crates/minesweeper/src/{solver,generator}.rs` is a port of `minesolve`, `mineperturb` and `minegen` from Simon Tatham's Portable Puzzle Collection (`mines.c`). Mines are placed on the first click, away from it. Whenever the solver gets stuck, the generator moves mines around and tries again. The result is a board you can solve from the first click without ever guessing. The tests check this on hundreds of Easy, Medium and Hard boards.
- **Changes from the original.**
  - The RNG is xoshiro256** instead of SHA-1, so game IDs aren't interchangeable with Tatham's.
  - The "backwards compatibility" set sorting was dropped.
  - A loop-variable bug in the partial-fill branch of `mineperturb` is fixed.
- **Play.**
  - Click or tap to reveal. Right-click or long-press to flag. Tapping a satisfied number opens its neighbours (chording).
  - Flag mode makes taps place flags.
  - Undo works even after hitting a mine, as in Tatham's version.
  - Hint uses the solver to point at a square you can prove is safe.
  - Games are saved automatically and resume when you come back.
  - Best times only count runs with no hints and no undos after a mine.
- **Keyboard.** Arrow keys move, Space/Enter reveals, F flags or toggles flag mode, U or ⌘Z undoes, H gives a hint, N starts a new game.

## Adding a game

1. Add a core crate in `crates/<game>`, with tests.
2. Wrap it in `crates/wasm/src/lib.rs`.
3. Add a screen in `web/src/games/<game>.ts`.
4. Add a route in `web/src/main.ts` and a card in `web/src/home.ts`.

## Licence

Dally's own licence hasn't been chosen yet. The Minesweeper generator and solver come from Simon Tatham's Portable Puzzle Collection, © 2004–2024 Simon Tatham and contributors, used under the MIT licence. See [THIRD_PARTY_LICENCE-puzzles.txt](THIRD_PARTY_LICENCE-puzzles.txt).
