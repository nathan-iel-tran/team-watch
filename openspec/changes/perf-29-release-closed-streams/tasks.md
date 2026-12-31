## 1. Give up the slot of a client that left when a new stream needs it
- [x] 1.1 Tests first, through a real server: quick reloads, a client that closes while a request waits, a half-closed client, a reset on an idle stream and under a write, a stall, a stop, a panic in the stream thread, requests arriving together, four live clients (503 after the wait, next large event still delivered), a client that sent more bytes, comments while a request waits, and what standard error holds in each
- [x] 1.2 `src/live.rs`: `Shared::probe_streams`, `Signal::Probe`
- [x] 1.3 `src/server.rs`: `Config.slot_wait`, a gate that can wait for a permit, one non-blocking peek per asked stream, the comment timed from the last write

## 2. Docs
- [x] 2.1 README, changelog fragment perf-29
- [x] 2.2 `openspec validate perf-29-release-closed-streams --strict`, `openspec validate --all --strict`, `cargo test`, clippy, fmt
