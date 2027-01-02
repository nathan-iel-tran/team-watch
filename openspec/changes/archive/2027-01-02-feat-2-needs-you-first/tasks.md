## 1. Model and sources
- [x] 1.1 Tests first (`tests/sources.rs`, `tests/state.rs`, `tests/model.rs`): `Record.question` and `Config.max_run_minutes` (default 90, 0 rejected); job `question`; no label-echo reason; `needs_you_first.title`; stuck kinds `process_gone`, `overrun`, `ci_failed` with `since`; `header.stuck`
- [x] 1.2 `src/sources.rs`, `src/model.rs`: the fields and the rules; refresh the `--once` snapshots

## 2. Page
- [x] 2.1 Page tests first (`tests/page/needs.test.mjs`): top bar count and tab title at 390 px and desktop, Needs you rows with title and question and no cap, stuck cards and captions with age, `Esc` focus return
- [x] 2.2 `assets/index.html`, `app.js`, `app.css`: top bar, tab title, Needs you rows, stuck drawing, panel rows, filter focus return
- [x] 2.3 Screenshots at 390 px and desktop, both themes, before and after (`docs/screenshots/feat-2/`)

## 3. Docs and gates
- [x] 3.1 README and CHANGELOG feat-2
- [x] 3.2 `openspec validate feat-2-needs-you-first --strict` clean; `cargo test`, clippy, fmt, `npm test`
