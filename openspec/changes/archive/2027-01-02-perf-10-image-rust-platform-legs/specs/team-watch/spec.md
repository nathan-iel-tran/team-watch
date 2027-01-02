## ADDED Requirements

### Requirement: CI Rust toolchain
CI SHALL install the latest stable Rust only on the ubuntu leg of the `test` job, which runs tests, clippy and fmt. The macOS leg, the `windows` job and the `page-tests` job SHALL build with the runner image's preinstalled stable, and the workflow SHALL set `CARGO_INCREMENTAL: 0` for every job.

#### Scenario: New release lagging the image
- **WHEN** a new stable Rust ships before the runner images carry it
- **THEN** the ubuntu test leg runs on the new stable, and the macOS, windows and page-test jobs skip the download and build on the image's stable

#### Scenario: Workflow drifts
- **WHEN** the toolchain step loses its ubuntu guard, appears in another job, or `CARGO_INCREMENTAL: 0` leaves the top-level env
- **THEN** `tests/workflows.rs` fails
