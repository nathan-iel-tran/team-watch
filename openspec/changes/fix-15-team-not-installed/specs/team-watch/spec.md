## ADDED Requirements

### Requirement: A missing command says why
When a command is not found on PATH, the reason of each source that needs it SHALL say so. For a program named `team-*` the reason SHALL also say the do-no-work team is not installed on this machine. Any other spawn failure SHALL keep its `could not start` reason.

#### Scenario: A team command is missing
- **WHEN** a `team-*` program is not on PATH
- **THEN** the reason is `<program> is not on PATH, so the do-no-work team is not installed on this machine`

#### Scenario: Another command is missing
- **WHEN** a program not named `team-*`, such as `gh`, is not on PATH
- **THEN** the reason is `<program> is not on PATH`

#### Scenario: Spawning fails for another reason
- **WHEN** spawning fails with an error other than not found
- **THEN** the reason is `<program> could not start: <os error>`

#### Scenario: No team commands at all
- **WHEN** the PATH holds none of the team commands
- **THEN** the team-status, scope and schedule sources are each `?` with the team-not-installed reason
- **AND** the page layout and styling are unchanged
