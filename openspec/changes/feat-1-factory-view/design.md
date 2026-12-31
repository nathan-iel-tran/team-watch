## Context
do-no-work's team has no live picture. `team-status` lists run records; GitHub holds the labels and PRs; the scheduler holds the next tick. team-watch joins them into one model and draws it as the flow line the owner picked (direction B, `design/refs/flow-line.html`). It must stay a viewer: it reads, it never acts.

## Goals / Non-Goals
Goals: the canvas's direction B, live, with real data; started from any terminal; honest state (unknown is `?`, never a guess); bounded GitHub calls; works at phone width; testable without a browser.

Non-goals: writes, `claude` runs, log reading, remote access, the phase 2 step line, a terminal renderer, a desktop wrapper.

## Decisions

### One Rust binary, a local page
The owner wants the canvas look and wants to start it from any terminal. Only a browser can draw that look, so the binary serves a page on `127.0.0.1` and opens the browser. Rust was the owner's pick. The page is plain HTML, CSS and JavaScript with no build step and no framework, embedded in the binary with `include_str!`, so `cargo install` is the whole install and the page cannot drift from the binary.

Crates, pinned in `Cargo.lock`: no HTTP crate (the server is a small GET-only HTTP/1.1 implementation over `std::net::TcpListener`, see "Process shape"), no async runtime, `serde`, `serde_json`, `sha2` and `base64` (the snapshot's CSP hashes), `clap` (derive), `jiff` (time zones, RFC 3339), `wait-timeout` (command timeouts). Dev: `insta` (JSON snapshots). Fonts (Inter, IBM Plex Mono) ship as `woff2` files in `assets/` under the SIL Open Font License, embedded and served by the binary, so the page needs no network.

### Process shape
- Main thread: parse flags, bind `127.0.0.1:<port>` (default 7341; in use: exit 1 naming the port and `--port`, before any collector runs), start collectors and the server, print `team-watch on http://127.0.0.1:<port>` and, under SSH, `ssh -L <port>:127.0.0.1:<port> <host>`, open the browser unless `--no-open` or no display (`SSH_CONNECTION` set and no `DISPLAY` / `BROWSER`), then serve.
- Serving: one accept thread; each connection gets its own thread, so a slow, stuck or hostile client can hold only its own thread. At most 64 connections are open at once (a 65th gets 503 and is closed) and at most 4 of them are `/events` streams (a fifth gets 503). A slow or stuck stream never blocks `/model`, the page or shutdown.
- No HTTP crate. `tiny_http` 0.12 was built on first and replaced: it reads a request's body size from the client and allocates it when it drops the request (one `Content-Length` of 2^62 aborts the process, a slightly smaller one kills a worker for good), has no read or write timeouts so clients that never read or never finish a request pin its fixed pool, leaks a thread and two descriptors for every `HTTP/2.0` request line, offers no handle to close a stalled stream's socket, and answers its own 400 and 417 without the security headers. The replacement has the limits below and one function that writes every response, so no response can lack the security headers.
- Server limits: request head at most 8 KiB including its blank line, however its bytes arrive (request target 2 KiB, 64 header lines; a longer head is 400), and received within 10 s in total, or the connection is closed (408 once any bytes arrived, silently when none did); no request body is ever read; a client must take each response, or each event, within 10 s in total, which only bites once its and the server's socket buffers are full, or the connection is closed; every response is `Connection: close` and the socket is shut down after it, after discarding at most 64 KiB of unread input for at most 100 ms so the client sees the answer and not a reset (Windows drops the answer on a reset); the 503 for too many connections is sent from a short-lived thread, at most 16 at once; beyond that it is written on the accept thread within 1 s and without the lingering discard, so that client may see a reset instead of the answer. A stream that ends, stalls or fails has its socket shut down, so the browser sees the error and `EventSource` reconnects.
- Strict parsing, everything else is 400 and the connection is closed: the request line is `METHOD SP /target SP HTTP/1.1` (or `HTTP/1.0`) with a token method (any method other than `GET` is 405, whatever its case) and an origin-form target (no absolute URL, no `*`, no `#`), header lines are `name: value` with a token name, no space before the colon, no folded line, no bare `LF` or `CR`, no control or non-ASCII byte; `Transfer-Encoding` is refused, `Content-Length` must be a single run of digits, and a `GET` that announces a body is refused. A missing, repeated or foreign `Host` is not malformed: it is 421, checked before the method (405) and the route (404). Bytes after the head are ignored.
- Three collector threads write into one shared `Arc<RwLock<Sources>>` and bump a generation counter:
  - local, every 5 s: `team-status --json`; the newest `$TEAM_STATE_DIR/librarian/*.json` and `$TEAM_STATE_DIR/miner/*.json` by file name; `config.json`.
  - github, every 60 s: `team-status --scope-json` and one `gh api graphql` per owner, all at the same time (perf-1).
  - schedule, every 60 s: `team-schedule next`.
- Each command runs with a timeout (10 s local, 30 s GitHub). Each source keeps its last good value, its fetch time and its last error.
- A closed tab frees its stream slot at the second write after it closes: the first write after the browser's FIN succeeds and draws the reset, so the second fails (writes come at each refresh, within 5 s while the local collector runs, else at the 15 s comment, so up to about 10 s, or 30 s with comments only). `BROWSER` is run as a program path with the URL as its one argument, the `ssh -L` host is the server address in `SSH_CONNECTION` when that parses as an IP address (`<host>` otherwise), and an opener that fails to start, exits non-zero or cannot be waited for is reported on one stderr line naming the program and why, with the exit status when it ran (never the URL), not fatal. On unix the opener runs in its own process group, so a Ctrl-C or a closed terminal aimed at team-watch does not kill a browser the opener started in the foreground. The opener is `open` on macOS, `xdg-open` elsewhere on unix and `rundll32 url.dll,FileProtocolHandler <url>` on Windows, unless `BROWSER` names one. A listener failure that is not transient stops the program with exit 1 and the reason; running out of descriptors is transient (the error is printed and accepting retries).
- `model::build(&Sources, now) -> Model` is a pure function. The server builds the model on request.

### HTTP surface (GET only)
| Route | Returns |
|---|---|
| `/` | the page (`index.html`) |
| `/app.js`, `/app.css`, `/icon.svg`, `/fonts/*.woff2` | embedded assets |
| `/model` | the current `Model` as JSON |
| `/events` | `text/event-stream`: one `model` event on connect and on every generation change, a comment every 15 s |

A stream carries an event or a comment at least every 15 s, so a longer silence on `/events` means a dead or stalled stream and the page must not show old data as live; the server also closes the socket when a stream ends or stalls. EventSource does not show comments, so the page works from `model` events only. With the local collector healthy they arrive every 5 s, and a hung collector stretches the gap to its 10 s timeout plus the 5 s cadence, so the page waits 30 s of silence, then fetches `/model` to say why (stream silent, or the server unreachable or erroring), shows the disconnected marker and a note with that reason, freezes its clocks, and opens a fresh `EventSource`. It retries every 3 s after a closed stream and after 30 s without a first event, and returns to live on the next `model` event.

Every response carries `Content-Security-Policy: default-src 'self'; style-src 'self'; script-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'`, `X-Content-Type-Options: nosniff` and `Cache-Control: no-store`. A request whose `Host` header is missing, repeated, or not `127.0.0.1:<port>` or `localhost:<port>` gets 421. Any other method gets 405 (`Allow: GET`), an unknown path 404 and a malformed request 400. No response ever carries an `Access-Control-*` header, so no other origin can read the model. The page sets styles through classes and the CSSOM only (no inline `style=` attributes), so `style-src 'self'` holds.

Untrusted text: issue titles, labels and reasons come from GitHub or from run records an engineer wrote while reading untrusted issue text. The page renders every such string with `textContent`, never `innerHTML`. A URL from the model is used as a link or opened only when it parses as `https://github.com/<owner>/<repo>/(issues|pull)/<n>`; anything else is shown as text and not linked. Links open with `rel="noopener noreferrer"`.

### Config and state
Reads `$TEAM_CONFIG_DIR/config.json` (default `${XDG_CONFIG_HOME:-$HOME/.config}/do-no-work/team`) for `owners`, `concurrency` (default 1) and `dispatch_every_minutes` (default 10) only, and `$TEAM_STATE_DIR` (default `${XDG_STATE_HOME:-$HOME/.local/state}/do-no-work/team`) only for `librarian/` and `miner/`. Opens every file read-only.

### Companion command output
Both are do-no-work commands (feat-171) and print exactly one JSON line on stdout; stderr is read only when the exit is not 0.
- `team-status --json`: an array of run records (`repo`, `issue`, `status`, `runs`, `questions`, `started`, `ended`, `pr`, `reason`, `alive`, `chief_log`); extra fields, including the log tail, are ignored and never kept. A record missing `repo`, `issue` or `status` is skipped and reported as a counted source warning with its reason; a `chief_log` that is not an array of objects counts as empty, as in `team-status`. Exit 1 with a parsable array on stdout (an unreadable record or run file) keeps the records and turns each stderr line into a warning; exit 1 with empty or unparsable stdout, or any other code, is a source error.
- `team-status --scope-json`: `{"topic","owners","repos","truncated","truncated_owners"}`. Exit 1 (search failed or `allow_topic` unset) and exit 2 (usage or config) are source errors carrying the stderr reason. A truncated owner search is exit 0 with `truncated` true and the lower-case owner in `truncated_owners`, and that owner's repos are absent from `repos`; the scope is therefore incomplete and `header.truncated` is set. It has its own 20 s deadline, inside the 30 s GitHub timeout.
- `team-schedule next`: `{"scheduler","dispatch","librarian","miner","unknown"}`. Times are ISO-8601 UTC. A null time always has its reason under `unknown.<key>` (on launchd `dispatch` is null; `miner` is always null) and the model carries that reason, shown as `?` plus the reason. A null time with no reason is a source error. Exit 1 (no timer installed) is a source error with the stderr reason. stderr on exit 0 is ignored.

### GitHub board query
One `gh api graphql` per owner with three aliased searches, `first: 100` each:
- `issues`: `user:<o> is:issue is:open label:ready,claimed:eng,question,needs-human` (comma is OR), with `number`, `title`, `url`, `repository { nameWithOwner }`, `labels`.
- `open_prs`: `user:<o> is:pr is:open`, with `url`, `labels`, `isDraft` and the last commit's `statusCheckRollup { state }`.
- `merged`: `user:<o> is:pr is:merged merged:>=<yesterday, UTC>`, with `url`, `mergedAt`. GitHub reads the date in UTC; the model keeps only PRs whose `mergedAt` is at or after local midnight, so a host east of UTC does not miss the morning's merges.
A search that returns 100 nodes is flagged truncated and the header says so. Only repos in the scope list are kept. A failed or malformed answer for one owner marks that owner's GitHub-sourced jobs unknown; other owners still show.

### Model (the contract between server and page)
```json
{
  "now": "2026-12-17T09:14:00Z",
  "header": {"engineers": {"busy": 2, "slots": 4}, "next_tick": "2026-12-17T09:20:12Z", "github_at": "…", "truncated": false},
  "sources": {"local": {"ok": true}, "github": {"ok": false, "error": "gh exited 1: …", "at": null}, "schedule": {"ok": true}, "scope": {"ok": true}},
  "repos": [{"name": "example-owner/app", "short": "app", "colour": 0}],
  "stations": {
    "intake": {"state": "ok", "jobs": []}, "dispatch": {"state": "ok", "jobs": []},
    "engineers": {"state": "ok", "slots": [{"slot": 1, "job": {}, "elapsed_s": 240, "alive": true, "step": null}]},
    "review": {}, "shipped": {}, "handoff": {}, "chief_answer": {}, "needs_you": {}, "librarian": {"last": "2026-12-17"}, "miner": {"last": null}
  },
  "today": {"shipped": 2, "failed": 1, "answered": 1},
  "needs_you_first": {"ref": "example-owner/worker#301", "reason": "tests red"}
}
```
A job: `{"repo", "issue", "title", "url", "pr_url", "labels", "status", "reason", "runs", "questions", "started", "ended", "ci": "pending|success|failure|none|unknown", "reviewed": bool|null, "flag"}`. A station `state` is `ok` or `unknown` (with `error`). `step` stays `null` until phase 2.

Contract details the page and tests rely on (every key is always present unless it says "omitted"):
- `header.engineers.busy` is `null` when the run records are unreadable or the scope is truncated (see below); `slots` is `null` when `config.json` is unreadable. `header.next_tick` is `null` when the time is unknown; `header.next_tick_reason` then holds `unknown.dispatch` (launchd), and is `null` when the schedule source itself failed (its error is in `sources.schedule`). `header.github_at` is the fetch time of the oldest owner board that has ever succeeded, kept across later failures, `null` when none has. `header.truncated` is true when a board search is full or the scope is truncated.
- `sources.<name>` is `{ok, error, at}`: `error` is `null` when `ok`; `at` is the time of the last good data. `sources.local` also holds `warnings` (skipped or unreadable records, bad timestamps, duplicate records, a `failed` or `blocked` record without `ended`) and `sources.scope` holds `incomplete_owners` (`truncated_owners`); both keys are omitted when empty. Warnings never make `--once` exit 1. `sources.local` is not ok when records, config, librarian or miner failed. `sources.github` is not ok when `config.json` is unreadable or no owner is known (nothing was queried), or when any owner's board is missing or failed; its error names the owners.
- A station is `{state, error, jobs}`, `engineers` is `{state, error, slots}`, `librarian` and `miner` are `{state, error, last}`. `error` is `null` when `ok`.
- Job fields that are `null` when not known: `title` and `labels` (no board issue, including when GitHub is down), `status`, `runs`, `questions`, `started`, `ended`, `pr_url` (no record, or no PR in it), `reason`. `questions` is the record's own `questions` counter. `url` is the board issue's, else `https://github.com/<repo>/issues/<n>`. `ci` is `none` for a job with no PR, the PR's rollup (`success`, `pending` for PENDING or EXPECTED, `failure` for FAILURE or ERROR) when the PR is open on a good board, `none` when that open PR has no checks, `unknown` when its rollup state is not one of those, and `unknown` for a merged PR or GitHub down. `reviewed` is `false` for a job with no PR, true or false from the open PR's labels, and `null` when the PR's labels are not known (merged PR, GitHub down). `flag` is only present at dispatch (`claimed, no run here`). At NEEDS YOU, `reason` is the record's, else `question`, `needs-human`, `failed` or `blocked`.
- Engineer slots: `concurrency` entries numbered from 1, more when more runs are live; an idle slot is `{slot, job: null, elapsed_s: null, alive: null, step: null}`. `concurrency` above 64 is a config source error.
- Repo names and PR URLs are matched case-insensitively (a job key is the lower-cased repo plus the issue number); a job shows the record's spelling, else the issue's.
- Footer counts `today.shipped`, `failed`, `answered` are `null` when they cannot be known: all three when the records are unreadable or the scope is truncated, `shipped` also when any owner's GitHub data, the scope or the config is missing. `shipped` counts the distinct PR URLs of team records merged since local midnight whatever the record's status.
- "Job stations" are intake, dispatch, engineers, review, shipped, handoff, chief answer and needs you; the librarian and miner are separate sources and stay `ok` unless their own read failed.
- Records unreadable: every job station is `unknown` with the reason and holds no jobs. Scope unreadable: the GitHub stations are `unknown` and no issue-derived job is placed, since the scope filter cannot be applied; record jobs by rules 1, 2, 4 and 7 still show. Config unreadable with the scope good: the GitHub stations are `unknown` too (the owner list may be incomplete), but they still hold the issue-derived jobs of every owner whose board is good, because those are certain; `engineers` is also `unknown`, holding the live runs with no idle slots. Scope truncated for an owner: that owner's repos, records and issues are absent, so every job station is `unknown` naming the owner, `busy` and the `today` counts are `null`, and the jobs that were placed still show.
- Server: the model is built per request and per event from the current sources and clock, so `elapsed_s` and local midnight are always current; every finished refresh bumps the generation, so `/events` sends a fresh model at least every 5 s while the local collector runs. A collector that fails keeps the last good value and fetch time and records the new error; a GitHub refresh that cannot read `config.json` for its owner list marks the boards failed with that reason and leaves the `config` source to the local collector's own read. A collector thread that dies marks every source it fed as failed with a reason, so stale data never looks fresh.
- Page: an `engineers` slot with `job: null` is idle only when the station `state` is `ok`; when it is `unknown` the slot count is not known and the page shows `?`.
- Rules 8 and 9 apply to a record whose status is `pr`.
- Jobs are placed only for repos the scope lists; a missing scope disables that filter for record jobs.

Station keys and their UI labels (tests assert the labels): `intake` You + chief, `dispatch` Dispatch, `engineers` Engineers, `review` Review, `shipped` Shipped, `handoff` Handoff, `chief_answer` Chief answer, `needs_you` Needs you, `librarian` Librarian, `miner` Miner.

### Station rules
A job is one `(repo, issue)`. The first matching rule places it:

| # | Condition | Station |
|---|---|---|
| 1 | record `running` | ENGINEERS slot (`alive` false shows `process gone`) |
| 2 | record `answered` | CHIEF ANSWER (answered, resume pending) |
| 3 | issue label `ready` without `epic`, `claimed:eng`, `question`, `needs-human` | intake |
| 4 | record `question`, or issue label `question` | NEEDS YOU (escalated question) |
| 5 | issue label `needs-human` | NEEDS YOU (reason from the record when there is one) |
| 6 | record `blocked`, or record `failed` ended today, and the issue not closed | NEEDS YOU |
| 7 | record `handoff` | HANDOFF |
| 8 | record `pr`, PR open | REVIEW |
| 9 | record `pr`, PR merged since local midnight | SHIPPED |
| 10 | issue label `claimed:eng` and no record on this host | DISPATCH, flagged `claimed, no run here` |

A fresh `ready` label is the owner's newest word on an issue, so rule 3 comes before every record rule except a live run (1) and a pending chief resume (2): an escalated question the owner has answered, a retried failure or a reopened shipped issue shows at intake as soon as it is relabelled, not after the next tick.

Labels and PR state come from GitHub; rules 3, 4 (label part), 5, 8, 9 and 10 need it, and rule 6 needs it to know the issue was not relabelled `ready` and is not closed (a blocked job still needs a person on a later day, so only a close the closed search shows, a `ready` label or a newer run resolves it). Without good GitHub data for an owner, rules 1, 2 and 7 still place that owner's jobs, rule 4 places `question` records, and intake, dispatch, review, shipped and needs you are `unknown` for that owner. An `unknown` station still holds the jobs that are certain from records (a `question` record at needs you), drawn as usual, with `?` beside the station name; its count reads `≥n`, the footer reads `Needs you ≥n ?`, and `needs_you_first` is chosen from the certain jobs (null when there are none). Today is the host's local date. Footer counts: shipped = PRs of team records merged since local midnight; failed = records `failed` or `blocked` ended since local midnight; answered = `chief_log` entries with outcome `answered` since local midnight.

Order inside a station: oldest first, by the record's `started` (else the issue's creation time), then repo and issue number. `needs_you_first` is the first job of NEEDS YOU in that order.

