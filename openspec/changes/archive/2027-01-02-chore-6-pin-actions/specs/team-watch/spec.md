## ADDED Requirements

### Requirement: CI actions pinned
Every action in `ci.yml` SHALL be pinned to a full commit SHA with a version comment, and Dependabot SHALL propose updates to the pins.

#### Scenario: Pins go stale
- **WHEN** a month passes
- **THEN** Dependabot opens one grouped pull request for the `github-actions` updates
