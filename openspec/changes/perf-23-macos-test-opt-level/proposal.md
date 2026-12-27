## Why
- 26-27 Dec, 10 CI runs: the macOS test leg is the critical path in 10 of 12 runs (run wall 66-227 s). Its nextest step is the workspace-crate compile (median 31.5 s) plus test execution (median 46.5 s).
- Execution is CPU-bound: the `tests/server.rs` stall tests serialize 8-16 MB models, and serde_json's generic serializer is monomorphized into the workspace crate at opt-level 0. Locally the 8 MB model serializes in 0.70 s at opt-level 0 and 0.019 s at opt-level 1, and the `it` binary's user CPU falls from 22.3 s to 4.8 s. Optimizing dependencies alone barely helps, so the level has to apply to the workspace crate.
- Cost: a clean rebuild of the workspace crate grows by about 43% locally (10.2 s -> 14.6 s).

## What Changes
- The `test` job in `ci.yml` sets job-level `CARGO_PROFILE_DEV_OPT_LEVEL` to `1` on `macos-26-intel` and `0` on the other leg. Job-level, so the nextest step, the doc-test step and the rust-cache key all see the same level.
- `tests/workflows.rs` fails if the `test` job loses that setting or another job gets one.

## Non-goals
- Ubuntu and windows keep the default opt-level. `Cargo.toml` profiles are unchanged.

## Impact
- `.github/workflows/ci.yml` (owner merge), `tests/workflows.rs`, CHANGELOG.
