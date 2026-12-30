## 1. Source and model
- [x] 1.1 Tests first (`tests/board.rs`): an answer whose open PR lacks `title` or `createdAt` is an error
- [x] 1.2 `src/sources.rs`: `title` and `createdAt` on the `open_prs` alias and on `BoardPr`
- [x] 1.3 Tests first (`tests/prs.rs`): each wait group, sort order, drafts excluded and counted, out-of-scope excluded, failure gives unknown with the reason and keeps the last good PRs stale
- [x] 1.4 `src/model.rs`: `prs` in the model, stale merge

## 2. Page
- [x] 2.1 Tests first (`tests/page/openprs.test.mjs`): rows, wait words, links, phone and desktop placement, unknown, markup as text, 44 px rows at 390
- [x] 2.2 `assets/index.html`, `assets/app.js`, `assets/app.css`: the Open PRs block

## 3. Docs and gates
- [x] 3.1 README data sources, GitHub cost, Open PRs section; screenshots
- [x] 3.2 The feat-40 changelog fragment
- [x] 3.3 `openspec validate --all --strict`, `cargo test`, clippy, fmt, `npm test`, public-safety scan
