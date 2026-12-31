## 1. Blockers on PR rows
- [x] 1.1 Tests first: `tests/board.rs` (mergeable and failed check names parsed, query asks for them), `tests/prs.rs` (waits, order, failing, stale), `tests/page/prblockers.test.mjs` (words, order, ready count, no clipping)
- [x] 1.2 `src/sources.rs`: query, `BoardPr.mergeable` and `failing`
- [x] 1.3 `src/model.rs`: `merge`, `failing`, the new waits and their order
- [x] 1.4 `assets/app.js`, `assets/app.css`
- [x] 1.5 README line, the fix-18 changelog fragment, GraphQL cost in the PR Proof
- [x] 1.6 `openspec validate fix-18-pr-blockers --strict` clean
