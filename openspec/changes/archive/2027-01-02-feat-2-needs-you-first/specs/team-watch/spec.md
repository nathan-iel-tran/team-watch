## MODIFIED Requirements

### Requirement: Flow line view
The page SHALL draw the loop as one horizontal line with the stations intake, dispatch, engineers, review and shipped as nodes; jobs as pills with their repo's colour, issue number and short repo name; the countdown at dispatch; one card per engineer slot; the review job's CI state and REVIEWED; return paths (handoff, question to chief answer, escalation to needs you, librarian, miner) below the line, dashed, with the stroke faint when empty and its words always at full strength; a detail panel for the selected job; a legend; a top bar that leads with `Needs you <n>`; and a footer with `Needs you <n>`, the first needs-you job's title and today's shipped, failed and answered counts. Needs you SHALL be the only element in vermillion. Text from GitHub or run records SHALL be inserted as text, never as HTML, and a URL SHALL become a link only when it is `https://github.com/<owner>/<repo>/(issues|pull)/<n>`. Jobs inside a station SHALL be ordered oldest first, and the footer's first job SHALL be the first needs you job in that order.

#### Scenario: Each return path occupied
- **WHEN** the model holds a handoff job, a chief answer job and a needs you job
- **THEN** those three paths are drawn at full opacity with their jobs, and with none only their dashed strokes are drawn at half opacity while their words stay at full strength with at least 4.5:1 contrast

#### Scenario: Hostile title
- **WHEN** an issue title is `<img src=x onerror=alert(1)>`
- **THEN** the panel shows that text literally and no element is created from it

#### Scenario: Hostile URL
- **WHEN** a record's `pr` is `javascript:alert(1)`
- **THEN** it is shown as text, no link or button carries it, and `o` opens the issue instead

#### Scenario: Footer counts
- **WHEN** one PR of a team record merged today, one record failed today and one chief answer was given today
- **THEN** the footer reads `Today 1 shipped · 1 failed · 1 answered`

#### Scenario: Footer names the first job by title
- **WHEN** the first needs you job is issue 310 titled `Pick the hero image` with the label `needs-human`
- **THEN** the footer reads `Needs you 1 · <repo> #310 · Pick the hero image`, not the label

### Requirement: Overflow
A station other than needs you with more than 5 jobs SHALL show 4 pills and `+<n>`, and activating `+<n>` SHALL list every job of that station in the panel. Needs you SHALL show every job and never `+<n>`.

#### Scenario: Busy intake
- **WHEN** 9 `ready` issues are in scope
- **THEN** intake shows 4 pills and `+5`, and activating it lists 9 jobs

#### Scenario: Busy needs you
- **WHEN** 12 jobs need the owner
- **THEN** needs you shows 12 rows and no `+<n>`

## ADDED Requirements

### Requirement: Needs you first
The top bar SHALL lead with `Needs you <n>`, in vermillion when `n` is above zero or unknown, and the tab title SHALL be `(<n>) team-watch` while `n` is above zero and `team-watch` otherwise. When the needs you station is unknown the count SHALL read `≥<n> ?` and the title `(≥<n>) team-watch`. The count SHALL be visible on the first screen at 390 px. A needs you row SHALL show the pill, the job's title on one line, and below it the engineer's question when the run record has one, else the record's reason; a job with neither SHALL show no second line, and no label name SHALL be shown as a reason. The detail panel SHALL show the question in full. `Record` SHALL read `question` from the run record and the model SHALL carry it on the job.

#### Scenario: Count in the bar and the title
- **WHEN** five jobs need the owner and the page is opened at 390x844
- **THEN** the top bar's `Needs you 5` is inside the first screen and `document.title` is `(5) team-watch`

#### Scenario: Nothing waiting
- **WHEN** no job needs the owner
- **THEN** the bar reads `Needs you 0` without vermillion and the title is `team-watch`

#### Scenario: Unknown count
- **WHEN** GitHub is down and one record has status `question`
- **THEN** the bar reads `Needs you ≥1 ?` and the title is `(≥1) team-watch`

#### Scenario: Row says what it needs
- **WHEN** a question record holds the text `Which of the two button styles do you want?` for issue 310 titled `Pick the hero image`
- **THEN** its row shows the title and that question, and not the word `question`

#### Scenario: Label-driven job has no echo
- **WHEN** an issue carries `needs-human` and has no run record
- **THEN** its job has a null reason and its row shows the title only

### Requirement: Stuck work
`config.json`'s `max_run_minutes` (default 90, an error when 0) SHALL be read. A running record whose process is gone SHALL give its job `stuck` kind `process_gone`, a running record older than `max_run_minutes` SHALL give `overrun`, and a job at review whose CI is `failure` SHALL give `ci_failed`; each carries `since`, the record's start (for `ci_failed` its end, else its start), or null when the record has no such time, and `header.stuck` SHALL count the stuck jobs (null when the run records are unknown). The page SHALL draw a stuck engineer card or review caption in full ink with a `Stuck` tag, the reason and its age, SHALL show `Stuck <n>` in the top bar while `n` is above zero, and SHALL use no vermillion for it. The detail panel SHALL carry a Stuck row.

#### Scenario: Process gone
- **WHEN** a running record has `alive` false and started 28 minutes ago
- **THEN** its job is stuck `process_gone` and its card reads `process gone · started 28m ago` under a `Stuck` tag

#### Scenario: Run past the limit
- **WHEN** `max_run_minutes` is 90 and an alive run started 2 h 58 m ago
- **THEN** its job is stuck `overrun`, and its card shows the running time and `over 90m limit`

#### Scenario: Inside the limit
- **WHEN** an alive run started 19 minutes ago
- **THEN** its job is not stuck

#### Scenario: CI failed at review
- **WHEN** a job's open PR has failed checks
- **THEN** its job is stuck `ci_failed` and its caption reads `CI failed · not reviewed` with its age under a `Stuck` tag, while a passed and REVIEWED PR keeps the plain caption

#### Scenario: Count in the bar
- **WHEN** two jobs are stuck
- **THEN** `header.stuck` is 2, the bar reads `Stuck 2` in full ink, and with none the bar shows no `Stuck`

### Requirement: Filter box returns focus
Leaving the filter box with `Esc` or `Enter` SHALL return keyboard focus to the control that had it when the box opened (the footer's `Filter` button, a job, a `+<n>` button), else to the board, and never to the document body.

#### Scenario: Esc after the Filter button
- **WHEN** the filter box was opened with the footer's `Filter` button and `Esc` is pressed in it
- **THEN** the filter is cleared, the box is hidden and focus is on the `Filter` button

#### Scenario: Esc after the slash key
- **WHEN** the filter box was opened with `/` from the page and `Esc` is pressed in it
- **THEN** focus is on the board, and from a focused job it is back on that job
