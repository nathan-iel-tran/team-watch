## 1. CI
- [x] 1.1 `tests/workflows.rs`: the top-level `concurrency:` block keys on the PR number or the commit SHA and cancels only pull_request runs (red against the old workflow)
- [x] 1.2 `.github/workflows/ci.yml`: add the `concurrency:` block

## 2. Docs and gates
- [x] 2.1 CHANGELOG perf-12
- [ ] 2.2 PR proof: three supersede trials on the PR, older run cancelled, job-seconds after supersede
- [x] 2.3 `openspec validate perf-12-cancel-superseded-pr-runs --strict` clean; `cargo test`, clippy, fmt
