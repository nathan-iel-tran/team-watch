## ADDED Requirements

### Requirement: CI macOS test opt-level
The macOS leg of the CI `test` job SHALL build and run the Rust tests, including the doc tests, at opt-level 1, and every other leg and job SHALL keep the default opt-level.

#### Scenario: macOS leg
- **WHEN** the `test` job runs on `macos-26-intel`
- **THEN** `CARGO_PROFILE_DEV_OPT_LEVEL` is `1` for every step of the job

#### Scenario: Other legs
- **WHEN** the `test` job runs on ubuntu, or the `windows` job runs
- **THEN** the dev profile keeps opt-level 0

#### Scenario: Workflow drifts
- **WHEN** the setting is missing from the `test` job, is set per step, or appears in another job
- **THEN** `tests/workflows.rs` fails
