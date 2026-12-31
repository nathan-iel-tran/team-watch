## 1. Tests
- [x] 1.1 Page tests first: Needs you wait without `ago` at 28m and 78h, the `Waiting` fact, a PR at 98h and 5h, other ages from 24h, elapsed run time past a day

## 2. Page
- [x] 2.1 `assets/app.js`: day units in `formatAgo` and `formatElapsed`, a no-`ago` wait formatter on its own `data-since` span

## 3. Docs and gates
- [x] 3.1 README line, changelog fragment
- [x] 3.2 After screenshots at 390 px and 1280 px (`docs/screenshots/fix-16/after/`)
- [x] 3.3 `openspec validate --all --strict`; cargo test, clippy, fmt; `npm test`
