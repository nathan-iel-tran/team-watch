## MODIFIED Requirements

### Requirement: Refresh and honest unknowns
The collectors SHALL refresh local sources every 5 seconds, unless `TEAM_WATCH_LOCAL_EVERY_MS` sets another period (the perf-4-test-local-cadence change), and GitHub, scope and schedule every 60 seconds. The model SHALL carry the time of the last good GitHub data and each source's error. When a source fails, the stations that depend on it SHALL have state `unknown` with the error and the page SHALL show them as `?`; no station SHALL be shown empty because of an error. When GitHub or the scope fails after a good fetch, the intake and needs you stations SHALL keep the jobs the last good data placed there, each carrying `stale_since`, the time of that data, and the page SHALL draw them under the `?` header marked stale with their age. A stale job SHALL never be shown as current, and a job the live data already places is never marked stale.

#### Scenario: GitHub API error
- **WHEN** `gh api graphql` exits non-zero for the only owner
- **THEN** intake, dispatch, review, shipped and needs you are `unknown`, engineer slots, chief answer and handoff from the run records are still filled, and `--once` prints the model and exits 1

#### Scenario: Question record while GitHub is down
- **WHEN** the GitHub query fails and a run record has status `question`
- **THEN** needs you is `unknown` and still holds that job, `needs_you_first` names it, and the footer reads `Needs you ≥1 ?`

#### Scenario: One owner fails
- **WHEN** two owners are configured and the query fails for one
- **THEN** the other owner's jobs are placed as usual and only the failed owner's jobs at GitHub-dependent stations are `unknown`

#### Scenario: Cadence
- **WHEN** the collector scheduler is stepped through 65 seconds of an injected clock, starting at 0
- **THEN** the local collector is due 14 times (every 5 s from 0) and the GitHub, scope and schedule collectors twice (at 0 and 60)

#### Scenario: Truncated search
- **WHEN** one of the board searches returns 100 nodes
- **THEN** `header.truncated` is true and the page header says the list may be cut off

#### Scenario: Truncated scope
- **WHEN** `team-status --scope-json` exits 0 with `truncated` true and an owner in `truncated_owners`
- **THEN** `header.truncated` is true, the scope source is flagged incomplete for that owner, and the repos it did list are still used

#### Scenario: Truncated owner hides records
- **WHEN** the scope is truncated for an owner and a running record of that owner is therefore dropped
- **THEN** every job station is `unknown` with a reason naming the owner, `header.engineers.busy` and the `today` counts are `null`, and the jobs that were placed still show

#### Scenario: Last good GitHub time is kept
- **WHEN** an owner's board fetched at 20:58 and the next refresh failed
- **THEN** `header.github_at` and `sources.github.at` read 20:58, the owner's stations are `unknown` and `sources.github.ok` is false

#### Scenario: Last good jobs survive a failed refresh
- **WHEN** an owner's board fetched at 20:58 held a `ready` issue and a `needs-human` issue and the next refresh failed
- **THEN** intake and needs you are `unknown`, still hold those two jobs, each with `stale_since` 20:58, and the page draws them under the `?` header marked stale with their age

#### Scenario: Stale jobs are not guessed current
- **WHEN** a stale job has a PR
- **THEN** its `ci` is `unknown` and its `reviewed` is `null`, each stale job carries its own owner's last good fetch time, and the page's overflow list and job panel mark it stale too

#### Scenario: Counts hold live jobs only
- **WHEN** needs you holds one live job and two stale jobs
- **THEN** the top bar, footer and tab title read `≥1 ?`, never counting the stale jobs

#### Scenario: Live data wins over stale
- **WHEN** the refresh failed and a run record of the same job places it at needs you
- **THEN** the job appears once and carries no `stale_since`

#### Scenario: Never fetched
- **WHEN** GitHub fails and no refresh ever succeeded
- **THEN** intake and needs you are `unknown` and hold no stale job

#### Scenario: Nothing queried
- **WHEN** `config.json` is unreadable, or lists no owners and the scope fails, so no owner is known
- **THEN** `sources.github.ok` is false with a reason naming the config or saying nothing was queried

#### Scenario: Config unreadable, board good
- **WHEN** `config.json` is unreadable, the scope is good and an owner's board is good
- **THEN** that board's `ready` issue is at intake, the GitHub stations are `unknown`, and `engineers` is `unknown`

#### Scenario: Reviewed is not guessed
- **WHEN** a job's PR is merged, or GitHub is down
- **THEN** its `reviewed` is `null`, not false

#### Scenario: Tick time unknown with a reason
- **WHEN** `team-schedule next` prints `dispatch` null with `unknown.dispatch` set (launchd)
- **THEN** `header.next_tick` is null and the page shows the countdown as `?` followed by that reason

#### Scenario: Missing do-no-work command
- **WHEN** `team-schedule next` fails
- **THEN** `header.next_tick` is null, `sources.schedule` holds the error and the page shows the countdown as `?`
