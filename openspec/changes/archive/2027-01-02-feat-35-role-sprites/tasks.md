## 1. Loader and config
- [x] 1.1 Tests first (`tests/sprites.rs`): the default sheet loads and equals the generator's output; `sprites.path` replaces it; a missing directory, a missing file, a bad PNG, a bad `frames.json` and a row that does not fit each give the default plus the reason
- [x] 1.2 `src/sprites.rs`, `Config.sprites`, `Sources.sprites`, the local collector, `Model.sprites`
- [x] 1.3 The `make_sprites` generator example, `scripts/sprites/draw.rs`; `assets/sprites/sheet.png` and `frames.json`

## 2. Serving and snapshot
- [x] 2.1 Tests first: `/sprites/<rev>.png` serves the active sheet, another rev is 404; `--snapshot` inlines a `data:image/png` URI and holds no `/sprites/` reference; a bad path still exits 0 and names the reason on stderr
- [x] 2.2 `src/server.rs` route, `src/main.rs` inlining

## 3. Page
- [x] 3.1 Page tests first (`tests/page/captains.test.mjs`): eight cards in role order at 390x844 and 1440x900, idle animates with `steps()`, working, blocked and done states, the `?` with the reason, the custom sheet, no CSP violation, flow line rects unchanged
- [x] 3.2 `assets/index.html`, `app.css`, `app.js`: the strip
- [x] 3.3 Screenshots at 390 px and desktop for idle, working, blocked and done in the PR

## 4. Docs and gates
- [x] 4.1 README (`sprites.path`, the sheet format, the regenerate command) and CHANGELOG feat-35
- [x] 4.2 `openspec validate feat-35-role-sprites --strict` clean; `cargo test`, clippy, fmt, `npm test`
