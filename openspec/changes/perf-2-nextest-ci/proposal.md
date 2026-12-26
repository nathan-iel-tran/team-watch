## Why
- Speed pass of 26 Dec: across the last 14 CI runs the macOS Intel test job is the critical path (median 132 s), and its `cargo test` step alone is a median 86 s. The run log shows 19 s of compile, then about 41 s of running test binaries.
- `cargo test` runs the 21 test binaries one after another. Most finish in milliseconds, but `binary` (about 11 s), `public_safety` (about 9 s on macOS), `server` (about 8 s) and `install` (about 5 s) each wait for the one before.

## What Changes
- The ubuntu, macOS and windows test jobs run `cargo nextest run --locked`. It runs every test of every binary in one pool, each in its own process, so the binaries no longer wait for each other. nextest is installed with `taiki-e/install-action`, pinned to 0.9.154 and checked against that action's checksums.
- nextest does not run doc tests, so each of those jobs also runs `cargo test --locked --doc`. No test is skipped.
- `tests/workflows.rs` fails if either job goes back to `cargo test --locked` or drops the doc tests.

## Non-goals
- No change to any test, timeout or the page tests. Local `cargo test` still works and is still what README and CLAUDE.md name.
- No change to what team-watch does: it still writes nothing, runs no `claude` and reads no logs.

## Impact
- `.github/workflows/ci.yml` (owner merge) and `tests/workflows.rs`.
- On a 4-core slice of the dev machine the full test run drops from 24.2 s to 10.8 s (median of 3). The CI before and after numbers are in the PR proof.
