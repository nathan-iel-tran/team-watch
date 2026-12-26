## Why
- Speed pass of 26 Dec: the macOS leg of the `test` job is the CI critical path (median 119 s, n=14). Both legs run `cargo clippy --locked --all-targets -- -D warnings` (macOS median 5.0 s, range 3-12 s; ubuntu 1.0 s) and `cargo fmt --check` (macOS 1.0 s, ubuntu 0 s).
- rustfmt output does not depend on the platform. For clippy, the code macOS compiles is a subset of what Linux compiles: the only target-specific cfgs in `src/` and `tests/` are `cfg(unix)` / `cfg(not(unix))` (macOS and Linux are both unix) and one `#[cfg(target_os = "linux")]` test that macOS skips. Every lint macOS can raise on this code, ubuntu raises too. macOS type errors are still caught by the macOS nextest build. `cfg!(target_os = "macos")` and `cfg!(target_vendor = "apple")` expressions in four places are fine: they are boolean constants, so both branches compile on every target and ubuntu clippy sees them. Only attribute cfgs remove code.

## What Changes
- In the `test` job of `.github/workflows/ci.yml`, the clippy and `cargo fmt --check` steps run only when `matrix.os == 'ubuntu-latest'`.
- `tests/workflows.rs` checks that both steps appear once with that guard, and fails if any file in `src/`, `tests/` or `build.rs` has a `#[cfg]`, `#![cfg]` or `cfg_attr` attribute naming `target_os = "macos"` or `target_vendor = "apple"` (also inside `any()` / `all()`, and when rustfmt wraps the attribute over several lines) or `not(target_os = "linux")`, which would keep code on macOS only. `cfg!()` expressions pass.

## Non-goals
- No lint is dropped: clippy and fmt still gate every PR on ubuntu.
- The windows job has no clippy, as before.
- No change to the test, doc-test or toolchain steps.

## Impact
- `.github/workflows/ci.yml` (owner merge), `tests/workflows.rs`, README, CHANGELOG.
- Trade-off: a future macOS-only cfg would hide code from the ubuntu clippy run. The guard test fails on such a cfg, and the fix is to run clippy on the macOS leg again.
