## 1. CI
- [x] 1.1 `tests/workflows.rs`: the ubuntu test job runs the coverage command with pwsh required, uploads `coverage-rust`, runs doc tests, clippy and fmt once; no `coverage` job; `merge-coverage` needs `test-ubuntu`; the macOS job filters the PowerShell tests
- [x] 1.2 `.github/workflows/ci.yml`: split `test` into `test-ubuntu` and `test-macos`, fold coverage into the ubuntu job, delete `coverage`

## 2. Docs and gates
- [x] 2.1 README and changelog fragment perf-31
- [ ] 2.2 PR proof: runner-seconds per run before and after (n >= 3), test count, lcov SF set and LH/LF against a main run
- [x] 2.3 `openspec validate perf-31-coverage-in-linux-leg --strict` clean; `cargo test`, clippy, fmt
