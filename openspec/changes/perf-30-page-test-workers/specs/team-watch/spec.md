## ADDED Requirements

### Requirement: Page tests run several files at once
`npm test` SHALL run the page-test files with a fixed `--test-concurrency` and no page test SHALL depend on running alone: each file SHALL use its own ephemeral ports, its own temporary directories and its own coverage file names.

#### Scenario: Parallel run
- **WHEN** `npm test` runs on a runner with fewer cores than the configured concurrency
- **THEN** the same tests pass as with the default concurrency and none is skipped, retried or given a longer timeout

#### Scenario: Coverage
- **WHEN** `TEAM_WATCH_JS_COVERAGE` is set during a parallel run
- **THEN** `tests/page/jslcov.mjs` finds coverage for both `assets/app.js` and `assets/chat.js`
