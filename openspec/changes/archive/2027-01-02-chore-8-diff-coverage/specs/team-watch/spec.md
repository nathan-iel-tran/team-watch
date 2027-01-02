## ADDED Requirements

### Requirement: CI diff coverage
CI SHALL fail a pull request when fewer than 90% of its changed executable lines of Rust and of `assets/app.js` outside tests and fixtures are covered by tests. The Rust lines come from the unit and integration tests, the `assets/app.js` lines from the page tests running in the browser.

#### Scenario: Untested page script branch
- **WHEN** a pull request adds executable lines to `assets/app.js` that no page test runs and they are under 90% of the changed executable lines
- **THEN** the `diff-coverage` job fails

#### Scenario: New branch with no test
- **WHEN** a pull request adds executable lines in `src/` that no test runs and they are under 90% of the changed executable lines
- **THEN** the `diff-coverage` job fails

#### Scenario: Workflow drifts
- **WHEN** the `diff-coverage` job is not enforcing, uses a threshold other than 90, is not pinned to a full commit SHA that matches its `ref`, or does not run on a hosted runner
- **THEN** `tests/workflows.rs` fails

## MODIFIED Requirements

### Requirement: CI Rust toolchain
CI SHALL install the latest stable Rust only on the ubuntu leg of the `test` job, which runs tests, clippy and fmt, and in the `coverage` job (which needs the `llvm-tools-preview` component). The macOS leg, the `windows` job and the `page-tests` job SHALL build with the runner image's preinstalled stable, and the workflow SHALL set `CARGO_INCREMENTAL: 0` for every job.

#### Scenario: New release lagging the image
- **WHEN** a new stable Rust ships before the runner images carry it
- **THEN** the ubuntu test leg runs on the new stable, and the macOS, windows and page-test jobs skip the download and build on the image's stable

#### Scenario: Workflow drifts
- **WHEN** the toolchain step loses its ubuntu guard, appears in a job other than the ubuntu `test` leg and `coverage`, or `CARGO_INCREMENTAL: 0` leaves the top-level env
- **THEN** `tests/workflows.rs` fails

#### Scenario: Coverage job needs llvm-tools
- **WHEN** the `coverage` job runs
- **THEN** it installs stable with `llvm-tools-preview` through the same pinned toolchain action as the ubuntu test leg

#### Scenario: Toolchain step drifts
- **WHEN** a toolchain step appears in any job other than the ubuntu `test` leg and `coverage`, or the coverage step is not the same pinned action with `llvm-tools-preview`
- **THEN** `tests/workflows.rs` fails
