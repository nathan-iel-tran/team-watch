## Why
- CI cost pass of 2 Jan: the ubuntu `test` leg runs `cargo nextest run` (32 s) and the separate `coverage` job runs the same suite again under `cargo llvm-cov nextest` (36 s) with its own checkout, toolchain install (13 s), cache and tool install. Coverage job median 53 s wall (n=65), ubuntu leg 51 s (n=67). Green run total runner time, median 409 s on push (n=21) and 414 s on PR (n=30).

## What Changes
- The ubuntu test leg runs `cargo llvm-cov nextest --locked --lcov --output-path coverage/lcov.info` with `TEAM_WATCH_REQUIRE_PWSH=1` in place of `cargo nextest run`, installs `llvm-tools-preview` with clippy and rustfmt, and uploads the `coverage-rust` artifact. The `coverage` job is deleted.
- The `test` matrix splits into two named jobs, `test-ubuntu` (`name: test (ubuntu-latest)`) and `test-macos` (`name: test (macos-26-intel)`), so the check names stay and `merge-coverage` (`needs` cannot name one matrix leg) waits only for the ubuntu job and `page-tests`, not the slower macOS leg.
- `tests/workflows.rs` follows the new shape.

## Non-goals
- No test, doc test, clippy, fmt or diff-coverage gate is dropped or loosened; the macOS and windows legs are unchanged; the toolchain is still the pinned `dtolnay/rust-toolchain` on stable.

## Impact
- `.github/workflows/ci.yml`, `tests/workflows.rs`, README, changelog fragment.
- Trade-off: `merge-coverage` now needs the whole ubuntu test job, so a failing doc test, clippy or fmt step there skips the merged report and fails `diff-coverage`, and the diff-coverage gate waits for clippy and fmt. The job ids change, so the first run of each leg builds with a cold cargo cache.
