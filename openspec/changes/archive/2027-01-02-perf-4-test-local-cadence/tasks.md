## 1. Local period
- [x] 1.1 Tests first (`tests/binary.rs`): a bad `TEAM_WATCH_LOCAL_EVERY_MS` exits 1 before listening; a 200 ms period delivers five events in under 4 s; the reset-client test runs at 500 ms
- [x] 1.2 `src/main.rs` reads and checks the variable; `src/live.rs` runs the local collector on that period

## 2. Docs and gates
- [x] 2.1 README environment line, CHANGELOG perf-4
- [x] 2.2 Before and after `cargo test --test binary` timings (n = 3 each, same machine) in the PR proof
- [x] 2.3 `openspec validate perf-4-test-local-cadence --strict` clean; `cargo test`, clippy, fmt
