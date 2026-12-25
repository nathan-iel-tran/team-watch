## 1. Model
- [x] 1.1 Tests first (`tests/model.rs`): claims in dispatch order, resume before new, skipped reasons, unknown queue, free slots, librarian and miner next times
- [x] 1.2 `src/model.rs`: `up_next`; refresh the `--once` snapshots

## 2. Page
- [x] 2.1 Page tests first (`tests/page/upnext.test.mjs`): `empty`, `healthy` and `github-down` at 390x844 and 1440x900
- [x] 2.2 `assets/app.js`, `app.css`: the Up next panel; mock-up in `design/refs/default-panel-a.html`
- [x] 2.3 Screenshots at 390 px and desktop in the PR

## 3. Docs and gates
- [x] 3.1 CHANGELOG feat-33
- [x] 3.2 `openspec validate feat-33-default-panel --strict` clean; `cargo test`, clippy, fmt, `npm test`
