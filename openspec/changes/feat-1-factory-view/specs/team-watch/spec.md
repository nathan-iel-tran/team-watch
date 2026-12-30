## ADDED Requirements

### Requirement: Read-only sources
team-watch SHALL read the run records from `team-status --json`, the scope from `team-status --scope-json`, the next dispatcher tick from `team-schedule next`, the newest librarian and miner records under `$TEAM_STATE_DIR`, `owners`, `concurrency` and `dispatch_every_minutes` from `$TEAM_CONFIG_DIR/config.json`, and labels, PR state and checks from one `gh api graphql` query per owner per GitHub refresh. It SHALL NOT write to GitHub, `$TEAM_STATE_DIR` or `$TEAM_CONFIG_DIR`, SHALL NOT run `claude`, and SHALL NOT read run logs, transcripts or `HANDOFF.md`.

#### Scenario: Bounded GitHub calls
- **WHEN** the config has two owners and 30 open team issues
- **THEN** one GitHub refresh makes exactly two `gh api graphql` calls of its own (the scope search inside `team-status --scope-json` is that command's, and the fake `team-status` makes none) and no per-issue call

#### Scenario: Nothing written
- **WHEN** `team-watch --once` runs against fixture sources
- **THEN** the fake `gh` log holds only `api graphql` calls and the config and state directories are unchanged

### Requirement: Local read-only server
`team-watch` SHALL bind `127.0.0.1` on `--port` (default 7341), serve only `GET` routes (`/`, the embedded assets, `/model`, `/events`), answer any other method with 405 and any request whose `Host` is missing, repeated, or not `127.0.0.1:<port>` or `localhost:<port>` with 421, send a Content-Security-Policy of `'self'` sources only with `frame-ancestors 'none'` on every response, and never send an `Access-Control-*` header. The server SHALL be a std-only HTTP/1.1 implementation that never reads a request body (except that an open `/events` stream reads and discards what its client sends, only to notice the client hanging up: perf-29-release-closed-streams), closes every connection after one response, answers a malformed or ambiguous request with 400, bounds the size of a request head, the time to receive it, the time a client takes to read a response, and the number of open connections, and sends the security headers on every response it can produce, errors included. A slow `/events` stream SHALL NOT delay other requests; at most 4 streams SHALL be open at once and a fifth SHALL get 503; a stream that ends or stalls SHALL have its socket closed and its slot freed; a stream SHALL carry an event or a comment at least every 15 seconds. It SHALL open the browser at launch unless `--no-open` is given or it runs under SSH with no display, and SHALL print the URL, plus an `ssh -L` line under SSH. A port in use SHALL exit 1 naming the port.

#### Scenario: Foreign Host
- **WHEN** a request arrives with `Host: attacker.example:7341`
- **THEN** the response is 421 and holds no model data

#### Scenario: Missing Host
- **WHEN** a request arrives with no `Host` header, or with two
- **THEN** the response is 421

#### Scenario: No cross-origin read
- **WHEN** a request to `/model` carries `Origin: https://attacker.example`
- **THEN** the response has no `Access-Control-*` header

#### Scenario: Streams do not block
- **WHEN** two clients hold `/events` open and a third requests `/model`
- **THEN** `/model` answers within one second, and a fifth concurrent `/events` client gets 503

#### Scenario: Malformed request
- **WHEN** a request has a bad request line, a bad header, a non-ASCII byte, an HTTP version other than 1.0 or 1.1, a `Transfer-Encoding`, a repeated or non-numeric `Content-Length`, or a `GET` that announces a body
- **THEN** the response is 400 with the security headers and the connection is closed

#### Scenario: Hostile body size
- **WHEN** a request announces a `Content-Length` of 2^62, with any `Host`
- **THEN** the server stays up, answers (421, 405 or 400) without reading a body, and `/model` still answers

#### Scenario: Clients that hold a connection
- **WHEN** more clients than the connection limit connect and send nothing, a partial head, or a request they never read the answer to
- **THEN** each is closed within the head deadline or, once the client's and the server's socket buffers are full, within the write deadline, the surplus gets 503, and the server answers again once they are gone

#### Scenario: Stalled stream
- **WHEN** a client stops reading an `/events` stream
- **THEN** once the client's and the server's socket buffers are full, the next event must be taken within the write deadline or the slot is freed and the socket is closed, so a client that resumes reading sees the stream end

#### Scenario: Port in use
- **WHEN** the port is already bound
- **THEN** team-watch exits 1 and the message names the port and `--port`

#### Scenario: Launch under SSH
- **WHEN** `SSH_CONNECTION` is set and neither `DISPLAY` nor `BROWSER` is
- **THEN** no opener runs, and the output holds the URL and an `ssh -L <port>:127.0.0.1:<port>` line

#### Scenario: No open
- **WHEN** `--no-open` is given on a desktop
- **THEN** no opener runs and the URL is printed

#### Scenario: Opener fails
- **WHEN** the opener cannot start, exits non-zero or cannot be waited for
- **THEN** one line on stderr names the program and why (the exit status when it ran), never the URL, and the server keeps running with its exit code unchanged

#### Scenario: No write routes
- **WHEN** a `POST` is sent to any path
- **THEN** the response is 405 and nothing runs

#### Scenario: Live updates
- **WHEN** a page is connected to `/events` and a collector produces new data
- **THEN** the page receives one `model` event with the new model without a reload

#### Scenario: Silent stream
- **WHEN** an open `/events` stream delivers no `model` event for 30 seconds
- **THEN** the page fetches `/model`, shows itself as disconnected with the reason, freezes its clocks, and opens a new stream, returning to live on the next `model` event

#### Scenario: Server gone
- **WHEN** the connection to the server is lost
- **THEN** the page shows itself as disconnected, not live, and goes live again by itself when the server is back

#### Scenario: Disconnected text stays readable
- **WHEN** the page is disconnected, in the dark or the light theme, at desktop width or 390 px
- **THEN** every text element measures at least 4.5:1 (3:1 for text of 24 px and up) once its opacity and its real background are applied, and the frozen look comes from dimmed lines, nodes and dots and text inks chosen to keep 4.5:1, not from fading the text

### Requirement: Refresh and honest unknowns
The collectors SHALL refresh local sources every 5 seconds, unless `TEAM_WATCH_LOCAL_EVERY_MS` sets another period (the perf-4-test-local-cadence change), and GitHub, scope and schedule every 60 seconds. The model SHALL carry the time of the last good GitHub data and each source's error. When a source fails, the stations that depend on it SHALL have state `unknown` with the error and the page SHALL show them as `?`; no station SHALL be shown empty because of an error.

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

### Requirement: Station placement
Each `(repo, issue)` job SHALL be placed at exactly one station by the first matching rule in the design's station table, and only jobs in repos the scope lists SHALL be in the model.

#### Scenario: A job at each station
- **WHEN** fixtures hold a `ready` issue, a `claimed:eng` issue with no record, a running record, an `answered` record, a `question` issue, a `needs-human` issue, a `handoff` record, a `pr` record with an open PR and one merged today
- **THEN** each job appears once, at intake, dispatch, engineers, chief answer, needs you, needs you, handoff, review and shipped respectively

#### Scenario: Relabelled ready wins over an old record
- **WHEN** a record is `question`, `failed` or `pr` (merged today) and the issue now carries `ready` with none of `epic`, `claimed:eng`, `question`, `needs-human`
- **THEN** the job is at intake

#### Scenario: Merged this morning east of UTC
- **WHEN** the host is at UTC+11, it is 08:00 local, and a team PR merged at 07:30 local (the previous UTC day)
- **THEN** the job is at shipped and counted in today's shipped

#### Scenario: Out of scope
- **WHEN** a `ready` issue sits in a repo the scope does not list
- **THEN** it is not in the model

### Requirement: Engineer slots
The engineers station SHALL hold `concurrency` slots. Each busy slot SHALL carry the job, elapsed seconds since `started` and `alive`; running records beyond `concurrency` SHALL still be listed and counted in `header.engineers.busy`.

#### Scenario: Four engineers across four repos
- **WHEN** `concurrency` is 4 and four running records are in four repos
- **THEN** four slots hold jobs from four different repos and the header reads 4 of 4

#### Scenario: More runs than slots
- **WHEN** `concurrency` is 1 and two running records exist
- **THEN** both are in the engineers station and the header reads 2 of 1

#### Scenario: Process gone
- **WHEN** a running record has `alive` false
- **THEN** its slot has `alive` false and the page shows `process gone` instead of the elapsed ticker

### Requirement: Flow line view
The page SHALL draw the loop as one horizontal line with the stations intake, dispatch, engineers, review and shipped as nodes; jobs as pills with their repo's colour, issue number and short repo name; the countdown at dispatch; one card per engineer slot; the review job's CI state and REVIEWED; return paths (handoff, question to chief answer, escalation to needs you, librarian, miner) below the line, dashed, with the stroke faint when empty and its words always at full strength; a detail panel for the selected job; a legend; and a footer with `Needs you <n>`, the first reason and today's shipped, failed and answered counts. Needs you SHALL be the only element in vermillion. Text from GitHub or run records SHALL be inserted as text, never as HTML, and a URL SHALL become a link only when it is `https://github.com/<owner>/<repo>/(issues|pull)/<n>`. Jobs inside a station SHALL be ordered oldest first, and the footer's first reason SHALL be the first needs you job in that order.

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

### Requirement: Overflow
A station with more than 5 jobs SHALL show 4 pills and `+<n>`, and activating `+<n>` SHALL list every job of that station in the panel.

#### Scenario: Busy intake
- **WHEN** 9 `ready` issues are in scope
- **THEN** intake shows 4 pills and `+5`, and activating it lists 9 jobs

### Requirement: Interaction and layout
Clicking a job SHALL select it; arrow keys SHALL move the selection in loop order; `Enter` SHALL focus the open panel, whether it shows a job, a list or the keys, from the page, the board or the control the panel is anchored to; `o` SHALL open the PR, else the issue, in a new tab once per key press (a held key does not repeat it); `/` SHALL filter by repo; `Esc` SHALL clear the selection and panel, and a second press the filter, except that inside the filter box `Esc` SHALL clear the filter first and leave the selection and panel; `?` SHALL show or hide the keys (`o`, `/` and `?` also follow the next requirement). Opening a `+<n>` list SHALL clear the selection, and an arrow key that selects a job with no pill SHALL move focus to its `+<n>`. Every control SHALL be a button, link or input with visible focus. Below 960 px the panel SHALL become a bottom sheet; picking a job or `+<n>`, and while the sheet is open moving keyboard focus onto one, SHALL scroll that control above the sheet, and a live update SHALL NOT move the page. Below 600 px the line SHALL run vertically with no horizontal scroll. When the panel closes, keyboard focus SHALL return to the job that opened it (or to its `+<n>` button when the job has no pill), and focus the user has moved to another control SHALL stay where it is. When the control that has focus disappears in an update, focus SHALL move to the panel while it is open, to the `+<n>` of the station a focused job moved behind, or else to the board, and SHALL never be dropped to the document body.

#### Scenario: Detail panel
- **WHEN** a review job is selected
- **THEN** the panel shows the repo, issue, title, PR link, CI state and whether REVIEWED is present

#### Scenario: Phone width
- **WHEN** the snapshot is opened at 390 px wide
- **THEN** every station label is visible, the page does not scroll sideways and the panel opens as a sheet

#### Scenario: Sheet keeps the tapped job in view
- **WHEN** any job or `+<n>` is tapped at 390x844 and the sheet opens
- **THEN** the job, with its caption, is scrolled into view above the sheet and nothing covers it

#### Scenario: Tab keeps the focused job above the sheet
- **WHEN** the sheet is open at 390x844 or 844x390 and `Tab` or `Shift+Tab` moves focus along the jobs and `+<n>` buttons
- **THEN** each one that takes focus is scrolled fully above the sheet, never left under it

#### Scenario: Filtered text stays readable
- **WHEN** a repo filter dims the jobs of other repos, in the dark or the light theme, at desktop width or 390 px
- **THEN** every text element still measures at least 4.5:1, because a dimmed job loses its fill, takes the quiet rule colour for its border, shows a fainter dot and uses a text colour chosen to keep 4.5:1, instead of fading with opacity

#### Scenario: Filter placeholder stays readable
- **WHEN** the filter box is open and empty, in the dark or the light theme
- **THEN** its placeholder measures at least 4.5:1 against the box

#### Scenario: Focus after closing the panel
- **WHEN** the panel is closed with `Esc` or the Close button while focus is in the panel or nowhere
- **THEN** focus is on the job that opened it, or on `+<n>` when that job has no pill, and when focus is on another control it is not moved

#### Scenario: Focused job disappears
- **WHEN** a job has keyboard focus and an update moves it behind a station's `+<n>`, or removes it, with the panel closed
- **THEN** focus is on that station's `+<n>` in the first case and on the board in the second, and with the panel open it is on the panel

### Requirement: Character key shortcuts
The single-character shortcuts (`o`, `/` and `?`) SHALL do nothing while keyboard focus is in a text field, a text area, a select or editable content, so typing there is never taken as a command (WCAG 2.1.4). They SHALL also do nothing, leaving the key press to the browser, while the `Single-key shortcuts` setting is off. The setting SHALL be a checkbox in the keys view, on by default, saved in the browser's `localStorage` and read again on load. The keys view SHALL be reachable without a character key, through a visible `Keys` button in the footer that shows and hides it and moves focus into it and shows a pressed state while the keys view is open, so turning the shortcuts off never hides the way back to the setting, and the keys view SHALL mark `o`, `/` and `?` as off while the setting is off. The repo filter SHALL be reachable without a character key too, through a visible `Filter` button beside the `Keys` button that shows the filter box and moves focus into it. Both buttons SHALL be at least 44 px tall below 960 px and SHALL stay visible above an open sheet when they are tapped, clicked or reached with `Tab`. Arrow keys, `Enter` and `Esc` are not character keys and SHALL work whatever the setting is, except in a text field, which keeps its own keys. When the browser refuses to store the setting, the checkbox SHALL still take effect until the page is reloaded and the keys view SHALL say the setting is not saved.

#### Scenario: Typing in the filter box
- **WHEN** focus is in the repo filter box and `o`, `/` or `?` is typed
- **THEN** the characters land in the box, no tab opens, no second filter opens and the panel does not change

#### Scenario: Typing in any other field
- **WHEN** focus is in a text area, a select or editable content and `o`, `/` or `?` is pressed
- **THEN** no tab opens, the filter box does not open and the panel does not change

#### Scenario: Shortcuts off
- **WHEN** the setting is off and focus is on the page, the board or a job
- **THEN** `o` opens no tab, `/` does not open the filter box and `?` does not show the keys, and the arrow keys, `Enter` and `Esc` still work

#### Scenario: Shortcuts on by default
- **WHEN** the page loads with nothing saved
- **THEN** `o`, `/` and `?` work from the page, the board or a job

#### Scenario: The setting is kept
- **WHEN** the setting is turned off and the page is reloaded
- **THEN** it is still off, and after it is turned on and the page reloaded it is on

#### Scenario: The way back stays open
- **WHEN** the setting is off and a keyboard user presses `Tab` to the footer's `Keys` button, `Enter`, `Tab` to the checkbox and `Space`
- **THEN** the keys view is open, the checkbox is checked and `o`, `/` and `?` work again

#### Scenario: Filtering with the shortcuts off
- **WHEN** the setting is off and the footer's `Filter` button is pressed
- **THEN** the filter box is shown with focus in it, and typing narrows the jobs to the matching repos

#### Scenario: Footer buttons above the sheet
- **WHEN** the sheet is open at 390x844 or 844x390 and `Tab` moves focus from the checkbox to the footer's `Filter` and `Keys` buttons, or the `Keys` button is tapped to open the sheet
- **THEN** the button is scrolled fully above the sheet, never left under it

#### Scenario: Keys button shows it is open
- **WHEN** the keys view is open
- **THEN** the `Keys` button has `aria-expanded="true"` and takes the full ink and a thicker underline, and closing the view puts it back

#### Scenario: Storage refused
- **WHEN** the browser refuses to store the setting
- **THEN** the checkbox still changes what the keys do until the page is reloaded, and the keys view says the setting is not saved

### Requirement: One-shot modes
`--once` SHALL run each collector once, print the model as JSON and exit 0, or 1 when any source failed. `--snapshot <file>` SHALL write one self-contained HTML file holding the page, its assets and the model, needing no server and no network, and exit.

#### Scenario: One source fails
- **WHEN** only `team-schedule next` fails
- **THEN** `--once` prints the full model and exits 1

#### Scenario: Hostile title in a snapshot
- **WHEN** an issue title is `</script><script>alert(1)</script>` and a snapshot is written
- **THEN** the file holds the title only in escaped form, the page shows it as text, and no script but the snapshot's own runs

#### Scenario: Proof from fixtures
- **WHEN** the PR proof snapshot is made
- **THEN** it is built from the fixture sources and holds only `example-owner` and `example-org` names

#### Scenario: Snapshot offline
- **WHEN** a snapshot file is opened with networking disabled
- **THEN** the flow line renders with the embedded model and fonts, and the browser reports no CSP violation

### Requirement: Install parity
`install.sh` and `install.ps1` SHALL both build and install the binary with `cargo install --locked --path .` and fail with a clear message when `cargo` is missing.

#### Scenario: Installers agree
- **WHEN** the install test reads both installers
- **THEN** each holds `cargo install --locked --path .` and a missing-cargo message
