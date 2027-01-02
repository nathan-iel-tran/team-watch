## ADDED Requirements

### Requirement: CI superseded runs
CI SHALL cancel a pull-request run when a newer run starts for the same pull request, and SHALL NOT cancel or drop a run on main.

#### Scenario: New push to a pull request
- **WHEN** a push to a pull request starts a CI run while an older run for that pull request is still running
- **THEN** the older run is cancelled

#### Scenario: Two pushes to main
- **WHEN** two pushes to main start CI runs close together
- **THEN** both runs run to completion

#### Scenario: Workflow drifts
- **WHEN** the `concurrency:` block is missing, keys on the ref alone, or cancels runs that are not pull-request runs
- **THEN** `tests/workflows.rs` fails