### Repo colours
Repos in scope are sorted by name and take colours in order from a fixed set of six muted hues that pass 3:1 against the dark surface: tetsu `#6B8B9E`, sage `#8FA58A`, ochre `#C2A66A`, mauve `#B596B0`, sand `#B8A48C`, slate `#8E97A8`; the seventh repo wraps. Vermillion is never a repo colour.

### Visual system (from the canvas)
Dark "sumi" ground `#1C1B19`, surface `#242320`, page `#141311`, borders `#333130` and `#2C2B28`, ink `#E8E5E1`, secondary text `#A19C96`, faint `#8A8580`, the line `#5C5650`. Tetsu `#6B8B9E` marks selection and the active station. Vermillion `#D06A4C` (text `#E8937A`) is used only for NEEDS YOU. Inter for UI, IBM Plex Mono for numbers, refs and the countdown. 11 px uppercase tracked station labels, 12–13 px body, 24 px countdown. Station nodes are 16 px rings on a 2 px line; return paths are 1 px dashed, with the stroke at half opacity when empty and their words always at full strength (at least 4.5:1). Disconnected: opacity is never put on text; the lines, nodes and dots drop to half opacity and the text takes inks chosen to keep 4.5:1, not to be quieter (dark `#A19C96` and `#938E88`, light `#5F5A54` and `#67625C`, Needs you `#C98670` and `#94503A`), so every text element keeps 4.5:1 (3:1 at 24 px) on its real background. Motion: a job that changes station moves to its new place over 400 ms (ease-out); new jobs fade in; the countdown ticks each second; an engineer card's elapsed time ticks each second. A light "linen" theme follows `prefers-color-scheme` with the tokens from the owner's design language.

