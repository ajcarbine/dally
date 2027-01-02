# Dally

Small puzzle and card games built once and run everywhere. Open source, free, and with no ads, from [We Deftly](https://wedeftly.com).

The game logic is written in Rust and compiled to WebAssembly. The UI is a lightweight TypeScript web app. [Tauri](https://tauri.app) wraps it as a native app for macOS, Windows, Linux, Android, and iOS.

```
crates/
  rng/           Small seedable random number generator the cores share
  minesweeper/   Pure-Rust game core: Tatham's no-guess generator + solver, game state, tests
  sudoku/        Pure-Rust game core: graded generator, explaining solver, game state, tests
  solitaire/     Pure-Rust game core: rules for seven games, solvers, game state, tests
  signpost/      Pure-Rust game core: Tatham's generator + solver, game state, tests
  windfall/      Pure-Rust game core: bubble shooter board, exact aiming, power-ups, hints, game state, tests
  rubble/        Pure-Rust game core: brick breaker motion, board generator, game state, tests
  corral/        Pure-Rust game core: ball and wall motion, filling, game state, tests
  unruly/        Pure-Rust game core: generator and explaining solver for two or three colors, game state, tests
  loopy/         Pure-Rust game core: 18 tilings, generator and explaining solver, game state, tests
  lightup/       Pure-Rust game core: generator and explaining solver, game state, tests
  whittle/       Pure-Rust game core: generator and explaining solver, game state, tests
  unequal/       Pure-Rust game core: generator and explaining solver, game state, tests
  mahjong/       Pure-Rust game core: shapes, dealing, solver, game state, tests
  bridges/       Pure-Rust game core: generator and explaining solver, game state, tests
  galaxies/      Pure-Rust game core: generator and explaining solver, game state, tests
  shimmy/        Pure-Rust game core: making boards, shortest ways out, game state, tests
  tricks/        Pure-Rust game core: Hearts and Spades rules, computer players, game state, tests
  mancala/       Pure-Rust game core: sowing and capturing, computer player, game state, tests
  tumble/        Pure-Rust game core: matching, power-ups, levels and their goals, hints, game state, tests
  pinball/       Pure-Rust game core: ball, flippers, and kicks, tables read from text, points and jobs, game state, tests
  wasm/          wasm-bindgen bindings (one thin wrapper per game)
web/             Vite + TypeScript UI (no framework); loads the .wasm
  src/games/     One module per game screen, and the list of games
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

### On the web

The web version is at [dally.wedeftly.com](https://dally.wedeftly.com), on Cloudflare Pages. Each push to `main` deploys there once the tests and the web build pass (`.github/workflows/ci.yml`). To run that again with no new commit, for example after a failed deploy, open Actions → CI → Run workflow, and pick `main`. `wrangler.toml` names the Pages project, and `web/public/_headers` sets its headers.

- **Offline.** After one visit, the web version plays with no connection. `web/service-worker.js` saves every file of the build on the device, and the build fills in the list of files and their hashes (`vite.config.ts`). If any file doesn't match its hash, none are saved, and the browser tries again later. A new deploy downloads in the background and takes over once every Dally tab or window has been closed, so a game in progress never changes underneath you.
- **Updating.** Dally looks for a new deploy each time it's opened or brought back to the front. Once one has downloaded, the home screen shows an Update button that switches to it right away. Until then, the button there checks for one, then downloads it and switches. A game open in another tab stays as it is until you leave it. Saved games and options are kept (`web/src/update.ts`).
- **Https.** Offline play and updates only work over https or on `localhost`, so not on the dev server reached over Wi-Fi.
- **Missing files.** `web/public/404.html` makes Cloudflare answer with an error. Without it, Cloudflare sends the home page in place of any missing file, and caches can keep that. Files in `/assets/` also stay out of Cloudflare's cache for the domain, since a bad copy there could last a year. Pages has a cache of its own, and browsers still keep the files.
- **Installing.** Chrome on Android offers to install Dally, and "Add to Home Screen" works on iPhone. Either way it opens full screen, like an app. The icons in `web/public/icons/` are made by `src-tauri/icons/src/build.sh`, along with every other platform's.
- **Trying a build the way Cloudflare serves it,** headers and offline play included:

  ```bash
  npm run build
  npx wrangler@4.176.0 pages dev   # http://localhost:8788
  ```

  To try it on an Android phone over USB, run `adb reverse tcp:8788 tcp:8788`, then open `localhost:8788` in Chrome on the phone.

Setting up deploys, once:

1. Log in with `npx wrangler@4.176.0 login`, then create the project with `npx wrangler@4.176.0 pages project create dally --production-branch main`.
2. In the Cloudflare dashboard, make an API token with only the **Cloudflare Pages: Edit** permission, for this one account. A Pages token can deploy to every Pages project in the account, so keep it nowhere but the next step.
3. On GitHub, under Settings → Environments, add an environment named `production`. Set its deployment branches to selected branches, and add `main`. Then add the token and the account ID to it as the secrets `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`. Kept there, rather than as repository secrets, only a run on `main` can read them.
4. In the Cloudflare dashboard, open Workers & Pages → dally → Custom domains, and add `dally.wedeftly.com`.

After each deploy, CI checks that the site serves every file exactly as built, and an error for a missing one (`scripts/check-deploy.mjs`). It keeps trying for about five minutes, since a deploy takes a little while to reach everywhere. If it fails, the deploy has still gone out. The check runs from one place, so it can't rule out a problem somewhere else.

If the site loads without its styles, or that check fails:

1. Run `node scripts/check-deploy.mjs https://dally.wedeftly.com` to see which files are wrong. It compares the site with `web/dist`, so run `npm run build` on the deployed commit first. Files can also differ if your Rust or Node version isn't the one CI used.
2. In the Cloudflare dashboard, open the domain, then Caching → Configuration → Custom Purge, and purge the URL of each wrong file.
3. Reload with Ctrl+Shift+R, or Cmd+Shift+R on a Mac.
4. If a normal reload breaks it again, the bad copy was saved for offline play. The next deploy replaces it. Don't clear the site's data, since that erases saved games.

The deploy job pins Wrangler to an exact version, so a new release never runs with the token before someone has chosen it. To update it, change the version in `.github/workflows/ci.yml` and here.

## Home screen

- Games are in alphabetical order. Pin a game to keep it at the top, in alphabetical order with any others you've pinned.
- Show all the games, or only the Arcade, Puzzle, or Table ones. Table is for cards, tiles, and board games. Your choice lasts until Dally is closed or reloaded, then it starts at All again.
- On phones, cards are two to a row.
- Pictures change with the theme. Windfall's and Tumble's also show critters or bubbles, whichever is set in that game's options.
- Games still being worked on are in beta, and have a "Beta" tag. They're hidden until you turn on Beta games, below the list. When no game is in beta, the switch is grayed out. A beta game's address works either way. Turning the switch off keeps the game's pin and saved game, but an update may reset a saved game while its game is in beta.
- Only the pins and the Beta games switch are stored. Dally doesn't track what you play, so the order never changes on its own.

## Minesweeper

- **Generation.** `crates/minesweeper/src/{solver,generator}.rs` is a port of `minesolve`, `mineperturb`, and `minegen` from Simon Tatham's Portable Puzzle Collection (`mines.c`). Mines are placed on the first click, away from it. Whenever the solver gets stuck, the generator moves mines around and tries again. The result is a board you can solve from the first click without ever guessing. The tests check this on hundreds of Easy, Medium and Hard boards.
- **Changes from the original.**
  - The RNG is xoshiro256** instead of SHA-1, so game IDs aren't interchangeable with Tatham's.
  - The "backwards compatibility" set sorting was dropped.
  - A loop-variable bug in the partial-fill branch of `mineperturb` is fixed.
- **Play.**
  - Click or tap to reveal. Right-click or long-press to flag. Tapping a satisfied number opens its neighbors (chording).
  - Flag mode makes taps place flags.
  - On small screens, Hard changes shape to give bigger squares. It keeps about the same number of squares and share of mines.
  - Hitting a mine shows only that one, so you can undo and try again without having seen the rest. Show mines takes Hint's place, for when you'd rather see them all, along with any wrong flags. Undo still works after that.
  - Hint uses the solver to point at a square you can prove is safe.
  - Games are saved automatically and resume when you come back.
  - No timer, scores, or best times.
- **Keyboard.** Arrow keys move, Space/Enter reveals, F flags or toggles flag mode, U or ⌘Z undoes, H gives a hint, M shows the mines after you hit one, N starts a new game.

## Sudoku

- **Generation.** `crates/sudoku/src/{solver,generator}.rs` is Dally's own. The solver uses the techniques a person would, easiest first, and never guesses. The generator fills a grid, then takes digits away in symmetric pairs for as long as the solver can still finish. Every puzzle has one solution, and you can reach it by logic.
- **Levels.** A puzzle's level is the hardest technique it needs, not how many digits it starts with.
  - Easy: finding the one place a digit can go.
  - Medium: also finding squares where only one digit fits.
  - Hard: locked digits, pairs, and triples.
  - Expert: X-wing, swordfish, XY-wing, or XYZ-wing.
- **Play.**
  - Pick a square, then a digit. Or pick the digit first (with no square selected, or by holding it down), then tap each square it goes in. There's no mode to switch.
  - Click the selected square to switch notes on or off, and once more to unselect it and leave notes off. Esc or a click outside the board also clears the selection.
  - Drag across squares, or use Shift with the arrow keys, to select several. Notes switches on while they're selected, since one digit can't go in them all. Switching it off goes back to one square. A tap that slips just over the line still selects one square.
  - Placing a digit clears it from the notes it rules out. Erasing a digit brings back the notes that were under it.
  - Undo and redo are unlimited, cover every action including Start over, and survive closing the app.
  - Hint works in steps: where to look, then why, then it makes the move if you ask. The cross, or Esc, dismisses it and changes nothing else. It points out a wrong digit before anything else.
  - Check says whether anything placed so far is wrong. Nothing is checked unless you ask, though repeated digits in a row, column, or box are marked.
  - Starting a new puzzle by accident is fine: Go back returns to the old one, until you start on the new one.
  - Options cover the highlighting, automatic note clearing, and which side the keypad sits on.
- **Nothing is counted.** There's no timer, score, streak, mistake limit, or history of finished puzzles. The only things stored are the puzzle you're on and your options.
- **Keyboard.** Arrow keys move, 1–9 fills, Shift+1–9 adds a note, Space switches notes on or off, Backspace erases, A fills in all notes, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, C checks, N starts a new puzzle, Esc clears the selection.

## Solitaire

- **Games.** Pick one from the top bar. Each keeps its own place when you switch to another.
  - Klondike, drawing one card or three, with as many trips through the stock as you like.
  - FreeCell.
  - Yukon. Like Klondike with no stock. Any face-up card can move, along with everything on top of it, in sequence or not. Only a King can go in an empty column.
  - Golf. Clear seven columns of five onto one pile, each card one higher or lower than the last, whatever the suit. A Queen can go on a King, but Kings and Aces aren't next to each other. There's one trip through the stock.
  - TriPeaks. The same, from three overlapping peaks, and Kings and Aces are next to each other.
  - Pyramid. Take away pairs of free cards that add up to 13, and Kings on their own. The top of the waste counts as free. There are as many trips through the stock as you like, and clearing the pyramid wins, whatever is left in the stock.
  - Spider, with one, two, or four suits. Two decks in ten columns. A card can go on any card one higher, but cards only move together in one suit. A run from King to Ace in one suit leaves the table by itself, and clearing all eight wins. Tapping the stock deals a card to every column, once none of them are empty.
- **Every deal can be won.** `crates/solitaire/src/solver.rs` is Dally's own. It's a best-first search that sees every card, and a deal is only used once the solver has won it. It gives up after a set number of positions, so it passes over some deals that could be won. When it finds no way to win partway through a game, that isn't proof there isn't one. Golf, TriPeaks, and Pyramid have a search of their own, in `spread.rs`. It skips nothing, so it only misses a win if it reaches its limit. Spider's is in `spider.rs`. It's best-first too, but takes turns between positions with different numbers of deals left, since dealing always looks like a step back. With four suits it wins about three in five deals within the limit, so finding one takes no longer than in Klondike. `cargo run --release -p dally-solitaire --example deals` times dealing each game.
- **Play.**
  - Tap a card to send it to the best place: up to its foundation, else onto another card, an empty column, or a free cell. Or drag it where you want it. Tap the stock to draw.
  - Several cards in sequence move together. In FreeCell, that's as many as the free cells and empty columns have room for. In Spider, a tap prefers a card of the same suit.
  - In Klondike and Yukon, cards can be dragged back down from the foundations.
  - In Pyramid, tap one card and then the other, or drag one onto the other. A card stays picked while you draw. Cards that aren't free yet are dimmed, in TriPeaks too.
  - In Golf and TriPeaks, the stock is fanned out to show how much is left.
  - Undo and redo are unlimited, cover Start over, and survive closing the app.
  - Hint shows the next move of a way to win, then makes it if you ask. If it can't find one, Go back undoes to the latest point where it can. The cross, or Esc, dismisses a hint and changes nothing else.
  - In Klondike, FreeCell, and Yukon, Finish puts the remaining cards up. It appears once no card in the columns is face down and putting cards up, drawing as needed, is all that's left. In Spider, it appears once the stock is gone, no card is face down, and all that's left is putting runs together.
  - Starting a new deal by accident is fine: Go back returns to the old one.
  - Options cover drawing three, how many suits Spider has, and which side the stock sits on. A change to the draw or the suits waits for the next deal if you've already started.
  - On a phone held sideways, Spider's stock and finished runs sit beside the columns, to leave them more height.
- **Nothing is counted.** There's no timer, score, move count, or record of wins. Only the games you're on and your options are stored.
- **Keyboard.** Left and right move between places, up and down choose how many cards or switch rows. In Golf, TriPeaks, and Pyramid, all four move between free cards and the stock. Space picks up, puts down, or draws, Enter sends to the best place, D draws, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, N starts a new deal, Esc cancels.

## Signpost

Link every square into one path, from 1 to the last number, by following the arrows.

- **Generation.** `crates/signpost/src/{solver,generator}.rs` is a port of `solve_single`, `new_game_fill`, and `new_game_strip` from Simon Tatham's Portable Puzzle Collection (`signpost.c`). A path is laid at random, then numbers are printed until the solver can finish, and any it doesn't need are taken away again. Every puzzle has one solution, and you can reach it by logic. The tests check this, and count the solutions of the smaller boards by brute force.
- **Changes from the original.**
  - The solver makes one link at a time, easiest first, so hints can explain each one.
  - A link that the numbers have no room for is refused, rather than made and marked as an error.
  - The RNG is xoshiro256** instead of SHA-1, so game IDs aren't interchangeable with Tatham's.
- **Play.**
  - Tap a square, then tap the one its arrow leads to. The squares it can reach are outlined, and the rest of the board fades. Tap it again, or anywhere off the board, to unselect it.
  - Or drag from one square to the next. Letting go on a square the arrow can't reach, or off the board, unselects it. On a touch screen, a preview above your finger shows both squares.
  - While you drag, every square the link would change shows its new number or letter, right along the chain. It fills with red if that number is taken or couldn't connect, and the number it conflicts with turns red and tilts.
  - Backward, a button that appears while a square is selected, outlines the squares that could lead to it instead. Pick one, or drag to it. Pressing the button again goes back to forward.
  - Or right-click a square, or hold it, to select it going backward. Doing it again unselects the square.
  - Squares with a number have a lighter background than empty ones, whether the number was given or worked out.
  - An arrow is bold until it's used, then dim and smaller. A number dims once the squares before and after it are both linked. A dot marks a square that nothing leads to yet.
  - Chains without a number get a letter as well as a color: a, a+1, a+2. There are 24 colors, enough for every chain to have its own.
  - Unlink takes away the link out of the selected square or, if it has none, the link into it.
  - Consecutive numbers link by themselves when a new link puts them in line.
  - Undo and redo are unlimited, cover Start over, and survive closing the app.
  - Hint works in steps: where to look, then why, then it makes the link if you ask. The cross, or Esc, dismisses it.
  - Check says whether any link so far is wrong. Nothing is checked unless you ask, though consecutive numbers that can't connect are marked.
  - Starting a new puzzle by accident is fine: Restore last puzzle brings the old one back.
  - When it's solved, a pulse of light runs along the path in one smooth curve, from 1 to the star.
  - Options cover those marks, whether the path runs from corner to corner, and which side the buttons sit on.
- **Nothing is counted.** There's no timer, score, or mistake count. Only the puzzle you're on and your options are stored.
- **Keyboard.** Arrow keys move, Space selects or links, Shift+Space selects to link backward, Backspace unlinks, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, C checks, N starts a new puzzle, Esc clears the selection.

## Windfall

A bubble shooter played in turns. Shoot a bubble at the ones hanging from the ceiling. Three or more of a color pop, and whatever they were holding up falls. Clear the board to finish.

- **Levels.** Harder levels have more colors, and take a more exact aim. Hard has the most clumps of one color, but the least time to pick between them.

  | | Colors | Rows in view | Rows out of sight | Rows come down | Power-ups |
  |---|---|---|---|---|---|
  | Easy | 4 | 5 | 3 | As you clear the lowest ones | 3 |
  | Medium | 5 | 7 | 7 | Then, and every 4 shots | 4 |
  | Hard | 6 | 8 | 10 | Then, and every 3 shots | 5 |

- **Rows come down.** Some rows start out of sight above the ceiling. The next one shows through it, so you can tell when more are coming. They count toward clearing the board, but can't be hit or popped until they're in view.
  - They come down by themselves when only the top few rows have any bubbles left.
  - On Medium and Hard, every few shots bring everything down a row too, whatever they pop. Marks on the ceiling fill with each shot, and turn red when one more would do it. Once every row is in view, the ceiling itself comes down.
- **Power-ups.** Nothing shows which bubbles hold one, and hints don't give it away. Pop the bubble or bring it down, and the power-up moves off the board: above the dial on a phone, and beside the board on a wide screen. Tap it to load it. It goes before the colors in hand, which stay as they are. Swap puts it back. They don't need a match, and never stick. Options lists them.
  - Bomb clears every bubble within two of where it lands.
  - Matches any color pops every group it touches, even a single bubble.
  - Clears a row takes the whole row of the bubble it hits.
  - Clears a color takes every bubble in view with the color of the one it hits.
- **Points.** A popped bubble is worth more in a bigger group, and one that falls is worth more still. A group of 3 makes 30, and a group of 6 makes 240. Bringing down 6 makes 420 more. They're only for the board you're on: a new board starts from 0, and undo takes them back.
- **No rush, and always a way back.** Nothing moves until you shoot, and you only get colors that are in view. If a bubble comes down past the line, or there's no room for another shot, undo as far as you like. That takes everything back up again too, and puts power-ups back where they were.
- **Every board can be cleared.** With rows always on the way, a few Medium and Hard deals couldn't be won however they were played. So the game plays each one through before you see it, and deals again if it runs out of room. That takes a few milliseconds.
- **Balance.** The tests clear 100 boards at each level by following the hints, typically in 15, 23, and 22 shots. To compare the levels, including for a player whose aim is a little off, run `cargo run --release -p dally-windfall --example levels`.
- **Endless.** A switch in Options starts a board that's never cleared: there are always more rows out of sight, and always the chance of another power-up. On Easy, they still come only as you clear the lowest ones, so it goes on as long as you like. On Medium and Hard, they also keep coming every 4 or 3 shots, until there's no room left. Undo goes back up to 500 shots. Rows go in above the top one two at a time, since every other row is shifted.
- **Aiming.** `crates/windfall/src/board.rs` works out where a shot goes exactly, bounces included. The aim line and the shot use the same code, so a bubble lands where the line says.
- **Gaps.** A bubble squishes smaller while it moves, so it can slip through a gap one bubble wide, if the angle is right. It's 70% of full width on Easy, 75% on Medium, and 80% on Hard, so harder levels take a more exact aim. The bubbles on the board stay full size.
- **Bubbles.** Each theme has its own set: marbles for Dalliance, cut gems for Amethyst, paper lanterns for Ember, soap bubbles for Ocean, and blossoms for Sage. They're SVG symbols in `web/src/bubble-sets/`, and `index.ts` there swaps the set with the theme. In every set, the six colors also differ in shape or pattern, and the colors were adjusted to stay apart for the common kinds of color blindness. The drawings aren't covered by the MIT license: see [License](#license).
- **Critters.** The bubbles are critters with googly eyes, unless you turn them off in Options. The home screen's picture matches. Each has its own outline as well as its color, and every theme has its own set: monsters for Dalliance, cave creatures for Amethyst, fire creatures for Ember, sea creatures for Ocean, and garden animals for Sage. One in each set is always grumpy.
  - They blink, glance around, and watch where you're aiming, then the shot. Their pupils jiggle when a bubble lands nearby or rows come down, and their eyes go wide when they're about to pop or fall. Left alone for a while, they nod off.
  - No two act alike. Each has its own timing and habits, and stays the same one as it's shot, swapped, or moved down.
  - With reduced motion on, they hold still. Once they're all asleep, nothing is redrawn until you're back.
  - The bodies are SVG symbols like the other sets, and `web/src/bubble-sets/critters.ts` draws the eyes and moves them.
- **Play.**
  - Press or drag on the board to aim, and let go to shoot. Drag back below the line to call it off. With a mouse, the line follows the pointer, and a click shoots.
  - Phones also have a dial and a Fire button below the board, or beside it when held sideways, so your thumb stays off the board. Drag the dial sideways to aim. Letting go doesn't shoot, so take as many drags as you need, then press Fire. A slow drag turns the line less, for an exact shot, and a fast one goes further. The arrow at each side goes away when the line can't turn any more that way. The line stays where it was for the next shot.
  - Fire shoots along the line that's showing, including a hint's. While a shot is still moving, it only skips to the end, so a double tap doesn't take two.
  - The small bubble is the next one. Tap below the line, or Swap, to trade it for the one you're about to shoot.
  - On an upright phone, New board is in Options with Start over. Everywhere else, New is a button.
  - On Easy, a pale bubble shows where yours will land. On Medium and Hard there's only the line.
  - A red line with a cross means there's no room for the bubble there.
  - Undo and redo are unlimited, cover Start over, and survive closing the app. The same shot always deals the same next bubble, so undo doesn't change your luck.
  - Hint shows the shot that clears the most right now, with a ring around the bubble or power-up it's for. Press it again to take the shot. The cross, or Esc, dismisses it. On an upright phone, your next move does.
  - Starting a new board by accident is fine: Restore last board brings the old one back.
  - With reduced motion on, bubbles land, pop, and fall without the animation, and rows come down in one step.
- **No record is kept.** There's no timer or high score, and points aren't kept after the board. Undo and Start over cost nothing. Only the board you're on, with its points, and your options are stored.
- **Keyboard.** Left and right aim, Shift makes that finer, Space shoots, S swaps, 1 to 5 load a power-up, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, N starts a new board, Esc dismisses the hint or the aim line.

## Rubble

A brick breaker. Move the paddle to keep the ball up, and break every brick. Each board you clear leads to another, until you run out of balls or a brick gets past the line. It's played in real time, like Corral.

- **A game.** The balls you have left and your points carry over to the next board. When the game is over, it shows your points.
- **Points.** Every hit a brick takes is worth 10, whether it's from a ball or a burst.

- **Levels.** Harder levels have a faster ball, a narrower paddle, and fewer balls.

  | | Balls | Bricks come down | Toughest brick | Bricks with a power-up |
  |---|---|---|---|---|
  | Easy | 5 | As you clear the lowest row | 2 hits | About 1 in 8 |
  | Medium | 4 | Every 6 bounces off the paddle | 3 hits | About 1 in 9 |
  | Hard | 3 | Every 6 bounces off the paddle | 3 hits | About 1 in 10 |

- **Speed.** Each board you clear makes the ball 5% faster than the level starts at, up to 40% after eight boards. By then, Easy is about as fast as Hard starts. Restart board keeps the speed, and a new game starts over.
- **Bricks come down.** The top stays put, so there's more and more room above the bricks for the ball to get into.
  - Up to four more rows start out of sight above the top. The next one shows through it, so you can tell when more are coming. They count toward clearing the board.
  - On Medium and Hard, marks on the top fill with each bounce off the paddle, and turn red when the next one brings the bricks down a row. With several balls in play, only one bounce every second and a half counts, so more balls don't bring them down faster. They also come down by themselves when only the top few rows have any left.
  - On Easy, they only come down to where the lowest ones started, so they never reach the line.
  - A brick pushed past the line ends the game, whatever balls are left, and so does losing the last ball. Striped bricks fall apart there instead.
  - Bricks push a ball that's in their way. When they go back up, they wait for any ball that wouldn't have room above them.
- **Bricks.** A number is how many hits a brick still takes. One without a number takes one. A brick that takes two has an inner outline, and one that takes three has a heavy one, so you can tell without color. Color only makes the board look good. Some do more:
  - A spark bursts when it breaks, and hits every brick around it once. One burst can set off another.
  - A striped brick can't be broken, and doesn't have to be. A ball that keeps bouncing between them is sent off at another angle, and if that doesn't free it, the brick gives way.
  - A rounded brick with arrows slides back and forth, and turns at whatever is in its way.
- **Power-ups.** Nothing shows which bricks hold one. Break the brick, and a gem falls. Catch it with the paddle. They all help. Options lists them.
  - Wider paddle makes it half its usual width longer, for 15 seconds. Up to three add up. The second lasts 10 seconds and the third 5, and they run out one at a time, the last one first. Catching one also gives the ones before it their full time back. A bar in the corner for each shows how much is left.
  - Extra ball gives you one more to lose.
  - Triple balls splits every ball in play in three and sends them all up. There can be 27 at most. You only lose one when the last of them is gone.
  - Bricks raised takes the bricks back up a row and clears the marks. It isn't on Easy.
  - They're dealt at random with each new board. Restart board brings back the same ones.
- **Boards.** Each is made from a seed, and the same seed always gives the same one. Harder levels get the same shapes with tougher bricks. The next one always has a different style.
  - `crates/rubble/src/generate.rs` picks one of 15 styles, such as arches, waves, quilts, creatures, or boats. The style places the bricks, and says which part of the shape each belongs to. Tough bricks mostly follow those parts, and a few bricks burst, slide, or can't be broken.
  - For most styles, it makes ten and keeps the best. It marks down boards that are too full, too sparse, or all one color, and ones with stray bricks.
  - `crates/rubble/src/sprites.rs` has the hand-drawn pieces, such as a heart and a whale. `crates/rubble/src/layouts.rs` has 18 whole boards drawn by hand, which come up now and then, and the patterns for the hidden rows. Both files are text, so a new one takes no new code.
  - `crates/rubble/src/paint.rs` has the ten colors, and which go together. `rubble.css` says what each looks like, light and dark. The tests check them in every theme, against the board, the numbers, the power-ups, and the bursts.
  - The tests also check that 2,000 boards are fit to play, and clear 300 at every level with a simulated player. Others play whole games, to compare the levels.
  - To judge boards by eye, write a page of them: `cargo run -p dally-rubble --example boards -- 100 1 > boards.html`. That's how many, and the first seed. Add a style's name to see only that one.
- **Motion.** `crates/rubble/src/game.rs` moves the ball in steps of 1/240 of a second, so a slow screen plays the same game as a fast one. After every bounce, some of the ball's speed goes up or down, so it can't get stuck between the walls.
- **Play.**
  - Each ball starts on the paddle, in the middle. Press or drag on the board to aim, and let go to launch. Let go below the ball to call it off. With a mouse, the line follows the pointer, and a click launches.
  - Then a mouse takes the paddle with it. On a touch screen, drag anywhere on the board, and the paddle moves 1.8 times as far as your finger does, so one swipe is enough to cross the board.
  - Phones have a touch area below the board, or beside it when held sideways, so your thumb stays off the board. It moves the paddle the same way. To launch from it, drag sideways to aim, and let go. Slide off its top or bottom to call it off.
  - On an upright phone, Pause is at the top, and Restart board and New game are in Options. Everywhere else, they're buttons.
  - Where the ball lands on the paddle decides where it goes: the closer to an end, the wider the angle. The paddle slides partly past the walls, so that works beside them too.
  - All of the paddle is solid. If an end catches the ball from the side, even at the last moment, it knocks it back up.
  - The small balls in the corner are the ones left after this one. With more than eight, it's one ball and a number.
  - It pauses when you open Options or look away, and picks up in the same place after closing the app. The ball takes a second to get back up to speed, and does the same if the game freezes for a moment.
  - There's no undo or hint. Restart board is always free, and gives back the balls and points you began it with. Restore last game brings back one you left by accident.
  - Options include a slower ball. It starts out on if your device asks for reduced motion, which also leaves out the falling pieces.
- **No record is kept.** There's no timer, and points last only as long as the game. Only the game you're playing and your options are stored. One saved before there were points still opens, on the same board.
- **Keyboard.** Left and right aim, then move the paddle, Shift makes that finer, Space launches, pauses, resumes, or goes on to the next board or game, N starts a new game, Esc pauses.

## Corral

Balls bounce around a field, and you build walls to close off the parts they aren't in. Close off enough of the field to finish the board. It's played in real time.

- **Walls.** A wall grows from the spot you pick in two opposite directions, across or up and down. Each half stops at the first edge or wall it reaches, and balls bounce off it from then on. If a ball hits a half that's still growing, the whole wall is gone, and so is a life. Nothing of it stays behind.
- **One at a time.** You can't start a wall while another is growing, or right on top of a ball.
- **Filling.** When both halves are done, any area without a ball in it fills in. Walls with nothing open beside them any more merge into it, so the only ones left are those that hold a ball in. Walls count toward the goal too.
- **Balls.** Options sets how many there are, from 1 to 10. It starts at 3, and every new board has as many as you last picked. Changing it brings a new board.
- **Lives.** Running out ends the board, and you can try the same one again.
- **Levels.** Harder levels have faster balls, slower walls, fewer lives, and more to close off. Speeds are in cells a second, on a field of 20 by 26.

  | | Balls | Walls | Lives | To close off |
  |---|---|---|---|---|
  | Easy | 8 | 15 | One for each ball, and 3 more | 70% |
  | Medium | 10.5 | 14 | One for each ball, and 2 more | 75% |
  | Hard | 13 | 13 | One for each ball, and 1 more | 80% |

- **Motion.** `crates/corral/src/game.rs` moves everything in steps of 1/240 of a second, so a slow screen plays the same game as a fast one. Balls keep their speed and angle, at least 30° from level and from upright, so none gets stuck going back and forth on one line. They bounce off each other too, and only ever turn around, so that doesn't change either.
- **Gaps.** A ball is just narrower than a cell, so it fits through any gap. An area stays open exactly when a ball can get to it.
- **Tests.** Simulated players, who react as late as a person might, play 20 games with 2, 6, and 10 balls at every level, and have to win more than half. Others build anywhere, at any time. Every frame, the tests check that no ball is in a wall or got through one, that a wall that breaks leaves nothing behind, and that the open areas are the ones with a ball in them.
- **Telling them apart.** Open ground is plain, finished walls are solid, filled areas are faintly hatched, and a growing wall is striped with an arrow at each end. The hatching and stripes follow the theme, but nothing depends on color.
- **Play.**
  - On a touch screen, tap where you want the wall. While your finger is down, a dashed outline shows where it would go, all the way to both ends, so your finger can't hide it. Swipe before letting go to choose the direction. Drag back to where you pressed to call it off. A press just off an open cell counts as that cell.
  - The direction button shows which way the next wall goes, and switches it. So does right-clicking. A swipe changes it too.
  - With a mouse, that outline follows the pointer, and a click builds.
  - The bar at the top shows how much is closed off, with a mark at how much it takes. The heart shows how many lives are left on this board.
  - It pauses when you open Options or look away, and picks up in the same place after closing the app, even with a wall half built. The balls take a second to get back up to speed, and do the same if the game freezes for a moment.
  - There's no undo or hint. Start over and New are always free, and Restore last board brings back one you left by accident.
  - Options include slower balls. Walls slow down with them. It starts out on if your device asks for reduced motion, which also leaves out the flash when an area fills in.
- **No record is kept.** There's no timer or score. Only the board you're on and your options are stored.
- **Keyboard.** Arrow keys move the marker, Shift makes that slower, S switches direction, Space builds or resumes, N starts a new board, Esc pauses or resumes.

## Unruly

Fill the grid so that every row and column has the same number of each color, with no three together in a line. Or play with three colors, and no three touching, even around a corner.

- **Generation.** The puzzle is from Simon Tatham's Portable Puzzle Collection. The generator and solver in `crates/unruly/src/{solver,generator}.rs` are Dally's own, so that they can work with three colors too. A board is filled at random, then squares are taken away for as long as the solver can still finish. Every puzzle has one solution, and you can reach it by logic. The tests check this, and count the solutions of the smaller boards by brute force.
- **Three colors.** No three of a color can touch, even around a corner. Other rules fell short:
  - With no three in a line, as with two colors, a pair rules out only one color. Boards need over a third of their squares given, and nearly all the rest is counting.
  - With no two together, every 2×2 block has a matching diagonal, so finished boards look striped. Choosing the least diagonal boards only trades that for zigzags.
  - With pairs in rows but not columns, finished boards look like bricks.

  For Medium puzzles, 10×10 with two colors and 9×9 with three. A long diagonal is four or more that match:

  | | On a long diagonal | Squares given | Filled from neighbors | By counting | From the whole line |
  |---|---|---|---|---|---|
  | Two colors, no three in a line | 51% | 22% | 68% | 22% | 9% |
  | Three colors, no three in a line | 13% | 38% | 6% | 87% | 7% |
  | Three colors, no two together | 47% | 15% | 54% | 35% | 11% |
  | Three colors, pairs only in rows | 19% | 26% | 28% | 62% | 10% |
  | Three colors, no three touching | 10% | 33% | 21% | 75% | 4% |

- **No notes.** The solver only ever fills in a color, working from the colors already on the board. So there's never a need to note what a square could be, even with three.
- **Sizes.** 8×8, 10×10, and 10×14 with two colors, and 9×9, 9×12, and 12×12 with three. At 6×6, three colors only make easy puzzles. The longest ones turn sideways on wide screens. The number of colors is chosen with the size and level, and one puzzle is kept at a time.
- **Levels.** As in Sudoku, a puzzle's level is the hardest step it needs, not how many squares it starts with. The tests check that no easier level finishes it.
  - Easy: neighbors and counting.
  - Medium: also whole lines with one of a color left to place, or that would match another line.
  - Hard: also whole lines with two of a color left to place.
- **Telling them apart.** Each theme has a light and a dark of its own hue, in light mode and dark. The third color is gold in every theme, in between them in lightness. All three are at least 2:1 apart, for the common kinds of color blindness too. As in the original, a thin bevel inside a square means it was given.
- **Play.**
  - Tap a square to step through the colors and back to empty. Hold it, or right-click, to go the other way. Several quick taps on one square are one undo.
  - Drag from a square to copy its color to the empty squares you pass over. Drag from an empty one to clear. Neither replaces one color with another.
  - Squares that break a rule together are marked with an X. So are the wrong ones that Check finds.
  - Nothing on the board is animated until you solve it, so every tap shows at once.
  - Undo and redo are unlimited, cover Start over, and survive closing the app.
  - Hint works in steps: where to look, then why, then it fills the square if you ask. The cross, or Esc, dismisses it.
  - Check says whether any square so far is wrong. Nothing is checked unless you ask, apart from the broken rules.
  - Starting a new puzzle by accident is fine: Restore last puzzle brings the old one back.
  - Solving it sends light across the board from the last square. Then the grid goes, which leaves just the colors.
  - Options cover those marks, and which side the buttons sit on.
  - The size and level button starts a new kind of puzzle. With two colors, it also has the original's extra rule, that no two rows and no two columns are the same. With three, it never settled a square that nothing else did.
- **Nothing is counted.** There's no timer, score, or mistake count. Only the puzzles you're on and your options are stored.
- **Keyboard.** Arrow keys move, Space steps to the next color, Shift+Space to the previous one, 1–3 pick a color, Backspace clears, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, C checks, N starts a new puzzle.

## Loopy

Draw a single closed loop along the edges. A number says how many of its cell's edges are part of the loop.

- **Board types.** All 18 from the original: Squares, Triangular, Honeycomb, Snub-square, Cairo, Great-hexagonal, Octagonal, Kites, Floret, Dodecagonal, Great-dodecagonal, Penrose kites, Penrose rhombs, Great-great-dodecagonal, Kagome, Compass-dodecagonal, Hats, and Spectres. The button at the top shows the type you're on, and opens a sheet with a picture of each, along with three sizes and three levels.
- **Tilings.** `crates/loopy/src/tiling.rs` makes each pattern as polygons, and `grid.rs` cuts a board from it and turns it into dots, edges, and faces. The rest of the game only sees those, so a new pattern needs no other code in the core.
  - Most patterns repeat, so they're one cell and two steps. The Penrose tilings, Hats, and Spectres never do, so each new board is cut from a different part.
  - Penrose tilings come from cutting tiles into smaller ones over and over. Hats are fitted together one at a time by search. Spectres are grouped into bigger and bigger clusters, with the table from [A chiral aperiodic monotile](https://arxiv.org/abs/2305.17743), by David Smith, Joseph Samuel Myers, Craig S. Kaplan, and Chaim Goodman-Strauss.
  - They use only arithmetic and square roots. Sines and cosines aren't rounded the same everywhere, and a saved board has to come back the same.
  - Boards are cut taller for a tall screen, and wider for a wide one.
- **Generation.** The puzzle is from Simon Tatham's Portable Puzzle Collection. The tilings, generator, and solver are Dally's own. A region is grown at random, and its outline is the loop. Then numbers are taken away for as long as the solver can still finish. Every puzzle has one solution, and you can reach it by logic. The tests check this for every board type, and count the solutions of small boards by brute force.
- **Levels.** As in Sudoku, a puzzle's level is the hardest step it needs. The tests check that no easier level finishes it.
  - Easy: one number or one dot at a time, and not closing the loop too soon.
  - Medium: also numbers that touch, taken together.
  - Hard: also longer chains of numbers, and working out what's inside the loop and what's outside.
- **Telling edges apart.** An edge that's drawn is a thick line, one that's undecided is a row of dots, and one that's ruled out is gone. What's left is what you still have to decide, and nothing depends on color. In every theme, light and dark, lines are at least 6.7:1 against the board, and dots at least 3:1.
- **Play.**
  - Tap an edge for a line, again to rule it out, and again to bring its dots back. Hold it, or right-click, to go the other way. Several quick taps on one edge are one undo. A tap counts for the closest edge, so you don't have to hit it exactly.
  - Drag from dot to dot to draw several lines at once, and back over them to take them away. Starting on a line clears instead. Dragging with the right button rules edges out the same way.
  - Broken rules are marked: a number with too many lines or too few edges left turns red and tilts, a dot where the loop branches or stops short turns red and grows, and a loop that closes too soon turns red and thin. Wrong lines that Check finds look the same. The dots of an edge that was wrongly ruled out come back, red and heavier.
  - A number dims once it has all its lines.
  - Undo and redo are unlimited, cover Start over, and survive closing the app.
  - Hint works in steps: where to look, then why, then it draws the line or rules out the edge if you ask. The numbers it follows from are highlighted, and never more than it needs. The cross, or Esc, dismisses it.
  - Check says whether any edge so far is wrong. Nothing is checked unless you ask, apart from the broken rules.
  - Starting a new puzzle by accident is fine: Restore last puzzle brings the old one back.
  - It's solved once the loop is drawn. Ruling edges out is only for you. The inside then fills with color, starting from the last line.
  - Options cover those marks, the dimming, and which side the buttons sit on.
- **Looking at boards.** To judge boards by eye, write a page of them: `cargo run --release -p dally-loopy --example tilings -- 1 > boards.html`. The number is the seed. It also prints how long each took to make.
- **Nothing is counted.** There's no timer, score, or mistake count. Only the puzzle you're on and your options are stored.
- **Keyboard.** Arrow keys move, Space steps from line to ruled out to undecided, Shift+Space goes the other way, L draws a line, X rules an edge out, Backspace clears, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, C checks, N starts a new puzzle.

## Light Up

Place lights so that every open square is lit, and no light shines on another. A light reaches along its row and column as far as the first wall each way. A number on a wall says how many lights touch its sides.

- **Generation.** The puzzle is from Simon Tatham's Portable Puzzle Collection. The generator and solver in `crates/lightup/src/{solver,generator}.rs` are Dally's own. Walls go down in a symmetrical pattern and lights at random, then numbers are taken away for as long as the solver can still finish. Every puzzle has one solution, and you can reach it by logic. The tests check this, and count the solutions of every board they make by brute force.
- **Sizes.** 7×7, 10×10, and 10×14. The longest turns sideways on wide screens.
- **Levels.** As in Sudoku, a puzzle's level is the hardest step it needs. The tests check that no easier level finishes it. The original's hardest level can need guessing, so there's nothing like it here.
  - Easy: one number or one dark square at a time.
  - Medium: also where a light would leave a number short, or a square with no way to be lit.
  - Hard: also what follows from finishing a number, and numbers that share squares.
- **Lights.** Each theme has its own: a filament bulb for Dalliance, glowing crystals for Amethyst, a candle for Ember, a jellyfish for Ocean, and a firefly for Sage. They're SVG symbols in `web/src/lights/`, and `index.ts` there swaps them with the theme. All five have a dark outline, to stand out on lit squares in light mode and dark. The drawings aren't covered by the MIT license: see [License](#license). The code calls a light a bulb, as the original does.
- **Telling squares apart.** Each theme has its own color of light, in light mode and dark, and the board fills with it as you go. Lit squares, dark squares, and walls are at least 2:1 from each other in every theme, for the common kinds of color blindness too. Dark squares also have fine lines across them, and lit ones are plain. In light mode the walls are the darkest, and in dark mode the dark squares are.
- **Play.**
  - Tap a square for a light, again to rule it out, and again to empty it. Hold it, or right-click, to go the other way. Several quick taps on one square are one undo.
  - Drag to rule out every empty dark square you pass over. Drag from one that's ruled out to clear them instead. Neither touches a light.
  - Broken rules are marked: lights that shine on each other get an X, and a number with too many lights, or too few squares left for them, turns red and tilts. The wrong squares that Check finds get an X too.
  - A number dims once it has all its lights. A 0 has them from the start, so it dims once every square around it is lit or ruled out.
  - Nothing on the board is animated until you solve it, so every tap shows at once.
  - Undo and redo are unlimited, cover Start over, and survive closing the app.
  - Hint works in steps: where to look, then why, then it places the light or rules out the square if you ask. The squares it's about have a solid ring, and what they follow from has a dashed one. It doesn't rule anything out while there's a light to place. The cross, or Esc, dismisses it.
  - Check says whether any square so far is wrong. Nothing is checked unless you ask, apart from the broken rules.
  - Starting a new puzzle by accident is fine: Restore last puzzle brings the old one back.
  - It's solved once every light is in place. Ruling squares out is only for you. The board then flares from the last light outward, and the grid goes.
  - Options cover the marks for broken rules, the dimming, and which side the buttons sit on.
- **Looking at boards.** `cargo run --release -p dally-lightup --example puzzles -- 1` prints a board of each kind with its solution, how long they take to make, and how often each kind of step comes up. The number is the first seed.
- **Nothing is counted.** There's no timer, score, or mistake count. Only the puzzle you're on and your options are stored.
- **Keyboard.** Arrow keys move, Space steps from light to ruled out to empty, Shift+Space goes the other way, L places a light, X rules a square out, Backspace clears, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, C checks, N starts a new puzzle.

## Whittle

A grid of numbers, with a total for each row and column. Cross out numbers until what's left adds up to every total, or in the other version, multiplies to it.

- **Generation.** `crates/whittle/src/{solver,generator}.rs` is Dally's own. Numbers and what stays are picked at random, and a grid is only used if the solver can finish it. Every row and column has something to cross out and something to keep. The solver looks at one row or column at a time and never guesses, so every puzzle has one solution, and you can reach it by logic. The tests check this, and count the solutions of every grid they make in a separate way, by matching up all the ways to fill its top and bottom halves.
- **Sizes.** 5×5 to 8×8, with numbers from 1 to 9 or 1 to 19. When multiplying, they're from 2 to 9 or 2 to 12.
- **Multiplying.** The sign in the corner shows which version you're playing.
  - There are no 1s, since nothing could show whether one stays.
  - 2, 3, 4, and 6 come up most, then 12. They share factors, so there are several ways to make a total. A 5 or a 7 gives itself away, and with every number as likely, nearly every grid came out Easy.
  - Fewer numbers stay, and totals stop at 999, to fit the board and to be manageable without a calculator.
- **Levels.** As in Sudoku, a puzzle's level is the hardest step it needs. The tests check that no easier level finishes it.
  - Easy: one number against its total. It's more than the line has room for, or when multiplying, doesn't divide it. Or the line can't get there without it.
  - Medium: also the ways to make a total from up to 4 undecided numbers, or 3 when multiplying, since products are harder to weigh up.
  - Hard: also from up to 6. Many random 8×8 grids need 7 or 8, which is up to 256 combinations at once, so those aren't used.
- **Telling squares apart.** A kept number has a ring around it. A crossed-out one is smaller and paler, with a stroke through it. Neither depends on color.
- **Play.**
  - Tap a number to cross it out, again to keep it, and again to go back to undecided. Hold it, or right-click, to go the other way. Several quick taps on one square are one undo.
  - Drag to cross out every undecided number you pass over, or with the right button, to keep them. Drag from a square that's already marked to copy its mark instead. None of these replaces a mark.
  - Totals are above and to the left, where a hand on the board doesn't cover them. Under each is what its line makes now, without the numbers crossed out. Products from 10,000 up are shortened, as in 41K.
  - A total dims once it's reached. That doesn't prove the line is right, so it isn't marked as correct.
  - A total turns red and tilts when too much is crossed out, so what's left is under it. Nothing else is marked. A wrong number kept isn't, since that's your own note, and when multiplying, neither is a missing factor. Check finds both.
  - Nothing on the board is animated until you solve it, so every tap shows at once.
  - Undo and redo are unlimited, cover Start over, and survive closing the app.
  - Hint works in steps: which line to look at, then why, then it marks the number if you ask. It suggests crossing out before keeping when both are as easy, since you might not mark what stays. The cross, or Esc, dismisses it.
  - Check says whether any mark so far is wrong. Nothing is checked unless you ask, apart from totals that are out of reach.
  - Starting a new puzzle by accident is fine: Restore last puzzle brings the old one back.
  - It's solved once the right numbers are crossed out. Keeping the rest is only for you. What stays then lights up from the last square, and everything else falls away.
  - Options cover the current totals, the dimming, the marks for broken rules, and which side the buttons sit on.
- **Looking at puzzles.** `cargo run --release -p dally-whittle --example grids -- 1` prints a puzzle of each kind with its solution, how long they take to make, and how often each kind of step comes up. The number is the first seed.
- **Nothing is counted.** There's no timer, score, or move count, and no levels to unlock. Only the puzzle you're on and your options are stored.
- **Keyboard.** Arrow keys move, Space steps from crossed out to kept to undecided, Shift+Space goes the other way, X crosses out, K keeps, Backspace clears, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, C checks, N starts a new puzzle.

## Unequal

Fill the grid so that each number appears once in every row and column, and every sign between two squares is true. A sign's narrow end points at the lower number.

In Adjacent mode, there are bars instead of signs. A bar is between two squares when their numbers are one apart. Every such pair has one, so where there's no bar, the numbers are more than one apart.

- **Generation.** The puzzle is from Simon Tatham's Portable Puzzle Collection. The generator and solver in `crates/unequal/src/{solver,generator}.rs` are Dally's own, so that hints can explain a whole run of signs at once. A grid is filled at random with every sign showing, then numbers and signs are taken away for as long as the solver can still finish. Every puzzle has one solution, and you can reach it by logic. The tests check this, and count the solutions of every puzzle they make by brute force.
- **Mostly signs.** Numbers are taken away before signs, which leaves the signs to do most of the work. A Hard 7×7 starts with about 2 numbers and 24 signs. In a random order, it started with about 11 numbers and 10 signs. Easy always starts with a few numbers.
- **Adjacent.** The bars all follow from the solution, and a gap with no bar is a clue too, so only numbers are taken away. Bars read the same if every number is counted from the other end, so there's always at least one number to start from. A Hard 5×5 usually has just one.
- **Sizes.** 4×4 to 7×7, in both modes. Anything bigger wouldn't leave room on a phone for notes and signs both.
- **Levels.** As in Sudoku, a puzzle's level is the hardest step it needs. The tests check that no easier level finishes it. The original's hardest level can need guessing, so there's nothing like it here.
  - Easy: signs, the one place a number can go, and the one number a square can take.
  - Medium: also pairs, triples, and a square that's higher than both its neighbors in a line, or lower. Those two can't be the same, so in a fresh row, a square higher than both is at least 3.
  - Hard: also X-wing, XY-wing, or swordfish.
- **Levels in Adjacent.** These are divided up differently, because bars do most of the work. An X-wing or swordfish is almost never needed, and with Unequal's levels, no Hard 4×4 turned up in about 17,000 tries.
  - Easy: bars one at a time, the one place a number can go, and the one number a square can take.
  - Medium: also bars in a line. No number repeats there, so three or more squares joined by bars go straight up or straight down.
  - Hard: also what a gap with no bar rules out when a square still has a few numbers left, pairs, triples, X-wing, XY-wing, or swordfish.
- **Playing it like Sudoku.** The keypad, notes, ways of selecting squares, and keyboard are the same as [Sudoku](#sudoku)'s, and so is the code, in `web/src/digits.ts`. Only these differ:
  - The button with the size and level starts a new kind of puzzle, in either mode.
  - Placing a number also clears the notes it rules out across a sign, a bar, or a gap with no bar.
  - A tap in a gap counts for the closer square.
  - A sign turns pale on a red disc when it can't be true. That takes two numbers the wrong way around, or just one that nothing can go above or below. Repeated numbers in a row or column are marked too.
  - In Adjacent, a broken bar is marked the same way once both numbers are in. Two numbers one apart with no bar between them get a hollow bar on a red disc.
  - Hint heads for the easiest number to fill in, and only shows what that needs. For a run of signs, it highlights the whole run, and says how far its low end is from its high end.
- **Fitting a phone.** Notes go in two rows, which leaves the most room for each. At 7×7 with every note showing, they fit without touching on a screen 320 pixels wide. In every theme, light and dark, signs and bars are at least 10:1 against the background, and notes at least 5:1 against an empty square.
- **Looking at puzzles.** `cargo run --release -p dally-unequal --example signs -- 1` prints a puzzle of each kind, how long they take to make, and how often each kind of step comes up. The number is the first seed.
- **Nothing is counted.** There's no timer, score, or mistake count. Only the puzzle you're on and your options are stored.
- **Keyboard.** As in Sudoku, with 1 up to the size of the grid.

## Bridges

Join all the islands together. An island's number says how many bridges it has. Bridges run straight across or up and down, never cross, and at most two join the same pair of islands.

- **Generation.** The puzzle is from Simon Tatham's Portable Puzzle Collection. The generator and solver in `crates/bridges/src/{solver,generator}.rs` are Dally's own. A puzzle grows outward from one island, and a bridge is only added if the solver can still finish. Of a few it could add, it takes the one that leaves the most to think about. Every puzzle has one solution, and you can reach it by logic. The tests check this, and count the solutions of every board they make by brute force.
- **Sizes.** 7×7, 8×11, and 10×14. The longer ones turn sideways on wide screens.
- **Levels.** As in Sudoku, a puzzle's level is the hardest step it needs. The tests check that no easier level finishes it. The original's hardest level doesn't need guessing either.
  - Easy: one island at a time.
  - Medium: also keeping the islands connected.
  - Hard: also following what a bridge, or the lack of one, means for up to five islands.
- **Telling them apart.** One bridge is a thick line, two are a pair of thinner ones, and a way that's ruled out has an X beside the island at each end. The X's are at the ends so that where two ways cross, it's clear which one they're for. In every theme, light and dark, bridges are at least 5:1 against the sea.
- **Play.**
  - Drag from an island to add a bridge that way. It doesn't have to reach the other side. Again adds the second, and once more clears them. Drag back to the island to change your mind.
  - Or tap between two islands to step through one bridge, two, none, and clear. Hold, or right-click, to go the other way. Several quick taps in one place are one undo. If either island is a 1, two is skipped.
  - Dragging with the right button marks that there's no bridge.
  - While a finger or the mouse is on an island, the ways it could take another bridge are shaded.
  - Bridges can't be drawn across each other. The one in the way turns red for a moment.
  - Broken rules are marked: an island with too many bridges, or no room left for enough, turns red and tilts, and bridges that cut a group off from the rest turn red and thin. Mistakes that Check finds look like that too, and a wrong X turns red and heavier.
  - An island dims once it has all its bridges.
  - Undo and redo are unlimited, cover Start over, and survive closing the app.
  - Hint works in steps: where to look, then why, then it draws the bridge or rules it out if you ask. The islands it follows from are ringed. The tests check that they're enough on their own. The cross, or Esc, dismisses it.
  - Check says whether anything so far is wrong. One bridge where there should be two isn't, only unfinished. Nothing is checked unless you ask, apart from the broken rules.
  - Starting a new puzzle by accident is fine: Restore last puzzle brings the old one back.
  - It's solved once every bridge is in place. Ruling ways out is only for you. The islands then light up along the bridges, from the last one drawn.
  - Options cover the marks for broken rules, the dimming, and which side the buttons sit on.
- **Looking at boards.** `cargo run --release -p dally-bridges --example islands -- 1` prints a board of each kind with its solution, how long they take to make, and how often each kind of step comes up. The number is the first seed.
- **Nothing is counted.** There's no timer, score, or mistake count. Only the puzzle you're on and your options are stored.
- **Keyboard.** Arrow keys move between islands, Shift with an arrow steps through what's on the way there, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, C checks, N starts a new puzzle. For screen readers, each island is read with its number, how many bridges it has, and what's on each side.

## Galaxies

Divide the board into galaxies. Each has one dot at its center, and looks the same after half a turn around it.

- **Generation.** The puzzle is from Simon Tatham's Portable Puzzle Collection. The generator and solver in `crates/galaxies/src/{solver,generator}.rs` are Dally's own. Galaxies are grown at random until they fill the board. Then a few at a time are taken out and grown again, where the solver got stuck, or where they're small. Every puzzle has one solution, and you can reach it by logic. The tests check this, and count the solutions by brute force.
- **Sizes.** 7×7, 8×11, and 10×14. The longer ones turn sideways on wide screens.
- **Levels.** As in Sudoku, a puzzle's level is the hardest step it needs. The tests check that no easier level finishes it. There's no level that needs guessing.
  - Easy: a square's opposites, and what's beside it.
  - Medium: also how far each galaxy can reach.
  - Hard: also joining a galaxy that's in two pieces, and following what a square means for up to four more.
- **Telling them apart.** Claimed squares are a rounded shape set in from the grid, around a hollow dot. A finished galaxy is filled to its lines, and its dot is solid. In every theme, light and dark, lines are at least 3:1 against finished galaxies and 5:1 against claimed squares, and notes are at least 4:1 against the board.
- **Play.**
  - Click or tap near an edge to draw a line, and again to take it away. Drag to draw along several.
  - Or drag from a dot to claim the squares you pass, and their opposites. Click or tap a dot in the middle of a square to claim just that one.
  - Drawing lines automatically is an option, and it's off at first. It adds the ones that have to follow: around a claimed square, wherever the next one can't be in the same galaxy because it's taken, or its opposite is taken or off the board. A line you draw beside a claimed square shows up opposite it too.
  - Back up while dragging to take squares back. Later, drag from a claimed square to let go of what you pass.
  - A drag keeps showing where it isn't allowed, dashed and in red, with whatever is in the way filled in.
  - **Notes.** Drag from a dot with the right button to leave a short tick in a square, pointing at the dot, and one in the opposite square. The tick shows while it's being dragged. A square can have several. With Notes on, the left button or a finger does the same. So does holding a dot before dragging from it.
  - Drag a tick to another square to move it, or back to its dot to take it away. Claiming a square erases its ticks, with their opposites.
  - The game doesn't say which dots a square could belong to, and it doesn't take notes away just because they stop fitting. That's for you to work out.
  - Hold or right-click a square to erase what's claimed there, or its notes. On a dot, that erases everything it has claimed.
  - A region closed off with lines is finished if it has one dot and is symmetrical. Its squares don't have to be claimed.
  - A claimed square that isn't joined to its dot yet has a heavier tick, pointing at it.
  - Broken rules are marked: squares closed off from any dot, or from their own, and a closed region that isn't symmetrical. One with two dots isn't, since it may only need more lines.
  - Undo and redo are unlimited, cover Start over, and survive closing the app. A whole drag is one undo.
  - Hint works in steps: where to look, then why, then it claims the square if you ask, along with those around its dot. The tests check that every hint is right.
  - Check says whether anything so far is wrong. Notes aren't checked. Nothing is checked unless you ask, apart from the broken rules.
  - Starting a new puzzle by accident is fine: Restore last puzzle brings the old one back.
  - It's solved once every galaxy is closed off with lines, or every square is claimed. Each galaxy then turns half way around its dot, and looks the same as before.
  - Options cover the marks for broken rules, drawing lines automatically, and which side the buttons sit on.
- **Looking at boards.** `cargo run --release -p dally-galaxies --example galaxies -- 1` prints a board of each kind with its solution, how long they take to make, and how often each kind of step comes up. The number is the first seed.
- **Nothing is counted.** There's no timer, score, or mistake count. Only the puzzle you're on and your options are stored.
- **Keyboard.** Arrow keys move, and Shift with an arrow draws a line on that side. Enter on a dot picks it up, and then claims squares for it, or notes them with Notes on. On the dot itself, Enter claims the square, then lets go. Space turns Notes on or off, Backspace erases, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, C checks, N starts a new puzzle.

## Shimmy

Slide the blocks around a small tray, with only a few empty squares, to get the main one to the opening at the bottom, and out.

- **Sizes.** 4×4, 4×5, and 5×5. The size and the level are separate, and every level comes in every size.
- **What varies.** For each puzzle, the game picks the shape of the main block (2×2, 1×2, 2×1, 1×3, or 2×3, across by down), which columns the opening is in, how many squares are empty (two to four), and how many tall and wide blocks there are. Each empty square makes puzzles a lot shorter, so harder levels have fewer. The three-long blocks need at least three.
- **Generation.** `crates/shimmy/src/level.rs` fills a tray at random. `search.rs` then finds every position that can be reached from there, and works back from those where the main block can go straight out. That gives the fewest moves for each one, and the game picks one that suits the level. The mixes of blocks it can choose are ones with at most 250,000 positions to look through, which keeps hints quick too. On a desktop, a board takes 15 ms or less on average, and so does a hint at the start of a puzzle.
- **Moves.** A move is one block sliding any distance, around corners too, before another one moves. The main block only goes out in a straight line, so coming in from the side and then going out is two.
- **You can't get stuck.** Every slide can be reversed, so any position you reach can still be solved.
- **Levels.** They go by the fewest moves, whatever the size, with gaps between them so they're clearly apart.
  - Easy: 9 to 15. It's enough to keep bringing the main block closer.
  - Medium: 21 to 29. That stops working, and other blocks have to go the long way around first.
  - Hard: 39 to 56. There's a lot more to look through, and the main block usually has to back away.
  - Expert: 76 to 139. The main block backs away several times.
- **Play.**
  - Drag a block to slide it. It can turn a corner in one drag. It stays on the lines between places it can really get to, so it never overlaps another.
  - Tap a block that has only one place to go, and it goes there. With more than one, it's picked up, and dots show where the next tap can send it.
  - The last move is yours too. When the main block can go straight out, the arrows below it stand out, and it goes when you drag it down or tap it.
  - Sliding the same block again is part of the same move, and putting it back takes the move away.
  - Hint shows the next block on a shortest way out, and where it goes. Press it again, or Slide, to do it. The tests check that hints alone solve a board in the fewest moves.
  - Undo and redo are unlimited, cover Start over, and survive closing the app. Undoing takes the move off the count.
  - Starting a new puzzle by accident is fine: Restore last puzzle brings the old one back.
  - Options cover the number of moves, and which side the buttons sit on.
- **Blocks.** Each theme has its own material: wood for Dalliance, cut stones for Amethyst, copper for Ember, sea glass for Ocean, and garden stones for Sage. Only the main block has a picture, so it stands out, and it's drawn for each shape it comes in. All but Dalliance's compass rose come from the theme's card back: the step cut, the burning sun, the waves, and the wreath. They're SVG drawings in `web/src/blocks/`, and the shapes alone tell them apart. They aren't covered by the MIT license: see [License](#license).
- **Looking at boards.** `cargo run --release -p dally-shimmy --example shimmy -- 1` prints a board for each size and level, and how long they take to make. The number is the first seed.
- **Nothing is kept.** Your moves show as you play, and the fewest possible once it's solved. Both go when the puzzle does. There's no timer or score.
- **Keyboard.** Arrow keys move between blocks. Space picks one up, then the arrows slide it, and Space puts it down. U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, N starts a new puzzle. For screen readers, each block is read with its shape, where it is, and which ways it can go.

## Mahjong Solitaire

Clear a stack of tiles by matching free pairs. A tile is free when nothing is on top of it and its left or right side is open. Any two flowers match, and so do any two seasons.

- **Dealing.** `crates/mahjong/src/deal.rs` takes the full stack apart face down, two free tiles at a time, then gives each pair its faces. Every board can be cleared, since that order clears it. The tests check this for every shape at every level.
- **Levels.** What makes a board hard is how many tiles share a face. With two, there's no choice to get wrong. With four, you choose which to pair, and the wrong choice can block you.
  - Easy: two of each, so any order of matches clears the board.
  - Medium: a few faces have four, or more on a large board.
  - Hard: as many as possible have four, as in a full set.
  - Matching at random clears every Easy board, about 55% to 90% of Medium ones, and 35% to 80% of Hard ones, depending on the shape.
- **Shapes.** Lantern, Pagoda, Gate, Butterfly, and Fortress are 8 or 9 tiles wide, for phones held upright. Bridge, Islands, Fish, and Turtle are for wider screens. The New board sheet leaves out any whose tiles would be too small to read on your screen. There are enough faces for 72 tiles at Easy and 108 at Medium, so Fortress and Fish start at Medium, and Turtle is always Hard.
- **Adding a shape.** Shapes are data, in `crates/mahjong/src/shapes.txt`, and the top of the file explains the format. A new one needs no code. The tests check that it's sound. A saved game keeps its own copy of where its tiles are, so changing a shape never spoils one.
- **Solver.** Once it's settled which tile goes with which, the order hardly matters: taking a free pair never hurts. So `solver.rs` searches over ways to pair each set of four, not over moves. It's exact, apart from a limit on how long it looks. The tests compare it with trying every move on small stacks.
- **Tiles.** The 42 faces are an original set, in `web/src/tiles/`. They take their colors from the theme. No two differ only by color. The characters have small numerals and the winds have letters, so nobody has to read Chinese to play. The drawings aren't covered by the MIT license: see [License](#license).
- **Telling layers apart.** Each layer is lighter than the one below, and sits a tile's thickness up and to the left, so the sides of every tile show. The colors on the faces are at least 4.5:1 against the tile in every theme, light and dark, down to the lowest layer.
- **Play.**
  - Tap a free tile to select it, then one that matches. Tap it again to let go of it. A tile that isn't free shakes.
  - Undo and redo are unlimited, cover Start over, and survive closing the app.
  - Hint points out a pair that leaves a board you can still clear, then matches it if you ask. The cross, or Esc, dismisses it.
  - If there's no way to clear the board from here, or no moves are left, Go back undoes to the latest point where there is one.
  - Starting a new board by accident is fine: Restore last board brings the old one back.
  - Options cover dimming the tiles that aren't free, and which side the buttons sit on.
- **Looking at shapes.** `cargo run --release -p dally-mahjong --example shapes -- 1` draws every shape, and shows how often random play clears it and how long the solver takes. The number is the first seed.
- **Nothing is counted.** There's no timer, score, or count of moves. Only the board you're on and your options are stored.
- **Keyboard.** Arrow keys move between free tiles, Space selects or matches, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, N starts a new board, Esc clears the selection.

## Hearts and Spades

Card games for you and three computer players: West, North, and East. They share a core, `crates/tricks`, and a table, `web/src/games/tricks.ts`. What differs is in `hearts.ts` and `spades.ts`.

- **Hearts.** Take as few points as you can. Each heart is 1, and the Q♠ is 13.
  - Pass three cards to the left, then to the right on the next hand, then across. On the fourth, everyone keeps theirs.
  - The 2♣ leads, and no points can be played on the first trick unless there's nothing else. Hearts can't be led until one has been played, and the Q♠ doesn't count as one.
  - Take every point, and everyone else gets 26 instead.
  - The game ends when someone reaches 100, and the lowest score wins. Players can tie.
- **Spades.** You and North are partners, against West and East. Spades are always trumps.
  - The player to the left of the dealer bids first, and leads. You deal the first hand, and then the deal moves to the left. A D marks the dealer.
  - Each player bids how many tricks they'll take. Partners add their bids together. Making the total scores 10 for each trick bid, and missing it loses as much.
  - Extra tricks are 1 point each, but every ten cost 100.
  - A bid of nil is worth 100 if you take no tricks, and loses 100 if you take any. Those tricks count as extra, and don't help your partner's bid.
  - Spades can't be led until one has been played.
  - The game ends when a side reaches 500, and the higher score wins. If they're level, they play another hand.
- **Scores.** What's by a player's name is only ever about this hand: points taken in Hearts, and the bid and tricks taken in Spades. The score for the game is in the top corners, labeled.
- **Shorter games.** An option ends Hearts at 50 and Spades at 250. A change waits for the next game if you've already started.
- **Computer players.** `crates/tricks/src/player.rs` is Dally's own. For each card, a hard player deals out the cards it can't see at random, 240 times, tries each card it could play in every one of those deals, and plays the one that does best on average. Passing and bidding work in much the same way.
  - The deals fit what it has seen: who has run out of a suit, which cards it passed and to whom, and what everyone bid.
  - It gets a `View`, which has no one else's cards in it, and its random numbers come from that view too. The tests swap the hidden cards around and check that it still does the same thing, at every level.
  - The players inside those deals follow a few fixed rules (`simple.rs`).
- **Levels.** Options sets each computer player to Easy, Medium, or Hard, which is the default. If they differ, bars by each name show the levels.
  - Easy follows the fixed rules, and doesn't count cards: it remembers only the trick on the table, and whether the Q♠ has gone. It never bids nil.
  - Medium plays like Hard, but with 15 deals for each card. It bids a little less, and nil only on a very good hand, since it's likelier to miss.
  - A change takes effect from that player's next move. It leaves undo and redo alone, so redo brings back what was played. Hints are always from a hard player.
  - Each game keeps its own levels, in its save. A new game starts with the same ones.
  - The tests check that each level beats the one below. This is how they do against players that follow the fixed rules and do count cards, over 800 hands. To measure it again, run `cargo run --release -p dally-tricks --example match`.

    | Level | Hearts, points a hand (6.5 is average) | Spades, points a hand | Spades bids missed |
    |---|---|---|---|
    | Easy | 7.0 | 34 to 37 | 10% |
    | Medium | 5.2 | 39 to 26 | 12% |
    | Hard | 4.5 | 58 to 19 | 5% |

- **Play.**
  - Tap a card to play it. On your turn, the cards you can play are raised, and the rest fade.
  - On a phone held upright, your hand is in two rows, so there's room to tap each card.
  - A finished trick stays for a moment, with the winning card outlined. Tap the table to move on sooner, or play your next card if it's your lead. An option waits for a tap every time.
  - Cards passed to you are outlined until you play your first.
  - Undo takes back your last card, and everything played since. Undo and redo are unlimited, go back through every hand, cover Start over, and survive closing the app. The computer players do the same again if you do.
  - Hint says what a computer player would do in your place, going only by what you can see, and why. It does it if you ask. The cross, or Esc, dismisses it.
  - Starting a new game by accident is fine: Go back returns to the old one, until you make a move in the new one.
- **No record is kept.** The score lasts only as long as the game. Only the game you're on and your options are stored.
- **Keyboard.** Arrow keys move, Space plays, picks, bids, or moves on, Enter presses the button under the table, U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, N starts a new game, Esc dismisses the hint. For screen readers, each card played is announced, and so is who took the trick.

## Mancala

Pick up all the stones in one of your pits, and drop them one at a time into the pits that follow. Whoever has more stones in their store at the end wins. Mancala is a whole family of games. This is the version most people know from a folding wooden board, also called Kalah.

- **Rules.**
  - Stones go counterclockwise, one in each pit and one in your own store as you pass it. The other store is skipped.
  - If the last stone lands in your store, you go again.
  - If it lands in an empty pit on your side, and there are stones in the pit across from it, you capture all of them. With nothing across, it stays where it is.
  - When either side is empty, the game ends, and the other side keeps the stones left on it.
- **Opponents.** The computer, or someone beside you on one device.
- **Going first is an advantage,** so it goes to the other side in each new game. The New game sheet can change that, and also has how many stones each pit starts with, from three to six.
- **The computer player.** `crates/mancala/src/player.rs` is Dally's own. It tries every move and every reply, a set number of moves ahead, and picks the one that leaves it furthest ahead. Going again counts as another move. Nothing is hidden in Mancala, so it sees only what you do.
  - Easy looks only at the move it's making, and half the time it doesn't look at all.
  - Medium looks 2 moves ahead, and Hard looks 10.
  - Hard took at most 7 ms for a move in a browser on a laptop, over 16 games.
  - The tests check that each level beats the one below, and that a beginner can beat Easy. The beginner in them notices a move that goes again or captures half the time, and otherwise picks any pit. To measure it again, run `cargo run --release -p dally-mancala --example mancala`. Each game starts with three moves at random, so they aren't all alike. These are the games won out of 400, by how many stones each pit starts with:

    | | 3 stones | 4 | 5 | 6 |
    |---|---|---|---|---|
    | A beginner against Easy | 47% | 45% | 47% | 46% |
    | Medium against Easy | 89% | 95% | 98% | 97% |
    | Hard against Medium | 79% | 87% | 94% | 99% |

- **Play.**
  - Tap a pit to sow from it. Stones drop one after another, and a big handful goes faster. Tap anywhere to skip to the end, or tap your next pit if you go again.
  - Afterwards, a dashed white line marks where the stones came from, a yellow one where the last of them landed, and a dashed yellow one the pit it captured from.
  - Point at a pit, or press and hold it, to see where its stones would go before you sow.
  - A number beside each pit counts its stones. Yours are bold on your turn.
  - On a phone held upright, the board stands on end, with your pits on the left and your store at the bottom.
  - Hint picks a pit as Hard would, and says what's good about it: you go again, you capture, or you stop a capture. Press it again, or Sow, to do it.
  - Against the computer, undo takes back your last move and everything since. With two people, it takes back one move. Undo and redo are unlimited, cover Start over, and survive closing the app. The computer does the same again if you do.
  - Starting a new game by accident is fine: Restore last game brings the old one back, until you make a move in the new one.
  - With reduced motion on, stones appear in each pit in turn without crossing the board.
- **Boards and stones.** Each theme has its own: glass beads on walnut for Dalliance, cut stones on marble for Amethyst, coals on iron for Ember, shells in sand for Ocean, and seeds in clay for Sage. They're SVG drawings in `web/src/stones/`, and look the same in light and dark. The kinds of stone in a set all count the same. They aren't covered by the MIT license: see [License](#license).
- **No record is kept.** Only the game you're on is stored.
- **Keyboard.** Arrow keys move between pits, and across to the other side. Space sows, or skips ahead. U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, N starts a new game, Esc dismisses the hint. For screen readers, each pit is read with its stones and whether it would go again or capture, and each of the computer's moves is announced.

## Tumble

Swap two neighboring tiles to line up three or more of a color. They go, the tiles above fall, and more drop in to fill the gaps. New ones never stop coming. Some squares start covered. Clear a tile on one to uncover it, and uncover them all to finish.

- **Covered squares.** Only the square counts, not the tile that started on it. Any way of clearing a tile works, chain reactions and power-ups included, and so does a tile turning into a power-up. Each board gets one of 11 layouts, such as the corners, a ring, or a V.
- **Levels.** Medium has more colors than Easy, which means fewer swaps to pick from and shorter chain reactions. Hard has as many as Medium, but each covered square has two layers, and takes two clears. Six colors on Hard made it a wait for the right tiles: most swaps uncovered nothing, even when aimed. These are for 400 simulated games each:

  | | Board | Colors | Layers | Swaps, following hints | The best of 4 swaps | At random |
  |---|---|---|---|---|---|---|
  | Easy | 7×9 | 4 | 1 | about 8 | about 12 | about 19 |
  | Medium | 8×10 | 5 | 1 | about 16 | about 27 | about 44 |
  | Hard | 8×10 | 5 | 2 | about 26 | about 42 | about 74 |

- **Points.** Only endless games show them. Each tile is worth 10. A swap can set off a chain reaction, and tiles are worth 10 more at each step of it: 20 at the second, 30 at the third, and so on. Each power-up that goes off adds another 10 to every tile in its step. They're only for the board you're on.
- **Power-ups.** A longer line leaves one behind, where you swapped or in the middle. It goes off when it's cleared, and can set off others. Options lists them.
  - 4 across clears its column, and 4 up clears its row. Both keep their color.
  - An L or a T clears every tile around it, and keeps its color too.
  - 5 in a line has no color. Swap it with any neighbor to clear every tile of that color. Swapping two of them clears the board. If another power-up clears it, it takes the most common color.
- **Combining power-ups.** Any two neighboring power-ups can be swapped, even if that lines nothing up. The two go off together:
  - Two that clear lines clear a row and a column, which cross.
  - A line and a burst (from an L or a T) clear three rows or three columns, around the burst. At an edge, they're the three nearest.
  - Two bursts each reach two squares instead of one.
  - A prism (from 5 in a line) and any of those turn every tile of that color into the same power-up, and they all go off. For points, the turned ones don't count as power-ups, or one swap could be worth more than the rest of the game.
- **Losing.** A board is lost if squares are still covered and no swap does anything. None of the simulated games ended that way. Undo still works, so you can go back and try another way. There's no limit on swaps or time.
- **Endless.** A switch in Options uncovers everything and counts points instead, so it ends only when no swap is left. Hard has a sixth color here. On Easy and Medium that hardly ever happens. On Hard, about a quarter of games end within 3,000 swaps if you pick them at random.
- **Hints play fair.** The game knows which tiles come next, but you don't. So a hint is the swap that looks best from what's on the board, and uncovering squares counts most.
- **Balance.** The tests play 100 boards at each level by following the hints, and fail if more than a few are lost or they take too long. They also check the rules against a second version, written as plainly as possible. To compare the levels, run `cargo run --release -p dally-tumble --example tumble`.
- **Tiles.** They're [Windfall](#windfall)'s bubbles, so they differ by shape or pattern as well as color, and change with the theme. A switch in Options, off at first, makes them its critters instead. They watch the tile you pick up or a hint, and their eyes go wide when they're about to clear. The two games share the marks for power-ups, in `web/src/marks.ts`.
- **Controls.**
  - Drag a tile toward a neighbor, or tap one and then the other. A swap that lines nothing up slides back.
  - Tap anywhere to skip to the end of a chain reaction.
  - Undo and redo are unlimited, cover Start over, and survive closing the app. The same swap always brings the same tiles.
  - Press Hint again to make the swap it shows.
  - With reduced motion on, a swap goes straight to how it ends.
- **Keyboard.** Arrow keys move, Space picks a tile up, and then an arrow swaps it. U or ⌘Z undoes, R or ⇧⌘Z redoes, H gives a hint, N starts a new board, and Esc puts the tile down.

## Pinball

Launch a ball, keep it in play with the flippers, and score points from everything it hits. The theme picks the table: Ember has the forge, Ocean has the reef, Sage has the kitchen, Amethyst has the mine, and Dalliance has the arcade. It's in beta while the rest of the plan in [issue 67](https://github.com/ajcarbine/dally/issues/67) gets built.

- **Play.**
  - Press the left or right half of the screen for that side's flippers, and hold to keep them up. The space around the table counts too.
  - While the ball is on the plunger, drag down anywhere and let go to launch it. How far you pull decides how hard it goes. A weak launch rolls back for another try. Drag back up to call it off.
  - A quick flick up, left, or right nudges the table. There are two nudges, and each takes 8 seconds to come back. Dots under the flippers show how many are ready, once you've used one. Nothing punishes you for using them.
  - A game is three balls. One lost within 8 seconds of its launch comes back, once. When the last one is lost, it shows your points, your best ball, your longest run of hits between flips, and what you lit and made. Nothing is kept after that.
  - Leaving pauses the game. A press starts it again and works that side's flippers, so you can take back a ball you were holding. It takes a second to get back up to speed.
  - Slower ball, in Options, runs everything at 70%. It starts out on if your device is set to reduce motion, which also stops swelling, pulsing, shaking, and spinning.
  - Changing the theme changes the table. Each table keeps its own game, and Start over can be taken back until the next launch.
- **The forge.**
  - *Pieces.* The table asks for one thing at a time: heat, hammer, bend, or quench. The word and the piece are in the middle, and an arrow is filled in, or rings go around the bumpers, to show where. The pieces are a nail, a horseshoe, a key, a bell, and a sword, and then around again with more hammering. A finished one is worth 10,000 points for each made so far, and every third adds a ball, up to five.
  - *Lanterns.* Each of the five fills as it's hit. With all of them lit, everything scores twice as much for 25 seconds. Then they go out, and take more hits next time, for three times as much, and so on up to five.
  - *Bellows.* At the bottom of each outside lane, a full bellows blows the ball back up. Each new ball starts with both full, and knocking down the three targets on a side fills that side's again.
  - *Ramp and tunnel.* The ramp drops the ball above the anvils. The tunnel goes behind the furnace and comes out over the left flipper, with openings along the way that show the ball. Each one within 6 seconds of the last is worth more. A ball that's too slow rolls back down.
  - *Lanes.* Flippers also shift which lane lights are lit. The three on top double what the bumpers score, up to twice, until the ball is lost. The four at the bottom bring back a ball that's lost in the next 8 seconds.
- **The reef.**
  - *Tide.* Knocking down either bank of three targets brings the water in over the flippers, and a second brings it higher. It goes out by itself in about half a minute, so the top of it shows how long is left. Under water a ball is lighter and slower, which makes it easier to catch and harder to send far. While the water covers the lanes on the outside, it lifts a ball back up them.
  - *Treasures.* The jobs work as in the forge: dive to the wreck, bounce off the jellyfish, float it on the tide, surf the wave, and haul it in at the lifebuoy. The treasures are an anchor, a ship's wheel, a diving helmet, a spyglass, and a chest.
  - *Shells.* They work as the lanterns do. A lit one is open, with a pearl in it.
  - *Wreck and lifebuoy.* Each has a roof, so a launch can't drop into it. The wreck throws the ball into the jellyfish, and the lifebuoy rolls it to the left flipper.
  - *Wave and cave.* The wave is a ramp that lets go above the lanes. The cave is a tunnel that comes out over the right flipper.
  - *Lanes.* There are four on top instead of three.
- **The kitchen.**
  - *Chopping.* A carrot, a cucumber, and a radish lie on the cutting board. A hit chops one in half, a hit on a half makes two slices, and a slice that's hit is gone. The pieces are always where the whole one was, so none can turn up inside the ball. When the board is clear, fresh ones come after 4 seconds, but never under a ball.
  - *Dishes.* The jobs work as in the forge: chop, sizzle on the pans, stir the pot, season at the spice rack, simmer, and serve through the hatch. The dishes are a salad, a soup, a skewer, a pie, and a stew. The vegetables are in the way of the hatch until they're chopped.
  - *Produce.* It ripens as the lanterns fill.
  - *Steam.* The pots at the bottom of the outside lanes work as the bellows do. The four jars of the spice rack fill the left one, chopping a whole vegetable up fills the right one, and clearing the board fills both.
  - *Pot and hatch.* The pot boils over and throws the ball up to the lanes. The hatch has a roof, so a launch can't drop into it.
  - *Swirl and drain.* The swirl is a ramp that goes around the pot and drops the ball in. The drain is a tunnel that comes out over the right flipper.
- **The mine.**
  - *Geode.* Each hit cracks it a little more. The fifth opens it, and two more balls roll out. While it's open, every hit on the crystals inside scores. Once there's only one ball left, there's a whole geode again, and each takes three more hits than the last, up to 14.
  - *Several balls.* They bounce off each other, and the flippers and nudges work on all of them. Losing one costs nothing while there's another in play. Opening a geode also brings back the time in which a lost ball comes back.
  - *Stones.* The jobs work as in the forge: chip at the minerals, haul up either ramp, blast, crack the geode, dig in the shaft, and polish in the tumbler. The stones are an ammonite, an agate, a trilobite, a quartz, and an amethyst.
  - *Gems.* They work as the lanterns do. Each is a pale outline until it's found.
  - *Dynamite.* Knocking down the three sticks on a side sets that side's charge, at the bottom of the lane on the outside. It works as the bellows do, and its handle is up while it's ready.
  - *Shaft and tumbler.* The shaft throws the ball toward the minerals, and has a roof, so a launch can't drop into it. The tumbler rolls it toward the right flipper.
  - *Track and tunnel.* The track for carts goes over the hill and comes down to the left flipper. The tunnel comes up over the lanes.
- **The arcade.** It's a pinball machine from the sixties, about pinball.
  - *Little machine.* There's a machine on the table that can be played. Three cards guard it. With all of them down, the way in opens, and the next ball through it dives in: the view follows until the little machine fills the screen, and the same two buttons work its flippers. Everything in there scores twice as much. Losing the ball there costs nothing. It comes back out on the table, and a ball lost in the next 4 seconds is returned. The cards stand up again once a ball has gone in.
  - *Through both.* The little machine has a tinier one on it, which is a picture of the table it's on. Its nine cards stay down from one visit to the next, and from one ball to the next. Three are in front and three are on each side, and an arrow is lit in front of each three while any of them are up. With all of them down, a ball shot in comes out on the table, for 25,000 points.
  - *Suits.* The jobs work as in the forge: bump, go up the ramp or through the tunnel, deal the cards on a side, sink one in the saucer, and scoop one at the top of the lane on the right. Each suit ends with a dive.
  - *Lamps.* They work as the lanterns do, but there are four.
  - *Springs.* At the bottom of each outside lane, they work as the bellows do. Knocking down a side's three cards resets that side's.
  - *Reels.* The points are on reels, which roll forward from one digit to the next.
- **Motion.** `crates/pinball/src/game.rs` moves the ball in steps of 1/1000 of a second, so a slow screen plays the same game as a fast one, and the fastest ball only moves a fifth of its radius in a step.
  - Slow contacts don't bounce, so a ball can roll along a flipper, and come to rest on one that's held up.
  - A straight flipper sends nearly every shot the same way. On its way up, it acts as if it were rounded, so the closer the ball is to the end, the further across the table it goes. Letting a held ball roll for another quarter of a second takes a shot from straight up to about 45° across.
  - Bumpers and slings send the ball off up to 5° from where they should, so it never settles into a loop. The numbers behind that are saved with the game.
  - A ball that hasn't got anywhere for 3 seconds, with no flipper held, gets a shove.
- **Tables are text.** Each is a file in `crates/pinball/src/tables/`, and `plain.txt` explains the words they use, including the ones for jobs. The screen draws whatever the core reads from it, so a new layout takes no new code.
- **How a table looks and sounds.** `web/src/tables/index.ts` has each table's artwork and sounds, and which of its ramps are drawn as tunnels. The drawings are symbols with ids such as `pb-bumper-0` in an `.svg` file named for the table. Anything without one gets a plain shape, which is all the plain table has. No theme uses that one now. `theme` is the one a table is for. The forge, the reef, the kitchen, the mine, and the arcade have their own colors, light and dark, and their own sounds. The fair is still in the code, with its artwork and sounds, but no theme uses it. A little machine has its own drawings, in a file that ends in `-small`, with ids that start with `pb-small-`. A table without sounds borrows the theme's. The drawings aren't covered by the MIT license: see [License](#license).
- **Nothing depends on color.** A lit lantern has a flame in it, and a lit shell has a pearl. Produce is only an outline until it's ripe, and so is a gem until it's found, and a lamp's star only shows once it's lit. A lit lane light has a dot in it, a target that's down is only a slot, a full bellows stands open, a full pot's lid is up, so is the handle of a charge that's ready, and a spring that's ready stands tall. Vegetables to chop, and a geode to crack, have dashed rings around them. The little machine has a bar across the way in until it's open. A one-way gate is a thin metal door that stands a little open, the way a ball goes through. A ball on the other side pushes it shut.
- **Light.** It comes from the upper left on every table, so shadows fall to the lower right, and the edges of walls that face it are brighter. `FALLS` in `web/src/games/pinball.ts` is the direction, and a table's own drawings have to match it.
- **Drawing.** The table is a few SVGs that are never drawn again. Everything that moves is an element of its own that's only ever transformed, as in Rubble.
- **Saving.** A save has everything in motion, down to how far around a spinner is. One from before there were points still opens, on the plain table, with its ball where it was.
- **Judging the feel by numbers.** `cargo run --release -p dally-pinball --example shots` prints where shots go from along a flipper, what each launch hits, and how long balls last for a few simulated players. Add `-- 3` for the fourth table in the list, and `aim` or `play` after that for only the shots or only the players.
- **Tests.** Simulated players, some careful and some only mashing, play over an hour in all. The tests check at every step that the ball isn't in or past anything, or stuck.
- **Keyboard.** Left and right arrows are the flippers. Hold Down or Space to pull the plunger, and let go to launch. Up, A, and D nudge up, left, and right. Esc or P pauses and resumes.

## Themes

Dally has five color themes, each with light and dark modes: Dalliance (the default), Amethyst, Ember, Ocean, and Sage. They come from Revere's theme kit. Each theme is a CSS palette in `web/src/themes/`, keyed by `data-theme` and `data-mode` on `<html>`. `web/src/style.css` maps that palette onto Dally's own tokens. `web/src/theme.ts` saves the player's choice (theme, plus Auto, Light or Dark) and applies it. You pick it under Look and sound, which opens from the ball in the theme's colors at the top right of the home screen and every game.

Each theme has its own card back for the card games: a trellis with all four suits for Dalliance, a cut stone for Amethyst, a burning sun for Ember, waves for Ocean, and a wreath for Sage. They're grayscale SVG masks in `web/src/card-backs/`, colored from the theme's tokens, so one drawing serves light and dark. A theme without one gets Dalliance's. The drawings aren't covered by the MIT license: see [License](#license).

The card fronts are in `web/src/card-fronts/`. Number cards show their pips, laid out in `index.ts`, and none are upside down. The aces, jacks, queens, and kings are SVG drawings in the style of cut paper: the suit's color, with the details cut out, and a little gold. `index.css` colors them from the theme's tokens, so one drawing serves light and dark. Each of the twelve face cards is a different person, in profile, and each ace has its own plant: laurel for spades, roses for hearts, oak for clubs, and bellflowers for diamonds. These drawings aren't covered by the MIT license either.

## Sound

Dally can play short, quiet sounds for the things you do. They're off until you turn them on under Look and sound, with one switch for all of Dally. Every game has them.

- **Made in code.** `SOUNDS` in `web/src/sounds.ts` lists every sound, as a few tones or bursts of noise, and `web/src/sound.ts` plays them with Web Audio. So there's nothing to download or license, apart from cards. The pitch varies slightly each time.
- **Each theme has its own.** Amethyst is glass, Ember is a forge, Ocean is water, and Sage is wood and strings. `THEMED` lists what each one changes: everything but cards, which sound real in all of them. Anything it leaves out comes from `SOUNDS`, which is also Dalliance's set, so a new sound or theme works before the rest is written. A win plays the same tune in all of them. Picking a theme plays a sound from it.
- **Pinball's tables can have their own.** The forge's are in `web/src/tables/forge-sounds.ts`. They're made from Ember's hammer and anvil, and everything that rings is on the winning tune's scale. A harder hit is louder and brighter, and the anvils climb the scale as a run gets longer. The reef's are in `reef-sounds.ts`: slaps on water, with drops landing a little way off, and only thumps and bubbles when the ball is under. The kitchen's are in `kitchen-sounds.ts`: a knife going through greens to a wooden board, wooden spoons on pans, a simmering pot, a pepper mill, and a kettle's whistle. Broad swells of noise are left to the reef, apart from a short puff from the pot, since steam made of them sounds like its tide. A chop is many small snaps and then a knock, because a burst of hiss over a knock is a snare drum. The snaps are all over before the knife lands, and start about 60 ms ahead of it. Any closer, and the ear can't tell which came first. The board is never in tune: it's six short tones that don't line up, with a tick from the knife's edge, because one clear note is a xylophone. For the same reason, chops in a row stay at about one pitch. The mine's are in `mine-sounds.ts`: a pick on rock, hollow knocks, a cart on its rails, a tumbler, a muffled blast, and crystals that ring. What's hollow has only odd overtones, as a pipe that's closed at one end does. Rock is a few short tones that don't line up, with no hiss. The cave's echo is the same sound again, quieter and without its high part, 0.21 seconds later. The fair's are in `fair-sounds.ts`: kazoos, a clown's horn, slide whistles, rubber ducks, a drumroll and a cannon, a music box, and the clicker on a prize wheel, which ticks as each vane of a pinwheel goes by. A kazoo is two buzzes that are almost the same, and it scoops up to each note as a voice does. The arcade's are in `arcade-sounds.ts`: a box of chimes, a bell, coils that thump, reels that click, and the knocker, a rod that hits the inside of the cabinet, which machines had before they had speakers. In the little machine, all of them are higher, shorter, and quieter. `playParts` plays them.
- **Explosions are all noise.** One clear note sliding down sounds like a drum, so `blast` has none. Low sounds are also squared off with `drive`, since a phone's speaker can't play deep bass but can play the overtones that adds.
- **Starting cleanly.** A sound is set to start 15 ms ahead. Any later, and part of its soft start can be lost, which makes a click.
- **Cards are recordings.** They're from Kenney's Casino Audio pack, which is CC0 (see the [notice](web/src/card-sounds/LICENSE)). `scripts/card-sounds.py` trims them, so they play right away. Dealing plays ten in a row, never quite the same way twice.
- **Breaking hearts.** The first heart of a hand in Hearts, or the first spade in Spades, plays `break` just after its card, whoever plays it. Each theme breaks something of its own, such as a geode in Amethyst or an oar in Ocean.
- **Playing one.** Call `play` where a move is made, not where the board is drawn, since undoing and resuming draw it too. The same sound twice within 45 ms plays once, so many things at once don't pile up. In a puzzle that marks broken rules, `moveSounds` plays the move, or `wrong` if it adds a mark.
- **Never the only sign.** Sound tells you nothing the screen doesn't. A mistake has its own sound only if the board marks it, such as a repeated digit in Sudoku or a bulb lit by another in Light Up. Any other wrong move sounds like a right one, since finding those is what Check is for. A move that isn't allowed makes no sound.
- **Phones.** Dally asks iPhones to mix its sounds with music that's already playing, and to follow the silent switch. A web page can't tell when an Android phone is on silent, so there the media volume is what counts.

## Adding a game

1. Add a core crate in `crates/<game>`, with tests.
2. Wrap it in `crates/wasm/src/lib.rs`.
3. Add a screen in `web/src/games/<game>.ts`. `web/src/ui.ts` has the message strip and options sheet that Sudoku, Solitaire, Signpost, Windfall, Rubble, Corral, Unruly, Loopy, Light Up, Whittle, Unequal, Bridges, Galaxies, Shimmy, Mahjong Solitaire, Hearts, Spades, and Tumble share. Pinball uses only the options sheet. For filling a square grid with numbers, `web/src/digits.ts` is the whole screen, and the game adds its own rules and wording, as Sudoku and Unequal do. For playing cards, use `web/src/cards.ts`. Put `appearanceButton` from `web/src/appearance.ts` last in the top bar. It needs no other code, unless the game moves on its own: then pause when it's clicked, as Rubble, Corral, and Pinball do. Give its moves sounds from `web/src/sound.ts` (see [Sound](#sound)).
4. Add an entry to the list in `web/src/games/index.ts`, with its name, category, and artwork. That gives it a card on the home screen, and its address.
5. If it's ported from someone else's code, credit them in the home screen's footer (`web/src/home.ts`) and under [Acknowledgements](#acknowledgements).

### Beta games

Every push to `main` is deployed, so mark a game that isn't finished as beta before merging it.

- **To put a game in beta,** add `beta: true` to its entry in `web/src/games/index.ts`. Its card has a "Beta" tag, and shows only when Beta games is on. Its address always works, so you can send it to someone to try.
- **To take it out,** remove `beta: true`. Keep its `id` and the key its saved game is stored under, so that pins and saved games carry over.
- **Saved games can change in beta.** If a new version can't read an old one, the core's `load` should return `None`, so that the game starts fresh instead of failing to open.

## Acknowledgements

Dally owes a great deal to [Simon Tatham's Portable Puzzle Collection](https://www.chiark.greenend.org.uk/~sgtatham/puzzles/). Its games and algorithms are a major source for Dally. Minesweeper's no-guess generator and solver are a direct port of its `mines.c`, and Signpost's are a port of its `signpost.c`. Unruly, Loopy, Light Up, Unequal, Bridges, and Galaxies are puzzles from the collection, with generators and solvers written for Dally. Files ported from the collection say so at the top and keep its copyright notice. The collection is © 2004–2024 Simon Tatham and contributors, used under the MIT license; its full license text is in [THIRD_PARTY_LICENSE-puzzles.txt](THIRD_PARTY_LICENSE-puzzles.txt). Simon Tatham hasn't reviewed or endorsed Dally.

## License

Dally's code is released under the [MIT license](LICENSE), © 2026 We Deftly LLC, except for:

- **The We Deftly house theme.** When it's added, it will live in `web/src/themes/wedeftly/`, with its own notice. All rights reserved by We Deftly LLC. Dally's default theme is MIT-licensed, so the project builds and runs without the house theme.
- **The card backs.** The drawings in `web/src/card-backs/` (the `.svg` files) are © 2026 We Deftly LLC, all rights reserved. If you publish a modified version, please leave them out or use your own. The [notice](web/src/card-backs/LICENSE) there says how to build without them.
- **The face cards and aces.** The drawings in `web/src/card-fronts/` (the `.svg` files) are © 2026 We Deftly LLC, all rights reserved, on the same terms. The [notice](web/src/card-fronts/LICENSE) there says how to build without them.
- **The bubbles.** The drawings in `web/src/bubble-sets/` (the `.svg` files) are © 2026 We Deftly LLC, all rights reserved, on the same terms. The [notice](web/src/bubble-sets/LICENSE) there says how to build without them.
- **The lights.** The drawings in `web/src/lights/` (the `.svg` files) are © 2026 We Deftly LLC, all rights reserved, on the same terms. The [notice](web/src/lights/LICENSE) there says how to build without them.
- **The blocks.** The drawings in `web/src/blocks/` (the `.svg` files) are © 2026 We Deftly LLC, all rights reserved, on the same terms. The [notice](web/src/blocks/LICENSE) there says how to build without them.
- **The Mancala boards and stones.** The drawings in `web/src/stones/` (the `.svg` files) are © 2027 We Deftly LLC, all rights reserved, on the same terms. The [notice](web/src/stones/LICENSE) there says how to build without them.
- **The Mahjong tiles.** The drawings in `web/src/tiles/` (the `.svg` files) are © 2026 We Deftly LLC, all rights reserved, on the same terms. The [notice](web/src/tiles/LICENSE) there says how to build without them.
- **The pinball tables.** The drawings in `web/src/tables/` (the `.svg` files) are © 2026 We Deftly LLC, all rights reserved, on the same terms. The [notice](web/src/tables/LICENSE) there says how to build without them.
- **The icon.** Dally's icon, in `src-tauri/icons/`, `web/public/icon.svg`, and `web/public/icons/`, is © 2026 We Deftly LLC, all rights reserved, on the same terms. The [notice](src-tauri/icons/LICENSE) there says how to build without it.
- **Names and logos.** "We Deftly", "Dally", and their logos are trademarks of We Deftly LLC. The MIT license covers the code, not the names. If you publish a modified version, please give it a different name and icon.
- **Third-party material,** which keeps its own license. This includes the code ported from Simon Tatham's collection (MIT, see above), the card recordings in `web/src/card-sounds/` (CC0, by [Kenney](https://kenney.nl/assets/casino-audio)), and any fonts that get bundled (SIL Open Font License).

Every build carries the license texts, including those of the libraries compiled into it. `scripts/licenses.mjs` gathers them into `web/public/licenses.txt`, which the app shows under Licenses on the home screen. The build stops if a library has no license text to include. Add the texts for any newly ported code or bundled fonts to that script.

The packaged apps also have Dally's own license, the card back, card front, bubble, light, block, Mancala, Mahjong tile, and icon notices, and Simon Tatham's license as files in a `licenses` folder, listed under `bundle.resources` in `src-tauri/tauri.conf.json`.
