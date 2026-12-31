## ADDED Requirements

### Requirement: Open PR rows name the blocker
Each open PR job SHALL also carry `merge`: `conflict` when GitHub reports the PR as conflicting with its base, `unknown` when GitHub reports an unknown merge state or none, and `clean` otherwise; and `failing`, the names of the failed checks of the last commit (a failed check run, or a status of failure or error), empty unless the rollup failed. `wait` SHALL be `conflict` whenever `merge` is `conflict`, whatever the checks say; otherwise as before, except that a green, REVIEWED PR SHALL be `human` when it carries `needs-human`, `unknown` when `merge` is `unknown`, and `ready` only when neither holds; this SHALL replace the `wait` definition and the wait-word list of the Open PRs requirement (feat-40). Only the first 100 check contexts are read, so a PR whose failed checks all come later reads plain `CI failed`. Jobs SHALL be sorted ready, review, human, unknown, red, conflict, running, none.

The row's wait word SHALL be `Conflicts with main` for `conflict`, followed by ` · CI failed: <names>` when the checks failed; `CI failed: <first name>` for `red`, with ` +<n>` for n further names and plain `CI failed` with no name; `Needs a person` for `human`; `Merge state unknown` for `unknown`; otherwise as before. The `· <k> ready` count SHALL count `ready` only. The single GraphQL call per owner SHALL NOT change, and a stale job SHALL carry `merge` `unknown` and no `failing`.

#### Scenario: Conflict with green checks
- **WHEN** a PR is green and REVIEWED and GitHub reports it conflicting
- **THEN** its wait is `conflict` and the row reads `Conflicts with main`

#### Scenario: Conflict with red checks
- **WHEN** a PR conflicts and its check `pr-template` failed
- **THEN** the row reads `Conflicts with main · CI failed: pr-template`

#### Scenario: Red names the check
- **WHEN** a PR has one failed check `pr-template` and no conflict
- **THEN** the row reads `CI failed: pr-template`
- **AND** with three failed checks it reads `CI failed: <first> +2`

#### Scenario: Unknown merge state
- **WHEN** a PR is green and REVIEWED and GitHub's merge state is unknown
- **THEN** the row reads `Merge state unknown` and the ready count does not include it

#### Scenario: Needs a person
- **WHEN** a PR is green and REVIEWED and labelled `needs-human`
- **THEN** the row reads `Needs a person`, not `Ready to merge`, and the ready count does not include it