### Layout
Desktop (≥ 960 px): top bar, line area, 290 px detail panel, footer, as on the canvas. The line area scales horizontally; nodes sit at fixed fractions of its width. Below 960 px the panel becomes a bottom sheet of at most 70% of the viewport height; while it is open the page gains 70vh of space below the footer, and selecting a job or opening a `+<n>` scrolls the job (with its caption or reason) to sit above the sheet, and so does moving keyboard focus onto a job or `+<n>` while the sheet is open (a delegated `focusin` listener limited to `:focus-visible`, so a mouse press never scrolls under the pointer, and skipped while an update repaint restores focus, so a live update never moves the page). Below 600 px the line turns vertical, stations stack top to bottom with their jobs beside them, and return paths list under the station they leave.

### Interaction
Selection walks jobs in loop order (intake, dispatch, engineers, review, shipped, chief answer, needs you, handoff). Click selects; `←`/`→`/`↑`/`↓` move; `Enter` focuses the open panel, whether it shows a job, a list or the keys; `o` opens `pr_url` else `url` in a new tab (once per press, key repeat is ignored); `/` opens a repo filter; `Esc` clears the selection and panel, and a second press the filter, except inside the filter box, a text field, where `Esc` clears the filter first and leaves the selection and panel; `?` shows or hides the keys (`o`, `/` and `?` follow "Character key shortcuts" below), and hiding them brings back what the panel showed before (the job, the overflow list or the overview) along with the control that focus returns to on close. A station with more than 5 jobs shows 4 and `+<n>`; clicking it lists all of them in the panel and clears the selection, so the board, `o` and the panel agree. An arrow key that selects a job with no pill moves focus to the `+<n>` that stands in for it. Every control is a real `<button>`, `<a>` or `<input>`, with visible focus. When the panel closes (`Esc` or Close), focus goes back to the job that opened it, or to the `+<n>` button of its station when it has no pill, but only if focus was in the panel, on the panel itself or nowhere; focus on any other control is left alone. After picking a job from an overflow list, or when the control that had focus disappears in an update, focus parks on the panel while it is open. With the panel closed, a focused job that moved behind a `+<n>` hands focus to that `+<n>`, and any other lost focus, including a close whose job or `+<n>` is gone, parks on the board (`tabindex="-1"`, no ring), never on the document body. Focus on the board itself, whether parked there or put there by a click on its background, counts as focus nowhere: the arrow keys take focus to the job they select and `Enter` focuses the panel, as they do from the page. `Enter` on the control the panel is anchored to (the selected job's pill, or the `+<n>` of its station or open list) also focuses the panel instead of repeating the click. The panel keeps its scroll across updates while it shows the same job or list, and starts at the top when it shows another.

### Character key shortcuts
`o`, `/` and `?` are single printable keys that fire from anywhere on the page, which fails WCAG 2.1.4 (Character Key Shortcuts, Level A) unless they can be turned off, remapped or limited to a focused control. A speech-input user dictating while focus is on the page would open GitHub tabs, move focus into the filter and swap the panel with ordinary words.

Decision: two rules, no remapping. The page has three such keys and a remap table would be more surface than the problem needs.
- The three keys are inactive while focus is in a text field (a text-like `<input>`, `<textarea>`, `<select>` or editable content). The check is on the event target, so a field added to the page later is covered. The filter box keeps `Esc` and `Enter`.
- A `Single-key shortcuts` checkbox in the keys view turns all three off. It is on by default, kept in `localStorage` under `team-watch.shortcuts` (`off` or `on`; anything else reads as on) and read when the page loads. With it off the page does not handle the key and does not cancel it, so the browser keeps its own use of `/` and `?`. Arrows, `Enter` and `Esc` are not character keys and stay on.
- The keys view was reachable only through `?`, so turning `?` off would have hidden the checkbox. A `Keys` button sits at the end of the footer and shows and hides the keys view as `?` does, moves focus into the panel when it opens, is the control focus returns to when that panel closes, and stays disabled until the first model arrives, as the keys do. It follows the same sheet rule as the jobs: below 960 px the page scrolls it above the sheet when keyboard focus reaches it while the sheet is open (it comes after the panel in tab order) and after a tap or click opens the sheet, which would otherwise cover the button that was just pressed. While the keys view is open the button shows `aria-expanded="true"` and takes the full ink and a 2 px underline instead of the secondary ink.
- `/` opens the repo filter and no other control does, so with the setting off the filter would be unreachable. A `Filter` button next to `Keys` shows the filter box and focuses it, as `/` does, and is disabled until the first model arrives. Both footer buttons share one style (secondary ink, underlined, 44 px tall below 960 px). While the setting is off the keys view marks the three keys `off`.
- A browser that refuses `localStorage` (blocked storage, a sandbox) throws on access. The page keeps the choice in memory for the session and the keys view says `Not saved (<the browser's reason>). The choice lasts until you reload.` The failure is shown, not dropped.
- Options rejected: remapping (more UI than three keys justify); working only while the board or panel has focus (the arrows and `Enter` already move focus around, and `/` has to work from a page with nothing focused); leaving them global as a local single-user tool (the dictation case above is exactly one user).

### `--once` and `--snapshot`
`--once` runs each collector once, the three at the same time (perf-1), prints the `Model` as JSON and exits 0, or 1 when any source failed (the JSON is still printed), or 2 with a message on stderr and no JSON when it cannot run at all (an unparsable `TEAM_WATCH_NOW`, no host time zone, an unwritable stdout). `--snapshot <file>` does the same, then writes one self-contained HTML file (page, CSS, JS, fonts and the tab icon inlined, the model embedded, no event stream; the page shows it as a frozen picture at the model's `now`) and exits. The snapshot carries `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'sha256-<script>'; style-src 'sha256-<style>'; font-src data:; img-src data:; base-uri 'none'; form-action 'none'">`, with the hashes of its one inline script and one inline style and the fonts as `data:` URIs, and the embedded model is JSON with `<`, `>`, `&`, U+2028 and U+2029 escaped as `\u` sequences, so a title holding `</script>` cannot leave the data block.

The PR proof is a browser screenshot of a snapshot built from the fixture sources, which hold `example-owner` names only. A snapshot of the owner's live data holds real repo names and issue titles; it is never committed, and goes into a PR only if the owner looks at it and says so.

### Testing
- Unit: every station rule and its order, scope filter, GitHub-missing fallback, colour order, today counts, overflow, Host check, route table, CSP header.
- Integration: fake `gh`, `team-status` and `team-schedule` scripts on `PATH` print fixtures or fail; `TEAM_CONFIG_DIR` and `TEAM_STATE_DIR` point at temp dirs; `team-watch --once` output is compared with `insta` JSON snapshots; a fixed clock comes from `TEAM_WATCH_NOW`. The server is started on port 0 in-process and hit with plain `TcpStream` requests.
- Page: `tests/page/*.test.mjs` with `node:test` load the snapshot HTML into a headless browser and assert station contents, selection, keys and the 390 px layout. One test also starts the real server on fixtures and loads the served page, asserting zero CSP violations and zero console errors; the snapshot tests assert the same against the snapshot's own meta CSP. Run in CI on ubuntu.
- Public safety: CI scans tracked fixtures, snapshots and `design/refs` for anything but `example-owner`/`example-org` names.
- Fake scripts are bash, so integration tests run on Linux and macOS; Windows CI builds and runs unit tests.

## Risks / Trade-offs
- Needs a browser. Over SSH the owner tunnels the port; the binary prints the line.
- A local port is reachable by any local process. Only read-only GET routes exist, Host is checked, and the data is what `team-status` already shows any local user.
- do-no-work companion flags missing: scope and tick show `?` with the reason; nothing is guessed.

## Open items
- Phase 2 step line (do-no-work first).
- `--tui` terminal renderer over the same model.
- Write actions behind a confirm.
