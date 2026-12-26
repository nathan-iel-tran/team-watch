## 1. CI
- [x] 1.1 `tests/workflows.rs`: the test and windows jobs run `cargo nextest run --locked` and `cargo test --locked --doc`, and no `cargo test --locked` (red against the old workflow)
- [x] 1.2 `.github/workflows/ci.yml`: install nextest 0.9.154, run it, run the doc tests

## 2. Docs and gates
- [x] 2.1 CHANGELOG perf-2
- [x] 2.2 CI before and after timings (n >= 3) in the PR proof
- [x] 2.3 `openspec validate perf-2-nextest-ci --strict` clean; `cargo test`, clippy, fmt
