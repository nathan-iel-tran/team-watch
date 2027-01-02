## ADDED Requirements

### Requirement: CI lint leg
CI SHALL run `cargo clippy --locked --all-targets -- -D warnings` and `cargo fmt --check` once per run, on the ubuntu leg of the `test` job, and SHALL NOT run them on the macOS leg while no source or test file has a macOS-only cfg.

#### Scenario: Lint runs on ubuntu only
- **WHEN** the `test` job runs on ubuntu-latest and macos-26-intel
- **THEN** clippy and fmt run on ubuntu-latest and are skipped on macos-26-intel

#### Scenario: macOS-only cfg appears
- **WHEN** a file in `src/`, `tests/` or `build.rs` has a cfg attribute naming `target_os = "macos"` or `target_vendor = "apple"`
- **THEN** `tests/workflows.rs` fails, saying to run clippy on the macOS leg again

#### Scenario: cfg expression
- **WHEN** a file uses `cfg!(target_os = "macos")` as an expression
- **THEN** the guard passes, because both branches compile on every target
