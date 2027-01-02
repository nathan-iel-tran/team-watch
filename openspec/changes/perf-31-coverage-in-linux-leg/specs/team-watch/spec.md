## MODIFIED Requirements

### Requirement: CI runs every Rust test in one pool
The CI test jobs on ubuntu, macOS and windows SHALL run the Rust tests with nextest (`cargo nextest run --locked`, or `cargo llvm-cov nextest` on ubuntu, which runs the same suite), so test binaries do not wait for each other, and SHALL also run `cargo test --locked --doc`, so no doc test is dropped. The Rust tests SHALL run once on ubuntu, and that run SHALL produce the `coverage-rust` report.

#### Scenario: Workflow drifts back
- **WHEN** a test job in `.github/workflows/ci.yml` runs `cargo test --locked` again, drops the doc tests, or a separate job runs the Rust suite again for coverage
- **THEN** `tests/workflows.rs` fails

### Requirement: CI Rust toolchain
CI SHALL install the latest stable Rust only in the `test-ubuntu` job (check `test (ubuntu-latest)`), which runs tests with coverage, clippy and fmt and needs the `llvm-tools-preview` component. The `test-macos` job, the `windows` job and the `page-tests` job SHALL build with the runner image's preinstalled stable, and the workflow SHALL set `CARGO_INCREMENTAL: 0` for every job.

#### Scenario: New release lagging the image
- **WHEN** a new stable Rust ships before the runner images carry it
- **THEN** the ubuntu test job runs on the new stable, and the macOS, windows and page-test jobs skip the download and build on the image's stable

#### Scenario: Workflow drifts
- **WHEN** a toolchain step appears in a job other than `test-ubuntu`, is not the pinned action with `clippy, rustfmt, llvm-tools-preview`, or `CARGO_INCREMENTAL: 0` leaves the top-level env
- **THEN** `tests/workflows.rs` fails

### Requirement: CI lint leg
CI SHALL run `cargo clippy --locked --all-targets -- -D warnings` and `cargo fmt --check` once per run, in the `test-ubuntu` job, and SHALL NOT run them in `test-macos` while no source or test file has a macOS-only cfg.

#### Scenario: Lint runs on ubuntu only
- **WHEN** CI runs `test (ubuntu-latest)` and `test (macos-26-intel)`
- **THEN** clippy and fmt run in the first and not in the second

#### Scenario: macOS-only cfg appears
- **WHEN** a file in `src/`, `tests/` or `build.rs` has a cfg attribute naming `target_os = "macos"` or `target_vendor = "apple"`
- **THEN** `tests/workflows.rs` fails, saying to run clippy on the macOS leg again

#### Scenario: cfg expression
- **WHEN** a file uses `cfg!(target_os = "macos")` as an expression
- **THEN** the guard passes, because both branches compile on every target

### Requirement: CI macOS leg skips the PowerShell installer tests
The `test-macos` job SHALL NOT run the `powershell::` tests, and the `test-ubuntu` job (with `TEAM_WATCH_REQUIRE_PWSH=1`) and the windows job SHALL run them.

#### Scenario: macOS leg
- **WHEN** the macOS test job runs nextest
- **THEN** it filters out tests named `powershell::*`

#### Scenario: Other legs
- **WHEN** the ubuntu test job or the windows job runs nextest
- **THEN** it runs every test, `powershell::*` included

#### Scenario: Workflow drifts
- **WHEN** the macOS job loses the filter, or another job gains it
- **THEN** `tests/workflows.rs` fails
