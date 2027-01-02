## ADDED Requirements

### Requirement: Concurrent refresh
A GitHub refresh SHALL run `team-status --scope-json` and each configured owner's `gh api graphql` at the same time and record each result on its own. `--once` and `--snapshot` SHALL run the local, GitHub and schedule collectors at the same time.

#### Scenario: Two owners
- **WHEN** two owners are configured and each command of a refresh answers only after the others have started
- **THEN** the refresh completes with the scope and both boards good

#### Scenario: One owner fails at the same time
- **WHEN** two owners are queried at once and one query fails
- **THEN** only that owner's board carries the error, and the scope and the other board are good
