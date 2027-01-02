## Why
- Rust 1.101.0 shipped on 24 Dec while the hosted runner images still ship 1.100.1, so `dtolnay/rust-toolchain@stable` downloads and unpacks the new stable on every job. This recurs for about a week after each 6-weekly Rust release until the images catch up.
- Before 24 Dec the step took macOS 2-5 s, windows 5-7 s, ubuntu 0-4 s. Since then (n=14 runs, 25-26 Dec): macOS 21 s [11-34], windows 22 s [20-27], ubuntu 10 s [7-12], page-tests 9.5 s [8-12].
- The macOS test job is the CI critical path (median 119 s, n=14). All three images already carry rustup with stable, clippy and rustfmt preinstalled. Installers build from source with the user's own cargo, so users run whatever stable they have.

## What Changes
- `test` job: `dtolnay/rust-toolchain@stable` (with clippy and rustfmt) runs only on the ubuntu leg (`if: matrix.os == 'ubuntu-latest'`). The ubuntu leg stays the latest-stable gate for tests, clippy and fmt.
- `windows` and `page-tests` jobs: the toolchain step is removed; they build with the image's preinstalled stable.
- Top-level `env` sets `CARGO_INCREMENTAL: 0`, which the action used to export, so every job keeps the behaviour.
- `tests/workflows.rs` fails if the toolchain step moves, loses its guard, comes back in another job, or `CARGO_INCREMENTAL` is dropped.

## Non-goals
- No change to the clippy or fmt steps, the cache, or any test.
- No pinned Rust version and no change to `rust-toolchain.toml`.

## Impact
- `.github/workflows/ci.yml` (owner merge), `tests/workflows.rs`, README, CHANGELOG.
- Trade-off: the macOS, windows and page-test legs build on the image's stable, which lags a new release by about a week. The ubuntu leg still gates on the latest stable.
