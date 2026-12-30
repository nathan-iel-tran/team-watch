## ADDED Requirements

### Requirement: CI diff coverage
CI SHALL fail a pull request when fewer than 90% of its changed executable Rust lines outside tests and fixtures are covered by tests.

#### Scenario: New branch with no test
- **WHEN** a pull request adds executable lines in `src/` that no test runs and they are under 90% of the changed executable lines
- **THEN** the `diff-coverage` job fails

#### Scenario: Workflow drifts
- **WHEN** the `diff-coverage` job is not enforcing, uses a threshold other than 90, is not pinned to a full commit SHA that matches its `ref`, or does not run on a hosted runner
- **THEN** `tests/workflows.rs` fails
