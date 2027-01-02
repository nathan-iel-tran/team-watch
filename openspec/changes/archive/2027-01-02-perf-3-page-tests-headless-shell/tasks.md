## 1. CI
- [x] 1.1 `tests/workflows.rs`: the browser cache key carries the lockfile hash, and cache, install, `TEAM_WATCH_CHROME` and `npm test` come in that order (red against the old workflow)
- [x] 1.2 `.github/workflows/ci.yml`: cache, install the headless shell, point `TEAM_WATCH_CHROME` at it

## 2. Docs and gates
- [x] 2.1 README and CHANGELOG perf-3
- [x] 2.2 CI before and after page-test timings (n >= 3) in the PR proof
- [x] 2.3 `openspec validate perf-3-page-tests-headless-shell --strict` clean; `cargo test`, clippy, fmt
