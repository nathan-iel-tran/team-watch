## ADDED Requirements

### Requirement: CI page-test browser
The CI page tests SHALL run on the Chromium headless shell build that the locked `playwright-core` names, cached under a key that includes the hash of `package-lock.json`.

#### Scenario: Playwright upgrade
- **WHEN** `package-lock.json` changes the `playwright-core` version
- **THEN** the cache key changes and CI installs that version's headless shell instead of reusing the old one

#### Scenario: Workflow drifts
- **WHEN** the cache key drops the lockfile hash or the page tests run before `TEAM_WATCH_CHROME` is set
- **THEN** `tests/workflows.rs` fails
