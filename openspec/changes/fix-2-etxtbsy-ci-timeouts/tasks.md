## 1. ETXTBSY (issue 27)
- [x] 1.1 Stress test `tests/fake_scripts.rs`: parallel threads write and run fakes while other threads fork; any `ETXTBSY` fails it (red against the old write-then-exec helper)
- [x] 1.2 `tests/common/mod.rs` and `tests/common/fake.sh`: fakes are a data file plus a symlink to the checked-in shim; no test writes an executable
- [x] 1.3 `runner.rs`, `sources.rs`, `board.rs`, `collectors.rs`, `once.rs`, `binary.rs` and `launch.rs` use the helper; the mutex in `launch.rs` goes
- [x] 1.4 CHANGELOG entry fix-2

## 2. CI timeouts
- [x] 2.1 `tests/workflows.rs`: every job in every workflow has `timeout-minutes` (red with one removed)
- [x] 2.2 `timeout-minutes` on every job in `.github/workflows/ci.yml`
- [x] 2.3 `openspec validate fix-2-etxtbsy-ci-timeouts --strict` clean
