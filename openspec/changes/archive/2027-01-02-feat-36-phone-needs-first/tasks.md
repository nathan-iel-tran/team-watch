## 1. Tests
- [x] 1.1 Page tests first (`tests/page/needs.test.mjs`, `tests/page/captains.test.mjs`): at 390x844 Needs you is above the strip when its count is above 0 and in the flow line when 0; the strip is one scrollable row; the reason is not clamped; desktop order unchanged; Needs you first when its source is unknown with no jobs; focus kept across 600px; Tab reaches its jobs first

## 2. Page
- [x] 2.1 `assets/app.css` and `assets/app.js`: phone order, one-row strip, unclamped reason

## 3. Docs and gates
- [x] 3.1 Screenshots at 390 px and desktop, before and after (`docs/screenshots/feat-36/`)
- [x] 3.2 the feat-36 changelog fragment; `openspec validate --all --strict`; `npm test`
