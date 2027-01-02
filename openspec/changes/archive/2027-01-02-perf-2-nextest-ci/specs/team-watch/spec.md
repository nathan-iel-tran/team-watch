## ADDED Requirements

### Requirement: CI runs every Rust test in one pool
The CI test jobs on ubuntu, macOS and windows SHALL run the Rust tests with `cargo nextest run --locked`, so test binaries do not wait for each other, and SHALL also run `cargo test --locked --doc`, so no doc test is dropped.

#### Scenario: Workflow drifts back
- **WHEN** a test job in `.github/workflows/ci.yml` runs `cargo test --locked` again or drops the doc tests
- **THEN** `tests/workflows.rs` fails
