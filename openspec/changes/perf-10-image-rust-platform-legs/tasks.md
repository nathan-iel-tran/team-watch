## 1. CI
- [x] 1.1 `tests/workflows.rs`: the toolchain action appears once, in the `test` job, guarded to the ubuntu leg; the `windows` and `page-tests` jobs have none; top-level env sets `CARGO_INCREMENTAL: 0` (red against the old workflow)
- [x] 1.2 `.github/workflows/ci.yml`: guard the toolchain step, drop it from `windows` and `page-tests`, set `CARGO_INCREMENTAL: 0`

## 2. Docs and gates
- [x] 2.1 README and CHANGELOG perf-10
- [ ] 2.2 CI before and after timings (n >= 3) in the PR proof
- [x] 2.3 `openspec validate perf-10-image-rust-platform-legs --strict` clean; `cargo test`, clippy, fmt
