# team-watch Specification

## Purpose
TBD - created by archiving change feat-1-factory-view. Update Purpose after archive.
## Requirements
### Requirement: Read-only sources
team-watch SHALL read the run records from `team-status --json`, the scope from `team-status --scope-json`, the next dispatcher tick from `team-schedule next`, the newest librarian and miner records under `$TEAM_STATE_DIR`, `owners`, `concurrency` and `dispatch_every_minutes` from `$TEAM_CONFIG_DIR/config.json`, and labels, PR state and checks from one `gh api graphql` query per owner per GitHub refresh. It SHALL NOT write to GitHub, `$TEAM_STATE_DIR` or `$TEAM_CONFIG_DIR`, and SHALL NOT read run logs, transcripts or `HANDOFF.md`. It SHALL NOT run `claude` unless it was started with `--chat`.

#### Scenario: Bounded GitHub calls
- **WHEN** the config has two owners and 30 open team issues
- **THEN** one GitHub refresh makes exactly two `gh api graphql` calls of its own (the scope search inside `team-status --scope-json` is that command's, and the fake `team-status` makes none) and no per-issue call

#### Scenario: Nothing written
- **WHEN** `team-watch --once` runs against fixture sources
- **THEN** the fake `gh` log holds only `api graphql` calls and the config and state directories are unchanged

### Requirement: Local read-only server
`team-watch` SHALL bind `127.0.0.1` on `--port` (default 7341). Unless started with `--chat` it SHALL serve only `GET` routes (`/`, the embedded assets, `/model`, `/events`) and answer any other method on any path with 405 and `Allow: GET`, and every response SHALL be the same as before `--chat` existed, except that `/app.js` gains an inert `team-watch:stream` event and a `#chat` key guard. It SHALL answer any request whose `Host` is missing, repeated, or not `127.0.0.1:<port>` or `localhost:<port>` with 421, send a Content-Security-Policy of `'self'` sources only with `frame-ancestors 'none'` on every response, and never send an `Access-Control-*` header. The server SHALL be a std-only HTTP/1.1 implementation that never reads a request body (except on the two chat routes of a server started with `--chat`), closes every connection after one response, answers a malformed or ambiguous request with 400, bounds the size of a request head, the time to receive it, the time a client takes to read a response, and the number of open connections, and sends the security headers on every response it can produce, errors included. A slow `/events` stream SHALL NOT delay other requests; at most 4 streams SHALL be open at once; a stream request that finds all 4 slots taken SHALL make every open stream that is not in the middle of a write look, on its own thread and its own socket, without waiting and without reading anything, for a client that has closed, half-closed or reset the connection, and SHALL go on asking for up to 1 second; it SHALL be served as soon as a slot is given up and SHALL get 503 when none is; a stream that ends or stalls, whose client is found to have left, or whose thread panics SHALL have its socket closed and its slot freed; a client that has only left SHALL NOT be reported on standard error; a client that sent bytes after its request head and then closed is found as before, by the next write that fails; a stream SHALL carry an event or a comment at least every 15 seconds, however often it is asked to look. It SHALL open the browser at launch unless `--no-open` is given or it runs under SSH with no display, and SHALL print the URL, plus an `ssh -L` line under SSH. A port in use SHALL exit 1 naming the port. This requirement SHALL replace feat-39's "Local read-only server", of which it keeps every clause and scenario and changes only the clauses on the stream limit and on closing a stream.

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
- **THEN** `/model` answers within one second, and a fifth concurrent `/events` client, the other four still connected, gets 503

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

#### Scenario: Quick reloads
- **WHEN** a client opens `/events` and closes it twenty times in a row on a server that has nothing to send
- **THEN** every one of the twenty is served, without any write to a closed client, and nothing is printed on standard error

#### Scenario: Client closes while a request waits
- **WHEN** four clients hold `/events` open, a fifth request is waiting for a slot, and one of the four then closes
- **THEN** the fifth is served and the other three keep receiving events

#### Scenario: Half-closed stream
- **WHEN** a client shuts the sending side of an open `/events` connection and a fifth stream is requested
- **THEN** the fifth is served and the half-closed client sees its connection closed

#### Scenario: Reset stream
- **WHEN** clients close `/events` connections with an event still unread, so that the connection is reset, whether the stream was idle or in the middle of a write
- **THEN** their slots are freed and nothing is printed on standard error

#### Scenario: Live clients keep their slots
- **WHEN** four clients hold `/events` open and stay, and a fifth stream is requested
- **THEN** the fifth gets 503 no sooner than the wait, nothing is printed on standard error, and each of the four still receives the next event in full, however large

#### Scenario: Client that sent more bytes
- **WHEN** a client holding `/events` open has sent bytes after its request head and a fifth stream is requested
- **THEN** it keeps its slot and receives the next event, and once it closes its slot is freed by the writes that follow

#### Scenario: Requests arriving together
- **WHEN** four clients have closed their streams and twelve stream requests arrive at once
- **THEN** four are served, eight get 503, and no connection is left held but the four streams'

#### Scenario: Comments while a request waits
- **WHEN** a stream request keeps waiting for a slot that four live clients hold
- **THEN** each of the four still receives its comment

#### Scenario: Stream thread panics
- **WHEN** the thread serving a stream panics
- **THEN** its slot and its connection are freed, its client sees the connection closed, and new streams are served

#### Scenario: Stopped with streams open
- **WHEN** the server stops while some stream clients are connected and others have closed
- **THEN** every slot is freed, the connected clients see the stream end, and nothing is printed on standard error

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
- **WHEN** a `POST` is sent to any path, `/chat` and `/chat/stop` included, on a server started without `--chat`
- **THEN** the response is 405 with `Allow: GET` and nothing runs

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

### Requirement: Up next panel
With no job selected the detail panel SHALL show the countdown to the next dispatcher claim, the free engineer slots, the jobs the next tick will claim in dispatch's pick order (as many as there are free slots, the rest as a count), the ready issues dispatch will skip with the reason, and the next librarian and miner run times. When the queue cannot be known the panel SHALL say so with the source error and SHALL NOT draw an empty queue.

#### Scenario: Healthy
- **WHEN** one slot is free and two issues are ready
- **THEN** the panel lists the first in dispatch order as `1st` and counts the second as waiting for a slot

#### Scenario: Nothing ready
- **WHEN** no issue is ready
- **THEN** the panel reads `Nothing is waiting`

#### Scenario: GitHub down
- **WHEN** the GitHub source failed
- **THEN** the panel reads `The queue is unknown` with the reason and never `Nothing is waiting`

### Requirement: Concurrent refresh
A GitHub refresh SHALL run `team-status --scope-json` and each configured owner's `gh api graphql` at the same time and record each result on its own. `--once` and `--snapshot` SHALL run the local, GitHub and schedule collectors at the same time.

#### Scenario: Two owners
- **WHEN** two owners are configured and each command of a refresh answers only after the others have started
- **THEN** the refresh completes with the scope and both boards good

#### Scenario: One owner fails at the same time
- **WHEN** two owners are queried at once and one query fails
- **THEN** only that owner's board carries the error, and the scope and the other board are good

### Requirement: CI runs every Rust test in one pool
The CI test jobs on ubuntu, macOS and windows SHALL run the Rust tests with `cargo nextest run --locked`, so test binaries do not wait for each other, and SHALL also run `cargo test --locked --doc`, so no doc test is dropped.

#### Scenario: Workflow drifts back
- **WHEN** a test job in `.github/workflows/ci.yml` runs `cargo test --locked` again or drops the doc tests
- **THEN** `tests/workflows.rs` fails

### Requirement: CI page-test browser
The CI page tests SHALL run on the Chromium headless shell build that the locked `playwright-core` names, cached under a key that includes the hash of `package-lock.json`.

#### Scenario: Playwright upgrade
- **WHEN** `package-lock.json` changes the `playwright-core` version
- **THEN** the cache key changes and CI installs that version's headless shell instead of reusing the old one

#### Scenario: Workflow drifts
- **WHEN** the cache key drops the lockfile hash or the page tests run before `TEAM_WATCH_CHROME` is set
- **THEN** `tests/workflows.rs` fails

### Requirement: Local collector period override
The server SHALL run its local collector every `TEAM_WATCH_LOCAL_EVERY_MS` milliseconds when that variable is set, and every 5 seconds when it is unset. A value that is not a whole number of milliseconds above 0 SHALL stop the server with exit 1 and one stderr line naming the variable, before it listens. The GitHub and schedule periods SHALL NOT change. This is the one exception to the 5 second local refresh of the Collectors requirement in feat-1-factory-view.

#### Scenario: Short period
- **WHEN** the server starts with `TEAM_WATCH_LOCAL_EVERY_MS=200`
- **THEN** an `/events` client receives five model events within 4 seconds

#### Scenario: Bad value
- **WHEN** the server starts with `TEAM_WATCH_LOCAL_EVERY_MS` set to `0`, `-5`, `1.5`, `soon` or empty
- **THEN** it exits 1 with one stderr line starting `team-watch: TEAM_WATCH_LOCAL_EVERY_MS` and prints no URL

### Requirement: Public-safety scan fails closed
`scripts/public-safety-scan.sh` SHALL report every finding as `public-safety: <file>:<line>:<match> (<check>)`, grouped by file in scan order, and SHALL exit 1 when `grep` itself fails, when `grep` prints a line that names no scanned file, when a scanned file name contains a colon, and when a scanned file is named `-`.

#### Scenario: Several files
- **WHEN** a scan covers several files with findings from different checks and a clean file among them
- **THEN** each finding names its own file, in file order, and the clean file is not named

#### Scenario: Colon in a file name
- **WHEN** a scanned file is named `a:b.md`
- **THEN** the scan exits 1 and says the file name cannot be scanned

### Requirement: CI Rust toolchain
CI SHALL install the latest stable Rust only on the ubuntu leg of the `test` job, which runs tests, clippy and fmt, and in the `coverage` job (which needs the `llvm-tools-preview` component). The macOS leg, the `windows` job and the `page-tests` job SHALL build with the runner image's preinstalled stable, and the workflow SHALL set `CARGO_INCREMENTAL: 0` for every job.

#### Scenario: New release lagging the image
- **WHEN** a new stable Rust ships before the runner images carry it
- **THEN** the ubuntu test leg runs on the new stable, and the macOS, windows and page-test jobs skip the download and build on the image's stable

#### Scenario: Workflow drifts
- **WHEN** the toolchain step loses its ubuntu guard, appears in a job other than the ubuntu `test` leg and `coverage`, or `CARGO_INCREMENTAL: 0` leaves the top-level env
- **THEN** `tests/workflows.rs` fails

#### Scenario: Coverage job needs llvm-tools
- **WHEN** the `coverage` job runs
- **THEN** it installs stable with `llvm-tools-preview` through the same pinned toolchain action as the ubuntu test leg

#### Scenario: Toolchain step drifts
- **WHEN** a toolchain step appears in any job other than the ubuntu `test` leg and `coverage`, or the coverage step is not the same pinned action with `llvm-tools-preview`
- **THEN** `tests/workflows.rs` fails

### Requirement: CI lint leg
CI SHALL run `cargo clippy --locked --all-targets -- -D warnings` and `cargo fmt --check` once per run, on the ubuntu leg of the `test` job, and SHALL NOT run them on the macOS leg while no source or test file has a macOS-only cfg.

#### Scenario: Lint runs on ubuntu only
- **WHEN** the `test` job runs on ubuntu-latest and macos-26-intel
- **THEN** clippy and fmt run on ubuntu-latest and are skipped on macos-26-intel

#### Scenario: macOS-only cfg appears
- **WHEN** a file in `src/`, `tests/` or `build.rs` has a cfg attribute naming `target_os = "macos"` or `target_vendor = "apple"`
- **THEN** `tests/workflows.rs` fails, saying to run clippy on the macOS leg again

#### Scenario: cfg expression
- **WHEN** a file uses `cfg!(target_os = "macos")` as an expression
- **THEN** the guard passes, because both branches compile on every target

### Requirement: CI superseded runs
CI SHALL cancel a pull-request run when a newer run starts for the same pull request, and SHALL NOT cancel or drop a run on main.

#### Scenario: New push to a pull request
- **WHEN** a push to a pull request starts a CI run while an older run for that pull request is still running
- **THEN** the older run is cancelled

#### Scenario: Two pushes to main
- **WHEN** two pushes to main start CI runs close together
- **THEN** both runs run to completion

#### Scenario: Workflow drifts
- **WHEN** the `concurrency:` block is missing, keys on the ref alone, or cancels runs that are not pull-request runs
- **THEN** `tests/workflows.rs` fails

### Requirement: Filter box falls back to the panel's anchor
When the control that had focus as the filter box opened no longer exists as the box is left with `Esc` or `Enter`, keyboard focus SHALL go to the control the open panel is anchored to (the selected job's pill or its `+<n>` button, the `+<n>` button of an open list, or the `Keys` button while the keys view is open), else to the board, and never to the document body.

#### Scenario: Esc after the opener disappeared
- **WHEN** a job is selected, focus was on another job when `/` opened the box, a live update removes that job, and `Esc` is pressed in the box
- **THEN** the filter is cleared, the box is hidden and focus is on the selected job

### Requirement: Captains strip
The page SHALL show, above the flow line and without changing its layout, one card per role in the order chief, eng, designer, reviewer, security, mechanic, librarian, miner. Each card SHALL show an animated sprite, the role name and a count badge of the jobs in that role's hands. The sprite SHALL be idle, working, blocked or done, animated with CSS `steps()` from the active sprite sheet. Blocked and done SHALL draw a "!" and a tick with a dark outline.

#### Scenario: Idle sprites animate
- **WHEN** no job is in a role's hands
- **THEN** its sprite is idle and a `steps()` animation is running under it

#### Scenario: A stuck or Needs you job blocks its role
- **WHEN** a job in a role's hands is stuck or at Needs you
- **THEN** that role's sprite is blocked and its card shows a "!"

#### Scenario: Unknown station
- **WHEN** a station that feeds a role is unknown
- **THEN** the card's badge reads `?` with the reason

### Requirement: Sprite sheet
The sheet SHALL be a PNG of 16 px cells with eight rows in role order and `frames.json` beside it giving the frame count per state per role. team-watch SHALL ship a default sheet of plain geometric figures, one colour per role, and its `frames.json`. The config key `sprites.path` SHALL name a directory holding `sheet.png` and `frames.json`; when set and valid it SHALL replace the default.

#### Scenario: Default sheet
- **WHEN** `sprites.path` is not set
- **THEN** the default sheet is active and no `?` is shown

#### Scenario: Override
- **WHEN** `sprites.path` names a valid directory
- **THEN** its sheet is active and `sprites.source` is `custom`

#### Scenario: Bad path
- **WHEN** `sprites.path` is missing, unreadable or invalid
- **THEN** the default sheet stays active, the strip shows a `?` with the reason as text, and the strip is never blank

### Requirement: Snapshot sheet
`--snapshot` SHALL inline the active sheet as a `data:image/png` URI, because the snapshot CSP allows `img-src data:` only. The live server SHALL serve the active sheet at `/sprites/<rev>.png` and the built-in sheet at `/sprites/default.png`, and nothing else under `/sprites/`.

#### Scenario: Snapshot
- **WHEN** a snapshot is written
- **THEN** the embedded model's `sprites.sheet` is a `data:image/png;base64,` URI and the page shows no CSP violation

### Requirement: PR body check
Every pull request SHALL run the fleet `pr-template` check from a workflow pinned to a full commit SHA, on a GitHub-hosted runner.

#### Scenario: Body skips a template section
- **WHEN** a pull request body lacks a required template section
- **THEN** the `pr-template` check fails

#### Scenario: Workflow drifts
- **WHEN** `pr-template.yml` is missing, uses a branch or short ref, or names a self-hosted runner
- **THEN** `tests/workflows.rs` fails

### Requirement: CI macOS leg skips the PowerShell installer tests
The CI macOS test leg SHALL NOT run the `powershell::` tests, and the ubuntu test leg and the windows job SHALL run them.

#### Scenario: macOS leg
- **WHEN** the macOS test leg runs nextest
- **THEN** it filters out tests named `powershell::*`

#### Scenario: Other legs
- **WHEN** the ubuntu test leg or the windows job runs nextest
- **THEN** it runs every test, `powershell::*` included

#### Scenario: Workflow drifts
- **WHEN** the macOS leg loses the filter, or another leg gains it
- **THEN** `tests/workflows.rs` fails

### Requirement: Changelog fragments
A change SHALL record its changelog entry as one file `changelog.d/<type-N>.md` holding one non-empty line that is not a bullet and does not start with its ID, and a release folds the fragments into `CHANGELOG.md` and deletes them. Not editing `CHANGELOG.md` outside a release is guidance in `CLAUDE.md`, not enforced by a check.

#### Scenario: Fragment breaks the convention
- **WHEN** a file in `changelog.d/` other than `README.md` is not named `<type>-<N>.md` (lower-case type, N without a leading zero), is empty, has more than one line, is a bullet or starts with its ID
- **THEN** `tests/layout.rs` fails

### Requirement: Build identity
team-watch SHALL record at build time the short git commit hash of the checkout it is built from, with `-dirty` appended when the work tree has uncommitted changes. `--version` SHALL print `team-watch <version> (<build>)`, and the page footer SHALL show the build string. When the build is not from a git checkout the build string SHALL be `unknown (no git checkout)`, and the build SHALL still succeed.

#### Scenario: Version names the commit
- **WHEN** `team-watch --version` runs from a build of a git checkout
- **THEN** the line contains the output of `git rev-parse --short HEAD` for that checkout

#### Scenario: Footer names the commit
- **WHEN** the page is served or written with `--snapshot`
- **THEN** its footer holds the same build string as `--version`

#### Scenario: Dirty inputs
- **WHEN** a file under `src`, `assets`, `Cargo.toml` or `Cargo.lock` differs from HEAD, tracked or untracked
- **THEN** the build string is the hash followed by `-dirty`, and a rebuild after the edit says so

#### Scenario: Git fails
- **WHEN** git is present and the directory is a checkout but a git command fails
- **THEN** the build string is `unknown (git failed)` and the build prints a warning with git's message

#### Scenario: No git checkout
- **WHEN** the crate is built where there is no git checkout
- **THEN** the build succeeds and `--version` and the footer say `unknown (no git checkout)`

### Requirement: Needs you first on a phone
On a viewport under 600 px wide, when the Needs you count is above 0 or its source is unknown (the state that draws it hot), the page SHALL draw Needs you above the captains strip and the stations. When it is neither it SHALL stay in its place in the flow line. The captains strip SHALL be one horizontally scrollable row. Layout at 600 px and wider SHALL not change.

#### Scenario: Needs you waits
- **WHEN** the page is 390 px wide and Needs you holds a job
- **THEN** the top of Needs you is above the top of the captains strip and above every station

#### Scenario: Keyboard order follows
- **WHEN** Needs you is drawn first on a phone
- **THEN** it is also first in the page order, so Tab reaches its jobs before the strip and the stations, and it returns to the flow line when the page widens

#### Scenario: Focus survives the move
- **WHEN** a Needs you job has focus and the page crosses 600 px in either direction
- **THEN** that job still has focus after Needs you moves

#### Scenario: Nothing waits
- **WHEN** the page is 390 px wide and Needs you holds no job
- **THEN** Needs you keeps its place in the flow line, below the captains strip

#### Scenario: One row
- **WHEN** the page is 390 px wide
- **THEN** all eight captain cards share one row and the strip scrolls sideways

### Requirement: Needs you reason in full
The reason or question of a Needs you row SHALL be shown whole at every width, never clamped to a number of lines.

#### Scenario: A long instruction
- **WHEN** a Needs you row has a reason longer than two lines at 390 px
- **THEN** every line of it is visible

### Requirement: GitHub searches are scoped to the in-scope repos
For each owner the GitHub collector SHALL make one `gh api graphql` call whose searches name that owner's in-scope repos (`repo:<owner>/<name>`) and never `user:<owner>`. An owner with no repo in scope SHALL NOT be queried.

#### Scenario: Two repos in scope
- **WHEN** the scope lists `example-owner/app` and `example-owner/web`
- **THEN** the issue, open PR, merged PR and closed issue searches each start with `repo:example-owner/app repo:example-owner/web`

### Requirement: A closed issue is not in Needs you
A failed or blocked record whose issue was closed since yesterday (UTC) SHALL NOT appear in Needs you or count in `today.failed`. While any board is unavailable, `today.failed` SHALL be unknown, since the closed issues cannot be known.

#### Scenario: Blocked record, issue closed
- **WHEN** a record is blocked and ended today and its issue is in the closed search
- **THEN** Needs you does not list it

### Requirement: A long claim title is cut with an ellipsis
In the Up next panel, a claim row whose issue title does not fit SHALL show the title on one line, cut with a visible ellipsis. The rank of the row SHALL stay fully visible.

#### Scenario: Long title at a phone width
- **WHEN** a claim has a title longer than the row at 390px wide
- **THEN** the title is on one line and ends in an ellipsis
- **AND** the rank is fully visible

#### Scenario: Long title at a desktop width
- **WHEN** a claim has a title longer than the row at 1280px wide
- **THEN** the title is on one line and ends in an ellipsis
- **AND** the rank is fully visible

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

### Requirement: CI actions pinned
Every action in `ci.yml` SHALL be pinned to a full commit SHA with a version comment, and Dependabot SHALL propose updates to the pins.

#### Scenario: Pins go stale
- **WHEN** a month passes
- **THEN** Dependabot opens one grouped pull request for the `github-actions` updates

### Requirement: A Stuck card stays on one line
A Stuck card in the Engineers column SHALL show its text on one line, cut with a visible ellipsis when it does not fit, and SHALL have the same height as a plain card. The full text SHALL be available in the `title` of the card's text.

#### Scenario: Long text at a phone width
- **WHEN** a Stuck job has text longer than the card at 390px wide
- **THEN** the card is as tall as a plain card and the text ends in an ellipsis
- **AND** the full text is in the title

#### Scenario: Long text at a desktop width
- **WHEN** a Stuck job has text longer than the card at 1280px wide
- **THEN** the card is as tall as a plain card and the text ends in an ellipsis
- **AND** the full text is in the title

### Requirement: Build commit rerun triggers
The build script SHALL rerun when HEAD, the current branch ref, packed-refs or the reftable stack (including the common-dir reftable stack of a linked worktree) changes, and SHALL NOT rerun because the git index changed. A build whose only change since the last run is an index update MAY keep a stale `-dirty` suffix until a build input file changes or the commit changes.

#### Scenario: Commit reruns the build
- **WHEN** a commit, checkout, reset or amend moves HEAD or its branch ref, in a plain or linked worktree, with loose, packed or reftable refs
- **THEN** the watched git paths change and the build string is recomputed

#### Scenario: Index refresh does not rerun
- **WHEN** `git status` or `git add` updates only the index
- **THEN** the index is not among the watched paths and the crate is not rebuilt

#### Scenario: Index-only dirty staleness
- **WHEN** the only change is staging an edit already present in the work tree
- **THEN** the build string may keep its previous `-dirty` state until a build input file changes or the commit changes

### Requirement: Chat mode
`--chat` SHALL turn on `POST /chat`, `POST /chat/stop`, `GET /chat/dirs` and the page's `GET /chat.js` and `GET /chat.css`, and nothing else, on Unix only; on Windows `--chat` SHALL exit 2 with a message on stderr and no server. It SHALL NOT combine with `--once` or `--snapshot`. At start it SHALL generate a token of 256 bits from the operating system's random source, resolve the chat root and print one line naming the root, and any failure there SHALL exit 2 with a message and no server. The token SHALL be embedded in `/` as `<meta name="team-watch-chat" content="<hex>">` and appear in no other response.

A chat request SHALL be refused, with no side effect, unless all hold, checked in this order: `Host` is ours (else 421); the method is `POST` (else 405 with `Allow: POST`); exactly one `Origin` that is exactly `http://127.0.0.1:<port>` or `http://localhost:<port>` (else 403); exactly one `X-Team-Watch-Token` equal to the launch token, compared in constant time (else 403); exactly one `Content-Type` of `application/json`, optionally with `charset=utf-8` (else 415); a `Content-Length` of at least 1 (else 400) and at most 65536 (else 413, before any body byte is read); a body that arrives complete within the head deadline (400 if the client leaves early, 408 if it stalls) and is one JSON object holding only the documented fields (else 400). `POST /chat` takes `path`, `prompt` and optional `session_id`; `POST /chat/stop` takes `session_id`. A `prompt` SHALL be non-empty after trimming and a `session_id` SHALL be 1 to 128 characters of `[A-Za-z0-9_-]` and start with a letter or digit, so it can never be read as an option.

The `path` SHALL be absolute and the server SHALL resolve it (symlinks and `..`), as far as it exists and then by name. A result outside the chat root SHALL be 403 whether or not the path exists. Inside the root, a path that is missing or not a directory SHALL be 400. The root SHALL be `TEAM_WATCH_CHAT_ROOT` if set and non-empty, else `chat.root` in `$TEAM_CONFIG_DIR/config.json`, else `$HOME/Github`; it SHALL be absolute and an existing directory, and is canonicalised once at start.

#### Scenario: Flag off
- **WHEN** a `POST` to `/chat` carries a valid Origin, token and body but the server was started without `--chat`
- **THEN** the response is 405 with `Allow: GET`, and `/` carries no token

#### Scenario: Windows
- **WHEN** `--chat` is given on Windows
- **THEN** team-watch exits 2 with a message on stderr and starts no server

#### Scenario: Token reaches only the page
- **WHEN** a server runs with `--chat`
- **THEN** `GET /` holds a 64-hex-digit token, a second launch holds a different one, and `/model`, `/events` and the assets hold none

#### Scenario: Foreign origin
- **WHEN** a request carries a missing, repeated, foreign, `null`, `https` or wrong-port `Origin`
- **THEN** the response is 403 with the security headers and nothing runs

#### Scenario: Bad token
- **WHEN** the token header is missing, repeated, wrong or a prefix of the right one
- **THEN** the response is 403

#### Scenario: Not JSON
- **WHEN** `Content-Type` is missing, repeated, a plain-text type, a form type or `application/json` with another charset
- **THEN** the response is 415

#### Scenario: Body size
- **WHEN** `Content-Length` is missing or 0, then 65537
- **THEN** the answers are 400 and 413, and with 65537 the server reads no body; a valid body of exactly 65536 bytes is accepted

#### Scenario: Bad body
- **WHEN** the body is not JSON, not an object, lacks a field, has an unknown field, a wrong type, an empty prompt or a bad `session_id`
- **THEN** the response is 400

#### Scenario: Path outside the root
- **WHEN** `path` is outside the root, escapes it with `..`, or is a symlink inside the root that points outside it, and whether or not it exists
- **THEN** the response is 403

#### Scenario: Path that is not a directory
- **WHEN** `path` is relative, or inside the root and missing or a file
- **THEN** the response is 400

#### Scenario: Root selection
- **WHEN** `TEAM_WATCH_CHAT_ROOT`, `chat.root` and `$HOME` are all available
- **THEN** the environment variable wins, then `chat.root`, then `$HOME/Github`; a relative or missing root exits 2

#### Scenario: Root variable without HOME
- **WHEN** `TEAM_WATCH_CHAT_ROOT` is set and `HOME`, `TEAM_CONFIG_DIR` and `XDG_CONFIG_HOME` are not
- **THEN** `--chat` starts

### Requirement: Chat turns
`POST /chat` that passes every check SHALL start one turn: the program `claude` with the arguments `-p --output-format stream-json --verbose --permission-prompts none`, plus `--resume <session_id>` when the request has a `session_id`, started directly and never through a shell, with the prompt on its standard input and its working directory the canonical path the check returned (the raw path is never resolved again). A bypass permission mode and `--dangerously-skip-permissions` SHALL never be passed. The answer is 200 with `{"turn": "<id>", "session_id": <string or null>}`. At most 2 turns SHALL run at once and a third SHALL get 429; a `session_id` that already has a running turn SHALL get 409. If the child cannot start the answer is 500.

Each child SHALL lead its own process group. `POST /chat/stop` for a running turn's session id (the one resumed, or the one the CLI reported) SHALL answer 200 and end the whole group: SIGTERM, a 2 s grace, then SIGKILL; any other session id is 404. On SIGINT or SIGTERM team-watch SHALL end every live group, refuse any `POST /chat` that arrives from then on with 503 and start no child, and exit with 128 plus the signal; on Linux a child SHALL also get SIGKILL if team-watch dies outright.

#### Scenario: Argv, stdin and working directory
- **WHEN** a valid start names a directory inside the root
- **THEN** the fake `claude` sees exactly the arguments above, the prompt on stdin and that directory as its working directory, and no bypass flag

#### Scenario: Resume
- **WHEN** the request has `session_id` `sess-abc`
- **THEN** `claude` gets `--resume sess-abc` as two arguments

#### Scenario: Third turn
- **WHEN** two turns run and a third valid start arrives
- **THEN** the answer is 429 and no process starts; when a turn ends a new start is accepted

#### Scenario: Stop
- **WHEN** a turn's child has started a process of its own and `POST /chat/stop` names its session
- **THEN** both are gone, and a child that ignores SIGTERM is killed after 2 s

#### Scenario: Signal
- **WHEN** team-watch gets SIGTERM or SIGINT with a turn running
- **THEN** the turn's group is gone and team-watch exits 143 or 130

#### Scenario: Shutdown closes admission
- **WHEN** every turn has been stopped for shutdown and a valid `POST /chat` arrives before the process exits
- **THEN** the answer is 503 and no process starts

#### Scenario: Slot freed before exit
- **WHEN** the `exit` event of a turn is on `/events`
- **THEN** that turn no longer counts toward the limit of 2, so a start made on seeing it is accepted

### Requirement: Chat events
Every line of the child's output SHALL become zero or more chat events: `session` (the CLI's init session id), `text`, `tool_use`, `tool_result`, `result`, `error` and, once the child has ended, `exit` with its code or signal and the tail of its standard error. A line that is not JSON or has the wrong shape SHALL be one `error` event, never a panic or a dropped turn. They SHALL go out on `/events` as `event: chat` with the `id:` field set to their own sequence number, starting at 1, and SHALL NOT change the board generation or cause the board model to be serialised. The server SHALL keep the last 2000 events or 4 MiB, whichever is hit first and never fewer than the newest event, in memory, and a client that connects with `Last-Event-ID` or `?since=` (the header wins) SHALL be sent the events after it first; with neither, or one past the newest, every event kept. Nothing SHALL be written to disk.

#### Scenario: Recorded stream
- **WHEN** a turn's child prints a recorded `stream-json` session
- **THEN** `/events` carries `session`, `text`, `tool_use`, `tool_result`, `text`, `result` and `exit` in order with ids 1 to 7

#### Scenario: Malformed output
- **WHEN** the child prints text that is not JSON between valid lines
- **THEN** each bad line is an `error` event and the valid lines still arrive

#### Scenario: Board untouched
- **WHEN** a turn runs with an `/events` stream open
- **THEN** the board generation does not move and no `model` event follows the first

#### Scenario: Reconnect
- **WHEN** a client reconnects with `Last-Event-ID: 5` after 7 events
- **THEN** it is sent events 6 and 7

#### Scenario: Token not in the stream
- **WHEN** a turn has run and `/events` is read
- **THEN** the launch token is not in it

### Requirement: Chat directory list
With `--chat`, `GET /chat/dirs` SHALL answer, after the Host check (421) and a single `X-Team-Watch-Token` equal to the launch token (else 403), 200 with `{"root": "<canonical chat root>", "dirs": [<names>], "truncated": <bool>}`: the names of the root's immediate subdirectories (symlinks to directories included), without names that start with `.` or that are not UTF-8, sorted, at most 500. When the root cannot be read it SHALL answer 500 with a message that names the root. It SHALL list nothing below the root and take no path. Without `--chat` the path SHALL be 404.

#### Scenario: Listing
- **WHEN** the root holds the directories `app` and `web`, a file `notes.txt` and a directory `.cache`
- **THEN** `dirs` is `["app", "web"]` and `truncated` is false

#### Scenario: Token required
- **WHEN** the token header is missing, repeated or wrong
- **THEN** the response is 403 and lists nothing

#### Scenario: Flag off
- **WHEN** `GET /chat/dirs`, `/chat.js` or `/chat.css` is requested on a server started without `--chat`
- **THEN** the response is 404

### Requirement: Chat panel
On a server started with `--chat` the page SHALL load `/chat.css` and `/chat.js` and show a `Chat` button in the footer that opens one chat pane between the board and the footer; without `--chat` the page SHALL be unchanged and load neither file. The pane SHALL hold a directory picker filled from `GET /chat/dirs` the first time the pane opens, a prompt box where Enter sends and Shift+Enter adds a line, a Send button and a Stop button, and a log. Each send SHALL be one `POST /chat` with the chosen directory and the token from the page's `<meta name="team-watch-chat">`; the pane SHALL remember the `session_id` from the `session` event of its turns and send it with the next message, and Stop SHALL send it to `POST /chat/stop`. While a turn runs Send SHALL be off, the pane SHALL say a turn is running, and an `exit` event SHALL end that state.

The pane SHALL render `text` as the assistant's message, a `tool_use` as its name and a one-line summary of its input that expands to the whole input, a `tool_result` collapsed and cut to 2000 characters with the cut said, `error` and `result` errors as errors, and `exit` with its code or signal and the standard error tail. Every string from Claude, and every error text of a failed request, SHALL be put in the page with `textContent`, never `innerHTML` or any other parser. The log SHALL stay at the bottom as events arrive unless the user has scrolled up, and SHALL jump to the bottom when the user sends. The pane SHALL take chat events from the page's one `/events` stream, SHALL show only the events of turns it started (never another tab's turns or the replayed ring of earlier turns), SHALL show an event once however often the stream replays it, and SHALL NOT make the board, its keys or its selection behave differently: keys pressed with focus inside the pane SHALL not reach the board's shortcuts. At 390 px the open pane SHALL fit the width with no sideways scroll and leave the board and footer reachable.

#### Scenario: Flag off
- **WHEN** the page is served without `--chat`
- **THEN** it has no Chat button and no request is made for `/chat.js` or `/chat.css`

#### Scenario: A turn end to end
- **WHEN** the owner picks a directory, types a prompt and presses Enter, with a fake `claude` that prints a recorded session
- **THEN** the log shows the owner's message, the assistant text, a tool call and its result, the final text and the exit, in that order, and the session id is kept for the next message

#### Scenario: Text, never markup
- **WHEN** Claude's text, tool name, tool input or tool result holds `<img src=x onerror=...>` or `<script>`
- **THEN** the log shows those characters as text and the page has no new element of that kind and runs no script

#### Scenario: Stop
- **WHEN** a turn is running and the owner presses Stop
- **THEN** one `POST /chat/stop` carries the turn's session id, the turn ends with an `exit` event and Send is on again

#### Scenario: Shift+Enter
- **WHEN** the owner presses Shift+Enter in the prompt box
- **THEN** a new line is added and nothing is sent

#### Scenario: Scroll pinned
- **WHEN** events arrive while the log is at the bottom, and then while the user has scrolled up
- **THEN** the log follows the first and stays where it is for the second

#### Scenario: Reconnect without duplicates
- **WHEN** the event stream drops and reconnects and the server replays events the pane has shown
- **THEN** each event is in the log once

#### Scenario: Another pane's turn
- **WHEN** a turn is started from another tab, or already ran before this page loaded
- **THEN** this pane's log shows none of its events and its next send does not resume its session

#### Scenario: Keys stay in the pane
- **WHEN** focus is on the chat log or a chat button and an arrow key, `?`, `o`, `/` or Esc is pressed with a board job selected
- **THEN** the board selection, filter and help are unchanged, and Esc closes only the pane

#### Scenario: Phone width
- **WHEN** the pane is open at 390 px
- **THEN** it has no sideways scroll, and the footer and the board can still be reached

### Requirement: CI diff coverage
CI SHALL fail a pull request when fewer than 90% of its changed executable lines of Rust and of `assets/app.js` outside tests and fixtures are covered by tests. The Rust lines come from the unit and integration tests, the `assets/app.js` lines from the page tests running in the browser.

#### Scenario: Untested page script branch
- **WHEN** a pull request adds executable lines to `assets/app.js` that no page test runs and they are under 90% of the changed executable lines
- **THEN** the `diff-coverage` job fails

#### Scenario: New branch with no test
- **WHEN** a pull request adds executable lines in `src/` that no test runs and they are under 90% of the changed executable lines
- **THEN** the `diff-coverage` job fails

#### Scenario: Workflow drifts
- **WHEN** the `diff-coverage` job is not enforcing, uses a threshold other than 90, is not pinned to a full commit SHA that matches its `ref`, or does not run on a hosted runner
- **THEN** `tests/workflows.rs` fails

### Requirement: Captain sprites animate on the compositor
Every running animation in the captains strip SHALL animate only `transform` or `opacity`, so an idle page does not recalculate style on every frame. A sprite SHALL keep stepping through its state's frames at the same timing: idle 2.4 s, working 0.6 s, blocked 0.5 s, done 1.2 s per loop, and SHALL stay paused while the connection is disconnected.

#### Scenario: Sprite animation properties
- **WHEN** the captains strip is shown
- **THEN** every running animation under it has keyframes of `transform` or `opacity` only

#### Scenario: Frame timing per state
- **WHEN** a sprite is in a state with N frames
- **THEN** it shows each of its N frames in order, one per Nth of the state's loop time, and loops back to the first

### Requirement: Compressed default sprite sheet
The generator that writes the built-in sprite sheet SHALL compress its pixel data with deflate, and the checked-in `assets/sprites/sheet.png` SHALL be at most 4,096 bytes and SHALL equal the generator's output byte for byte.

#### Scenario: The checked-in sheet is compressed and exact
- **WHEN** the sheet's zlib stream is inflated by an independent decoder
- **THEN** it yields exactly the drawn scanlines and its Adler-32 matches
- **AND** the file is at most 4,096 bytes

### Requirement: Chat access cookie
With `--chat`, team-watch SHALL generate at start two independent values of 256 bits from the operating system's random source: a link token and a session value. It SHALL print the URL `http://127.0.0.1:<port>/?chat=<link token>` and SHALL put neither value in any response body, in `/model`, in `/events` or in an asset. When a browser opener is to run, team-watch SHALL NOT pass it the link token or the URL, in any argument or environment variable; it SHALL pass the absolute path of an HTML file as the opener's one URL argument instead, as the requirement "Chat opener page" says. `GET /?chat=<value>` after the Host check SHALL, when the value equals the link token (compared in constant time) and the link has not been used, mark it used and answer 302 to `/` with `Set-Cookie: team_watch_chat_<tag>=<session value>; HttpOnly; SameSite=Strict; Path=/` (`<tag>` the first 8 characters of the session value, so two instances do not share a name); any other value, or a second use, SHALL be 403 with no cookie. `POST /chat`, `POST /chat/stop`, `GET /chat/dirs` and `GET /chat/turns` SHALL, after their Host (and for POST, method and Origin) checks, answer 401 unless the request has exactly one cookie named `team_watch_chat_<tag>` equal to the session value. A chat frame SHALL be sent on `/events` only to a request that has that cookie. The `X-Team-Watch-Token` header is no longer read. This requirement SHALL replace sec-1's "Chat access cookie", of which it keeps every clause except "and pass to the browser opener".

#### Scenario: Page holds no secret
- **WHEN** `GET /` is read by a client with no cookie on a server started with `--chat`
- **THEN** the body holds neither the link token nor the session value, and the printed URL holds the link token

#### Scenario: Link works once
- **WHEN** the printed link is requested twice
- **THEN** the first answer is 302 to `/` with an `HttpOnly; SameSite=Strict` cookie and the second is 403 with no `Set-Cookie`

#### Scenario: No cookie
- **WHEN** a client with a correct Host and Origin but no cookie sends `POST /chat`, `POST /chat/stop`, `GET /chat/dirs` or `GET /chat/turns`, or reads `/events` while a turn runs
- **THEN** the first four answers are 401 and nothing starts, and the stream carries board events and no chat frame

#### Scenario: Wrong cookie
- **WHEN** the cookie is wrong, a prefix of the right one, or repeated
- **THEN** the answer is 401

#### Scenario: The opener never sees the link
- **WHEN** team-watch is started with `--chat` and a `BROWSER` that records its arguments and process list entry
- **THEN** no argument it received, and no `/proc/<pid>/cmdline` of it or of team-watch, holds the link token

### Requirement: Chat turn control
`POST /chat/stop` SHALL take exactly one of `turn` (`t` and 1 to 20 digits) and `session_id` (else 400) and end the running turn that has that turn id, or that session id, with the TERM, 2 s, KILL of feat-39; any other value SHALL be 404. This SHALL replace feat-39's "Chat turns" clause that `POST /chat/stop` takes `session_id` only, and the panel's Stop SHALL send the turn id. `GET /chat/turns` SHALL answer 200 with `{"turns": [{"turn", "session_id", "path"}]}` for the turns that are running. A turn that runs longer than `TEAM_WATCH_CHAT_TURN_TIMEOUT` seconds (a whole number from 1 to 31536000, default 1800, an empty value counts as unset; anything else exits 2 at start) SHALL be ended the same way, with an `error` event that names the timeout before its `exit` event.

#### Scenario: Stop before the session event
- **WHEN** a turn has started and its child has printed nothing
- **THEN** `POST /chat/stop` with its turn id answers 200 and the turn ends with an `exit` event

#### Scenario: Live turns after a reload
- **WHEN** a turn runs and `GET /chat/turns` is read with the cookie
- **THEN** the answer lists it with its turn id and path, and a finished turn is not listed

#### Scenario: Timeout
- **WHEN** a turn outlives the timeout
- **THEN** its whole process group is gone, an `error` event names the timeout and an `exit` event follows

### Requirement: Chat turn slot
A turn SHALL stop counting toward the limit of 2, and its session SHALL stop being resumable-busy, as soon as its child has been reaped and its group killed. It SHALL then wait at most 2 s in all for its output readers and its stdin writer; a reader still open after that SHALL be reported in an `error` event and left behind. The `exit` event SHALL be published, with the standard error read so far, before shutdown treats the turn as gone. This SHALL replace the part of feat-39's "Chat turns" that frees the slot after the readers end; its scenario "Slot freed before exit" still holds.

#### Scenario: Background holder
- **WHEN** the child starts a process of its own, in another process group, that keeps its standard output open and then exits
- **THEN** the `exit` event arrives within 5 s of the child's exit, an `error` event names the open pipe, and a new start is accepted

### Requirement: Chat shutdown
This SHALL extend feat-39's signal clause (SIGINT and SIGTERM). SIGHUP and SIGQUIT SHALL end every live turn, refuse later starts and exit with 128 plus the signal, like SIGINT and SIGTERM. A SIGHUP or SIGQUIT that team-watch inherited as ignored SHALL stay ignored. A second such signal while the turns end SHALL exit at once. The normal end of the server SHALL end every live turn. With `--chat`, team-watch SHALL exit 2 at start when `claude` is not found on `PATH`.

#### Scenario: Hangup
- **WHEN** team-watch gets SIGHUP or SIGQUIT with a turn running
- **THEN** the turn's group is gone and team-watch exits 129 or 131

#### Scenario: Normal end
- **WHEN** the server is stopped with a turn running
- **THEN** the turn's group is gone before the stop returns

#### Scenario: No claude
- **WHEN** `--chat` is given and `PATH` holds no `claude`
- **THEN** team-watch exits 2 naming `claude` and starts no server

### Requirement: Chat directory list roots
This SHALL extend feat-39's "Chat directory list" (its symlink and error clauses). `GET /chat/dirs` SHALL leave out an entry whose resolved path is not inside the chat root, and SHALL answer 500 naming the entry when it cannot be examined.

#### Scenario: Symlink out of the root
- **WHEN** the root holds a symlink to a directory outside it and a symlink to a directory inside it
- **THEN** only the second is listed

### Requirement: Chat page coverage gate
The page-test coverage SHALL include `assets/chat.js` beside `assets/app.js` in the merged report the diff-coverage gate reads, and the `diff-coverage` job SHALL run, and so fail, on a pull request when the job that produces its input has failed.

#### Scenario: chat.js in the report
- **WHEN** the page tests run with coverage on
- **THEN** the lcov holds a record for `assets/chat.js` and one for `assets/app.js`

### Requirement: Chat opener page
With `--chat`, when a browser opener is to run, team-watch SHALL write, before it starts the opener, a directory named `team-watch-<64 lower-case hex digits from the operating system's random source>` created with mode 0700 and in it a file `open.html` created with mode 0600, both with those modes from the start and never widened. The directory SHALL be under `$XDG_RUNTIME_DIR` when that is set to an absolute path, else under the temp directory (`$TMPDIR`, else `/tmp`). The file SHALL be an HTML document whose only active content is `<meta http-equiv="refresh" content="0;url=<link URL>">`, with no script. The opener's arguments SHALL be what they are without `--chat` with the absolute path of that file where the URL was. The terminal line `chat link (works once): <link URL>` SHALL still be printed. The directory and file SHALL be removed when team-watch exits normally and when it exits on SIGINT, SIGTERM, SIGHUP or SIGQUIT; the handler for those signals SHALL be installed, and the removal arranged, before the directory is made. A removal that fails SHALL be reported on one line on standard error naming the directory and not the link. When the directory or file cannot be made, team-watch SHALL print one line on standard error naming the failure, SHALL run no opener, SHALL NOT pass the link in any form to one, and SHALL keep serving. Without `--chat`, and with `--chat` when no opener is to run (`--no-open`, or SSH with no `DISPLAY` and no `BROWSER`), no file SHALL be written and the opener's arguments SHALL be unchanged.

#### Scenario: Opener argument
- **WHEN** team-watch starts with `--chat` and `BROWSER` names a program
- **THEN** the program's one argument is the absolute path of a file named `open.html` with mode 0600 in a directory with mode 0700, and the file's body redirects to the printed link

#### Scenario: Removed at exit
- **WHEN** team-watch is stopped by SIGTERM, or returns from `main`
- **THEN** the directory and the file no longer exist

#### Scenario: Removal fails
- **WHEN** the directory cannot be removed at exit
- **THEN** one line on standard error names the directory and does not hold the link

#### Scenario: Plain launch unchanged
- **WHEN** team-watch starts without `--chat`
- **THEN** the opener receives the URL as before and no file is written

#### Scenario: Page cannot be written
- **WHEN** the directory cannot be made
- **THEN** stderr names the failure, no opener runs, the link line is printed and the server answers

### Requirement: Open PRs
The model SHALL carry a top-level `prs` object with `state`, `error`, `drafts` and `jobs`: one job for every open, non-draft PR in an in-scope repo, taken from the existing `open_prs` search with no further GitHub call. Each job SHALL carry `repo`, `number`, `title`, `url`, `created`, `ci`, `reviewed` (the `REVIEWED` label is present), `needs_human` (the `needs-human` label is present) and `wait`: `ready` (checks passed and REVIEWED), `review` (checks passed, not REVIEWED), `red` (checks failed), `running` (checks pending) or `none` (no checks or an unknown state). Jobs SHALL be sorted ready, review, red, running, none, oldest first within a group. Draft PRs SHALL be left out and counted in `drafts`; PRs of repos outside the scope SHALL be left out. When GitHub or the scope fails, `state` SHALL be `unknown` with the reason, and after a good fetch the jobs the last good data held SHALL stay, each with `stale_since`, `ci` `unknown`, `reviewed` null and `wait` `none`.

The page SHALL draw an `Open PRs <n>` block, with `· <k> ready` when any PR is ready. On a viewport under 600 px wide it SHALL sit directly after Needs you and above the captains strip when Needs you is drawn first (feat-36), and otherwise be the first block of the board, above the captains strip, with Needs you staying in the flow line; from 600 px it SHALL be the first block of the overview panel, above Up next. Each row SHALL show the repo dot, `#<n> <short repo>`, the title on one line with an ellipsis (the full title as its `title`), the wait word (`Ready to merge`, `Green, not reviewed`, `CI failed`, `CI running`, `No checks`) and the age of the PR, and SHALL link to the PR only through the page's GitHub link check, opening in a new tab with `rel="noopener noreferrer"`. Rows SHALL be at least 44 px tall at 390 px. Every string SHALL be set as text. With no PR it SHALL read `No open PRs`; with `state` unknown it SHALL show `?` and say the reason is at the top, where the page shows each failed source's reason once, never an empty list. The block SHALL use no new colour.

#### Scenario: Each wait group
- **WHEN** the board holds open PRs that are green and REVIEWED, green and not REVIEWED, red, pending and without checks
- **THEN** `prs.jobs` lists them as `ready`, `review`, `red`, `running` and `none` in that order

#### Scenario: Oldest first
- **WHEN** two PRs share a wait group
- **THEN** the one created earlier comes first

#### Scenario: Drafts and other scopes
- **WHEN** an open PR is a draft, or belongs to a repo outside the scope
- **THEN** it is not in `prs.jobs`, and a draft in scope adds one to `prs.drafts`

#### Scenario: No extra call
- **WHEN** the board is fetched
- **THEN** it is the same single `gh api graphql` call per owner, with the `open_prs` search also asking for `title` and `createdAt`

#### Scenario: Board answer without a title
- **WHEN** an open PR in the answer has no `title`
- **THEN** the fetch is an error and the stations show `?` with that reason

#### Scenario: GitHub fails
- **WHEN** an owner's board fetched at 20:58 held an open PR and the next refresh failed
- **THEN** `prs.state` is `unknown` with the reason, the PR stays with `stale_since` 20:58, and the page shows `?`, says the reason is at the top, and shows the PR marked stale

#### Scenario: Phone placement
- **WHEN** the page is 390 px wide and Needs you holds a job
- **THEN** Open PRs is directly below Needs you and above the captains strip

#### Scenario: Phone placement with nothing waiting
- **WHEN** the page is 390 px wide and Needs you holds no job
- **THEN** Open PRs is above the captains strip and Needs you stays in the flow line

#### Scenario: Desktop placement
- **WHEN** the page is 1280 px wide and nothing is selected
- **THEN** the overview panel shows Open PRs above Up next

#### Scenario: Title is text
- **WHEN** a PR title contains `<b>x</b>`
- **THEN** the row shows that text and the page holds no `b` element from it

#### Scenario: Unsafe link
- **WHEN** a PR url is not a `https://github.com/<owner>/<repo>/pull/<n>` address
- **THEN** its row is not a link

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

### Requirement: Sheet height on a short screen
On a viewport under 960 px wide and 500 px tall or less, the detail sheet SHALL take 60 vh instead of 70 vh, so a whole Needs you row stays visible above it.

#### Scenario: A landscape phone
- **WHEN** the page is 844 x 390 and a Needs you job is selected
- **THEN** the whole row of that job is above the sheet

### Requirement: Waiting fact
The detail panel of a Needs you job SHALL show a `Waiting` fact with the same text as its row, without `ago`. Jobs at other stations SHALL NOT show it.

#### Scenario: Opening a Needs you job
- **WHEN** the owner selects a Needs you job that ended 28 minutes ago, or 78 hours ago
- **THEN** the panel lists `Waiting` with `28m`, or `3d`

### Requirement: A missing command says why
When a command is not found on PATH, the reason of each source that needs it SHALL say so. For a program named `team-*` the reason SHALL also say the do-no-work team is not installed on this machine. Any other spawn failure SHALL keep its `could not start` reason.

#### Scenario: A team command is missing
- **WHEN** a `team-*` program is not on PATH
- **THEN** the reason is `<program> is not on PATH, so the do-no-work team is not installed on this machine`

#### Scenario: Another command is missing
- **WHEN** a program not named `team-*`, such as `gh`, is not on PATH
- **THEN** the reason is `<program> is not on PATH`

#### Scenario: Spawning fails for another reason
- **WHEN** spawning fails with an error other than not found
- **THEN** the reason is `<program> could not start: <os error>`

#### Scenario: No team commands at all
- **WHEN** the PATH holds none of the team commands
- **THEN** the team-status, scope and schedule sources are each `?` with the team-not-installed reason
- **AND** the page layout and styling are unchanged

### Requirement: Change ID numbering
A change ID's N SHALL be the highest existing N for that type across `CHANGELOG.md`, `changelog.d/` and open branches, plus 1, and a gap SHALL NOT be reused.

#### Scenario: Fragment line is a list item or leads with an ID label
- **WHEN** a fragment line starts with `- `, `* `, `+ `, a numbered marker, its own ID, or another ID followed by punctuation or nothing
- **THEN** `tests/layout.rs` fails

### Requirement: Ages in days
Every `ago` age on the page (Open PRs, stuck since, stale since, the `GitHub` age in the top bar) SHALL read `<n>d ago` when it is 24 hours or more, `n` rounded down, and stay `<n>s ago`, `<n>m ago` or `<n>h ago` under 24 hours. An engineer's run elapsed time SHALL read `<n>d <n>h` when it is 24 hours or more and stay as it is under 24 hours. An age whose time does not parse SHALL read `?`, never `NaN`. An age whose time is ahead of the page clock SHALL read `0s`.

#### Scenario: An old PR
- **WHEN** an Open PRs row's PR was created 98 hours ago, and another 5 hours ago
- **THEN** the ages read `4d ago` and `5h ago`

#### Scenario: A long run
- **WHEN** an engineer's run has lasted 78 hours and 20 minutes
- **THEN** its elapsed time reads `3d 6h`

### Requirement: Chat pane behaviours are pinned by page tests
The chat pane's exit error tail, its filter on other panes' turns, the disabled states of Stop, focus on close, the reset of tool names between turns and the Content-Type rule SHALL each have a page test that fails when that behaviour is removed.

#### Scenario: Tool names between turns
- **WHEN** a tool result names a tool call from an earlier, finished turn
- **THEN** the result is shown as `tool result`, not under the earlier tool's name

#### Scenario: Content-Type
- **WHEN** the pane sends a request with no body
- **THEN** it sends no Content-Type

#### Scenario: Exit with an error tail
- **WHEN** a turn exits with text on standard error
- **THEN** the exit line shows that text, and an exit with none shows no empty block

#### Scenario: Another pane's turn while a start is pending
- **WHEN** another pane's turn streams while this pane's start request has not been answered
- **THEN** none of that turn is shown in this pane

#### Scenario: Stop while nothing can be stopped
- **WHEN** a start request is pending, or a stop request is in flight
- **THEN** Stop is disabled

#### Scenario: Closing the pane
- **WHEN** the pane is closed with its button or with Escape
- **THEN** focus returns to the Chat button

### Requirement: A finished run is not stuck
A running record whose process is gone and whose `exit_code` is 0 SHALL give its job `finished` (with `since`, the record's `exited` time or null) and no `stuck`; this replaces the `process_gone` sentence of feat-2's stuck requirement for that case. A gone process whose `exit_code` is not 0, or is absent or null (an older `team-status`, or a process that vanished), SHALL stay `stuck` `process_gone`. `header.stuck` SHALL NOT count a finished job. The engineer card SHALL read `finished, waiting for the next tick` with no Stuck tag, and the detail panel's Step row SHALL say the same.

#### Scenario: Normal end
- **WHEN** a running record has `alive` false and `exit_code` 0
- **THEN** its job has `finished`, no `stuck`, and `header.stuck` is 0
- **AND** its card reads `finished, waiting for the next tick`

#### Scenario: Crash
- **WHEN** a running record has `alive` false and `exit_code` 137
- **THEN** its job is stuck `process_gone`

#### Scenario: Older team-status
- **WHEN** a running record has `alive` false and no `exit_code`
- **THEN** its job is stuck `process_gone`

### Requirement: A blocked job stays in Needs you until resolved
A record with status `blocked` SHALL place its job in Needs you with cause `blocked` on any day, whatever its `ended` time or whether it has one, until the issue is closed (shown by the closed search, which covers issues closed since yesterday, UTC), the issue carries `ready` without a blocking label (rule 3, intake), or a newer run replaces the record; this SHALL replace the `ended today` condition of rule 6 in feat-1's station rules for `blocked` records. A record with status `failed` SHALL stay in Needs you only on the day it ended and while its issue is not closed. `today.failed` SHALL keep counting only records that ended today. Without good GitHub data for the owner the record SHALL NOT be placed, as before. A blocked record whose issue was closed before the closed search's window stays until the record goes.

#### Scenario: Blocked yesterday
- **WHEN** a record is `blocked`, ended yesterday, and its open issue has no labels
- **THEN** its job is in Needs you with cause `blocked` and `today.failed` does not count it

#### Scenario: Blocked, issue closed
- **WHEN** a `blocked` record's issue is in the closed search
- **THEN** it is not in Needs you

#### Scenario: Blocked, then relabelled ready
- **WHEN** a `blocked` record's issue now carries `ready`
- **THEN** its job is at intake and not in Needs you

#### Scenario: Failed yesterday
- **WHEN** a record is `failed` and ended yesterday
- **THEN** it is not in Needs you

#### Scenario: GitHub down
- **WHEN** a `blocked` record ended days ago and the owner's board failed
- **THEN** it is not in Needs you

#### Scenario: Closed out of sight
- **WHEN** a `blocked` record's issue was closed before the closed search's window and the record is still there
- **THEN** it stays in Needs you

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

