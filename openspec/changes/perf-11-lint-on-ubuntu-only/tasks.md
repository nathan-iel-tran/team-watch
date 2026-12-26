## 1. CI
- [x] 1.1 `tests/workflows.rs`: clippy and fmt steps each appear once, guarded by `if: matrix.os == 'ubuntu-latest'`; a guard test fails on any macOS-only cfg in `src/`, `tests/` or `build.rs` (the first is red against the old workflow)
- [x] 1.2 `.github/workflows/ci.yml`: guard the clippy and fmt steps of the `test` job

## 2. Docs and gates
- [x] 2.1 README and CHANGELOG perf-11
- [ ] 2.2 CI before and after macOS step timings (n >= 3) in the PR proof
- [x] 2.3 `openspec validate perf-11-lint-on-ubuntu-only --strict` clean; `cargo test`, clippy, fmt
