# Dally

Small puzzle and card games built once and run everywhere. Open source, free, and with no ads, from [We Deftly](https://wedeftly.com).

The game logic is written in Rust and compiled to WebAssembly. The UI is a lightweight TypeScript web app. [Tauri](https://tauri.app) wraps it as a native app for macOS, Windows, Linux, Android and iOS.

```
crates/
  rng/           Small seedable random number generator the cores share
  minesweeper/   Pure-Rust game core: Tatham's no-guess generator + solver, game state, tests
  sudoku/        Pure-Rust game core: graded generator, explaining solver, game state, tests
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
  - No timer, scores or best times.
- **Keyboard.** Arrow keys move, Space/Enter reveals, F flags or toggles flag mode, U or ⌘Z undoes, H gives a hint, N starts a new game.

## Sudoku

- **Generation.** `crates/sudoku/src/{solver,generator}.rs` is Dally's own. The solver uses the techniques a person would, easiest first, and never guesses. The generator fills a grid, then takes digits away in symmetric pairs for as long as the solver can still finish. Every puzzle has one solution, and you can reach it by logic.
- **Levels.** A puzzle's level is the hardest technique it needs, not how many digits it starts with.
  - Easy: finding the one place a digit can go.
  - Medium: also finding squares where only one digit fits.
  - Hard: locked digits, pairs and triples.
  - Expert: X-wing, swordfish, XY-wing or XYZ-wing.
- **Play.**
  - Pick a square, then a digit. Or pick the digit first (with no square selected, or by holding it down), then tap each square it goes in. There's no mode to switch.
  - Click the selected square to switch notes on or off, and once more to unselect it and leave notes off. Esc or a click outside the board also clears the selection.
  - Drag across squares, or use Shift with the arrow keys, to select several. Digits then go in as notes.
  - Placing a digit clears it from the notes it rules out. Erasing a digit brings back the notes that were under it.
  - Undo and redo are unlimited, cover every action including Start over, and survive closing the app.
  - Hint works in steps: where to look, then why, then it makes the move if you ask. It points out a wrong digit before anything else.
  - Check says whether anything placed so far is wrong. Nothing is checked unless you ask, though repeated digits in a row, column or box are marked.
  - Starting a new puzzle by accident is fine: Go back returns to the old one, until you start on the new one.
  - Options cover the highlighting, automatic note clearing and which side the keypad sits on.
- **Nothing is counted.** There's no timer, score, streak, mistake limit or history of finished puzzles. The only things stored are the puzzle you're on and your options.
- **Keyboard.** Arrow keys move, 1–9 fills, Shift+1–9 adds a note, Space switches notes on or off, Backspace erases, A fills in all notes, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, C checks, N starts a new puzzle, Esc clears the selection.

## Themes

Dally has five colour themes, each with light and dark modes: Dalliance (the default), Amethyst, Ember, Ocean and Sage. They come from Revere's theme kit. Each theme is a CSS palette in `web/src/themes/`, keyed by `data-theme` and `data-mode` on `<html>`. `web/src/style.css` maps that palette onto Dally's own tokens. `web/src/theme.ts` saves the player's choice (theme, plus Auto, Light or Dark) and applies it. You pick it on the home screen.

## Adding a game

1. Add a core crate in `crates/<game>`, with tests.
2. Wrap it in `crates/wasm/src/lib.rs`.
3. Add a screen in `web/src/games/<game>.ts`.
4. Add a route in `web/src/main.ts` and a card in `web/src/home.ts`.

## Acknowledgements

Dally owes a great deal to [Simon Tatham's Portable Puzzle Collection](https://www.chiark.greenend.org.uk/~sgtatham/puzzles/). Its games and algorithms are a major source for Dally. Minesweeper's no-guess generator and solver are a direct port of its `mines.c`. Files ported from the collection say so at the top and keep its copyright notice. The collection is © 2004–2024 Simon Tatham and contributors, used under the MIT licence; its full licence text is in [THIRD_PARTY_LICENCE-puzzles.txt](THIRD_PARTY_LICENCE-puzzles.txt). Simon Tatham hasn't reviewed or endorsed Dally.

## Licence

Dally's code is released under the [MIT licence](LICENSE), © 2026 We Deftly LLC, except for:

- **The We Deftly house theme.** When it's added, it will live in `web/src/themes/wedeftly/`, with its own notice. All rights reserved by We Deftly LLC. Dally's default theme is MIT-licensed, so the project builds and runs without the house theme.
- **Names and logos.** "We Deftly", "Dally" and their logos are trademarks of We Deftly LLC. The MIT licence covers the code, not the names. If you publish a modified version, please give it a different name and icon.
- **Third-party material,** which keeps its own licence. This includes the code ported from Simon Tatham's collection (MIT, see above) and any fonts that get bundled (SIL Open Font License).
