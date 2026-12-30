## 1. Tests
- [x] 1.1 Page tests first (`tests/page/needsage.test.mjs`): each status word; age from `ended`, else `started`, none when both are missing or unparseable; PR and CI word only with a PR; the `Waiting` fact in the panel and only for Needs you jobs; the age moves on a tick; a hostile title or reason stays text; the meta line is at least 12px at 390px

## 2. Page
- [x] 2.1 `assets/app.js` and `assets/app.css`: the meta line in `paintNeeds`, the `Waiting` fact in `jobFacts`

## 3. Docs and gates
- [x] 3.1 README line, the feat-41 changelog fragment
- [x] 3.2 Screenshots at 390 px and 1280 px, before and after (`docs/screenshots/feat-41/`)
- [x] 3.3 `openspec validate --all --strict`; cargo test, clippy, fmt; `npm test`
