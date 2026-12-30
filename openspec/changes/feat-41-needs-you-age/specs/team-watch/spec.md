## ADDED Requirements

### Requirement: Needs you row meta line
Each Needs you row SHALL show one meta line under its title, as text, in the page ink and at least 12 px. The line SHALL read the status word of the job (`Failed`, `Blocked`, `Needs your answer`, or `Needs a human` when the job has no record status or one the page does not know), then ` · waiting <age>` counted from the record's `ended`, else its `started`, left out when neither parses, then ` · PR <ci word>` only when the job has a PR url. The age SHALL be kept current by the page's tick repaint. Every other element of the row and the order of rows SHALL be unchanged.

#### Scenario: A failed job
- **WHEN** a Needs you job has status `failed` and an `ended` time
- **THEN** its row shows `Failed · waiting` and the age since `ended`

#### Scenario: No time
- **WHEN** a Needs you job has neither a parseable `ended` nor a parseable `started`
- **THEN** its meta line shows the status word and no age

#### Scenario: A PR
- **WHEN** a Needs you job has a PR url
- **THEN** its meta line ends with `PR` and the CI word the detail panel uses; without a PR url it shows neither

#### Scenario: Hostile text
- **WHEN** a title or reason holds markup
- **THEN** it is drawn as text and the meta line is unchanged

### Requirement: Sheet height on a short screen
On a viewport under 960 px wide and 500 px tall or less, the detail sheet SHALL take 60 vh instead of 70 vh, so a whole Needs you row stays visible above it.

#### Scenario: A landscape phone
- **WHEN** the page is 844 x 390 and a Needs you job is selected
- **THEN** the whole row of that job is above the sheet

### Requirement: Waiting fact
The detail panel of a Needs you job SHALL show a `Waiting` fact with the same age as its row. Jobs at other stations SHALL NOT show it.

#### Scenario: Opening a Needs you job
- **WHEN** the owner selects a Needs you job with a time
- **THEN** the panel lists `Waiting` with its age
