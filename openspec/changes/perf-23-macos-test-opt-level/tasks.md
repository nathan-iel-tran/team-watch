## 1. CI
- [x] 1.1 `tests/workflows.rs`: the `test` job sets job-level `CARGO_PROFILE_DEV_OPT_LEVEL` to 1 on macOS and 0 elsewhere, and no other job sets it (red against the old workflow)
- [x] 1.2 `.github/workflows/ci.yml`: add the job-level env

## 2. Docs and gates
- [x] 2.1 CHANGELOG perf-23
- [ ] 2.2 PR proof: at least 3 macOS runs, step, compile, exec and job total against the before set
- [ ] 2.3 `openspec validate perf-23-macos-test-opt-level --strict` clean; `cargo test`, clippy, fmt
