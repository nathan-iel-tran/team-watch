## MODIFIED Requirements

### Requirement: Needs you row meta line
Each Needs you row SHALL show one meta line under its title, as text, in the page ink and at least 12 px. The line SHALL read the status word of the job (`Failed`, `Blocked`, `Needs your answer`, or `Needs a human` when the job has no record status or one the page does not know), then ` · waiting <age>` counted from the record's `ended`, else its `started`, left out when neither parses, then ` · PR <ci word>` only when the job has a PR url. The age SHALL be a duration without `ago` (`28m`, `5h`, `3d`) and SHALL be kept current by the page's tick repaint. Every other element of the row and the order of rows SHALL be unchanged.

#### Scenario: A failed job
- **WHEN** a Needs you job has status `failed` and ended 28 minutes ago
- **THEN** its meta line reads `Failed · waiting 28m`, and `29m` a minute later

#### Scenario: A job waiting for days
- **WHEN** a Needs you job has status `blocked` and ended 78 hours ago
- **THEN** its meta line reads `Blocked · waiting 3d`

#### Scenario: No time
- **WHEN** a Needs you job has neither a parseable `ended` nor a parseable `started`
- **THEN** its meta line shows the status word and no age

#### Scenario: A PR
- **WHEN** a Needs you job has a PR url
- **THEN** its meta line ends with `PR` and the CI word the detail panel uses; without a PR url it shows neither

#### Scenario: Hostile text
- **WHEN** a title or reason holds markup
- **THEN** it is drawn as text and the meta line is unchanged

### Requirement: Waiting fact
The detail panel of a Needs you job SHALL show a `Waiting` fact with the same text as its row, without `ago`. Jobs at other stations SHALL NOT show it.

#### Scenario: Opening a Needs you job
- **WHEN** the owner selects a Needs you job that ended 28 minutes ago, or 78 hours ago
- **THEN** the panel lists `Waiting` with `28m`, or `3d`

## ADDED Requirements

### Requirement: Ages in days
Every `ago` age on the page (Open PRs, stuck since, stale since, the `GitHub` age in the top bar) SHALL read `<n>d ago` when it is 24 hours or more, `n` rounded down, and stay `<n>s ago`, `<n>m ago` or `<n>h ago` under 24 hours. An engineer's run elapsed time SHALL read `<n>d <n>h` when it is 24 hours or more and stay as it is under 24 hours. An age whose time does not parse SHALL read `?`, never `NaN`. An age whose time is ahead of the page clock SHALL read `0s`.

#### Scenario: An old PR
- **WHEN** an Open PRs row's PR was created 98 hours ago, and another 5 hours ago
- **THEN** the ages read `4d ago` and `5h ago`

#### Scenario: A long run
- **WHEN** an engineer's run has lasted 78 hours and 20 minutes
- **THEN** its elapsed time reads `3d 6h`
