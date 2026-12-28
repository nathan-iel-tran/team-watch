## ADDED Requirements

### Requirement: The page says each thing once
The page SHALL show the next-claim countdown once, in the header, on every panel view, and a failed source's reason once, in the notes banner. Other places SHALL point to the banner and never repeat the reason text. The model SHALL name the cause of each unknown it produces and the page SHALL render that cause without inferring it.

#### Scenario: Countdown
- **WHEN** the model has a next tick
- **THEN** one countdown is on the page, in the header, whether the panel shows the overview, a job, a list or the keys

#### Scenario: Unknown queue
- **WHEN** `up_next.claims` is null
- **THEN** `up_next.claims_unknown_because` lists records, config, scope, github or truncated, and Up next points to the banner for each

#### Scenario: Schedule failed
- **WHEN** the schedule source fails
- **THEN** its error occurs once on the page, in the banner, and Up next says `Schedule failed, reason at the top`

#### Scenario: Failed source
- **WHEN** GitHub has failed
- **THEN** its reason text occurs once on the page and Up next and Sources say the reason is at the top

### Requirement: Unknown and empty look different
A healthy station with no jobs SHALL say `none`. A station whose source failed SHALL show `?`.

#### Scenario: Empty board
- **WHEN** every source is ok and a station has no jobs
- **THEN** it shows `none` and no `?`

### Requirement: A Needs you row with no title says why
A Needs you row with no title SHALL say `closed` when the board lists the issue closed, else `title unavailable`. The footer SHALL name the first job the same way and SHALL NOT repeat its reason.

#### Scenario: Closed issue
- **WHEN** a Needs you job has no title and `closed` is true
- **THEN** the row and the footer say `closed`

### Requirement: Today counts hand merges
The footer's Today line SHALL show `n merged by hand`: in-scope PRs merged today that no run record names, or `?` while GitHub is unknown or a search hit its result limit.

#### Scenario: GitHub down
- **WHEN** the GitHub board has failed
- **THEN** `today.by_hand` is null and the footer shows `?`

### Requirement: Times use the model's clock
A time SHALL show hours and minutes only, and carry its day unless it falls on the day of the model's `now`.

#### Scenario: Later today
- **WHEN** the next librarian run is on the model's day
- **THEN** it shows as `HH:MM` with no day and no seconds
