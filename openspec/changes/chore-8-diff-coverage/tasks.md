## 1. CI
- [x] 1.1 `tests/workflows.rs`: the coverage, page-test coverage, merge and enforcing fleet caller jobs are pinned (red against the old workflow)
- [x] 1.2 `.github/workflows/ci.yml`: add the `coverage`, `merge-coverage` and `diff-coverage` jobs and the page-test coverage steps
- [x] 1.3 `tests/page/jscoverage.test.mjs` red, then `tests/page/jscoverage.mjs` and the `browser.mjs` hook

## 2. Docs and gates
- [x] 2.1 changelog fragment chore-8, README
- [x] 2.2 `openspec validate chore-8-diff-coverage --strict` clean; `cargo test`, clippy, fmt, `npm test`
- [ ] 2.3 PR proof: the report holds `assets/app.js` lines, the check's real result on the PR, and a failing run on an untested `app.js` branch
