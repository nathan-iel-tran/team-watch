## ADDED Requirements

### Requirement: CI macOS leg skips the PowerShell installer tests
The CI macOS test leg SHALL NOT run the `powershell::` tests, and the ubuntu test leg and the windows job SHALL run them.

#### Scenario: macOS leg
- **WHEN** the macOS test leg runs nextest
- **THEN** it filters out tests named `powershell::*`

#### Scenario: Other legs
- **WHEN** the ubuntu test leg or the windows job runs nextest
- **THEN** it runs every test, `powershell::*` included

#### Scenario: Workflow drifts
- **WHEN** the macOS leg loses the filter, or another leg gains it
- **THEN** `tests/workflows.rs` fails
