# team-watch
Live local web view of the do-no-work software team: every job from every repo moving through the team loop. One Rust binary serves a page on `127.0.0.1` and opens your browser. It is read-only unless started with `--chat`.

## Status
All seven task groups of `openspec/changes/feat-1-factory-view/` are built: the sources, the model, the server, the flow-line page, `--once`, `--snapshot`, the installers and, in the do-no-work repo, the `team-status --scope-json` and `team-schedule next` commands it reads (merged there as PR #131).

## Install
From a checkout, with Rust 1.87 or newer installed ([rustup.rs](https://rustup.rs)):
- Linux, macOS: `./install.sh`
- Windows, PowerShell: `powershell -ExecutionPolicy Bypass -File .\install.ps1`, or `pwsh -File .\install.ps1`. A plain `.\install.ps1` is refused on a stock Windows client, where the default execution policy blocks scripts.

Both run `cargo install --locked --path .` from the repo root, whatever your current directory, then say where the binary landed and whether that directory is on your `PATH`. With no `cargo` on `PATH` they print where to get Rust (https://rustup.rs) and exit 1. They make no network call of their own, never use `sudo` and never pipe a download into a shell; cargo itself fetches the crates pinned in `Cargo.lock`.

The binary goes to `$CARGO_INSTALL_ROOT/bin`, else `$CARGO_HOME/bin`, else `~/.cargo/bin`. Unless `CARGO_INSTALL_ROOT` is set, an `install.root` in your cargo config moves it, and the installer then names the wrong directory. At run time it needs `gh` logged in and do-no-work's `team-status` and `team-schedule` on `PATH`; whatever is missing shows as `?` with its reason, never as an empty board.

## Run
`team-watch` serves on `127.0.0.1:7341`, prints `team-watch on http://127.0.0.1:<port>` and opens your browser. `Ctrl-C` stops it. Flags, the SSH tunnel and the environment are below.

Routes, GET only (any other method is 405, and with `--chat` off that includes every POST; with `--chat` on, `POST /chat`, `POST /chat/stop`, `GET /chat/dirs`, `GET /chat/turns`, `/chat.js` and `/chat.css` are added, below): `/` page, `/app.js`, `/app.css`, `/icon.svg`, `/fonts/*.woff2`, `/sprites/<rev>.png` the active sprite sheet (only the current `<rev>`, else 404) and `/sprites/default.png` the built-in one, `/model` the model as JSON, `/events` the model as server-sent events (one on connect, one per refresh, a comment every 15 s; at most 4 at once, a fifth gets 503; with `--chat` it also carries `event: chat` frames, below). A request whose `Host` is missing, repeated, or not `127.0.0.1:<port>` / `localhost:<port>` gets 421. The server is a small std-only HTTP/1.1 implementation: a malformed request or a head over 8 KiB gets 400, a head not complete within 10 s gets 408 (a client that sent nothing is just closed), a client that does not take its response, or each event, within 10 s in total is closed (that clock only runs once its and the server's socket buffers are full), at most 64 connections (the surplus gets 503), request bodies are never read (except on the two chat routes, below), and every response is `Connection: close`. Every response carries the CSP, `X-Content-Type-Options: nosniff` and `Cache-Control: no-store`, and none carries an `Access-Control-*` header.

## SSH tunnel
Under SSH (`SSH_CONNECTION` set) team-watch prints a second line after the URL:

    ssh -L <port>:127.0.0.1:<port> <host>

Run that on your own machine and open `http://127.0.0.1:<port>` there. `<host>` is the server address from `SSH_CONNECTION` when that parses as an IP address, else the text `<host>` is left for you to fill in. With neither `DISPLAY` nor `BROWSER` set no browser is opened on the server. The server itself only ever listens on loopback; the tunnel is the only way in from another machine.

## Flags
- `--port <n>`: port to serve on, default 7341. A port in use exits 1 and names it; `--port 0` picks a free one.
- `--no-open`: print the URL and open nothing.
- `--chat`: turn on the chat routes (see Chat below). Off by default; Unix only, on Windows it exits 2 with a message. Exits 2 with a message, and serves nothing, when the chat root is not an existing absolute directory. Cannot be combined with `--once` or `--snapshot`.
- `--once`: run each collector once, print the model as JSON, exit 0, or 1 when any source failed (the JSON is still printed), or 2 with a message on stderr and no JSON when it cannot run at all (a bad `TEAM_WATCH_NOW`, no host time zone, stdout unwritable). Cannot be combined with `--snapshot`.
- `--snapshot <file>`: the same collection, written as one self-contained HTML page (no server, no network). Overwrites the file; exits like `--once` and names each failed source on stderr, and exits 2 with a message on stderr when it cannot write the file. The file holds your repo names, issue titles and PR links, so treat it as private when your repos are.
- `--help`, `--version`: `--version` prints `team-watch <version> (<build>)`, where `<build>` is the short git commit hash the binary was built from (`-dirty` when that work tree had uncommitted changes; the build script does not watch the git index, so `-dirty` can be stale after an index-only change such as `git add`, until an input file or the commit changes), and the page footer shows the same string. Built outside a git checkout, for example from a crate tarball, it reads `unknown (no git checkout)`.

Environment: `BROWSER` names the program that opens the page (the program only, run directly with the URL as its one argument, never through a shell; otherwise `open` on macOS, `xdg-open` on Linux and `rundll32 url.dll,FileProtocolHandler` on Windows; an opener that fails to start or exits non-zero is reported on one stderr line with the program and why, and the server keeps running); `TEAM_CONFIG_DIR` and `TEAM_STATE_DIR` move the do-no-work directories (below); `TEAM_WATCH_CHAT_ROOT` sets the chat root and `TEAM_WATCH_CHAT_TURN_TIMEOUT` the longest a chat turn may run, in seconds (below); `TEAM_WATCH_NOW` (RFC 3339) fixes the clock, which is how the tests and the screenshots are made (a value that is not RFC 3339 stops the server with exit 1 before it prints the URL, and `--once` and `--snapshot` with exit 2); `TEAM_WATCH_LOCAL_EVERY_MS` (a whole number of milliseconds above 0, default 5000) sets how often the server's local collector runs, so the tests need not wait 5 s per refresh (any other value stops the server with exit 1 before it listens); `TZ` sets the host zone used for "today".

## Chat
Started with `--chat`, team-watch grows more routes, `POST /chat` (start a turn: `{"path", "prompt", "session_id"?}`), `POST /chat/stop` (`{"turn"}` or `{"session_id"}`, exactly one), `GET /chat/dirs` and `GET /chat/turns`, so a chat pane can run the Claude Code CLI in a repo. Without `--chat` there are no such routes: every POST is 405, the page carries no chat button, and `/chat/dirs`, `/chat/turns`, `/chat.js` and `/chat.css` are 404. `--chat` exits 2 when `claude` is not on `PATH`.

### Who can read and do what
The page holds no secret. At start team-watch prints `chat link (works once): http://127.0.0.1:<port>/?chat=<link>` and opens that URL in your browser. The first request that presents the link is answered `302` to `/` with an `HttpOnly; SameSite=Strict` cookie, `team_watch_chat_<tag>`; the link is then dead (a second use is `403`, so a restart gives a new link, and there is no way to get a second cookie from a running server). The link and the cookie value are each 256 bits from the operating system's random source, new on every start and held in memory only. Without the cookie a client gets `401` from every chat route and no chat frame on `/events`.
- Any process on this machine that can reach the port, whatever its user, reads what the board shows (`/`, `/model`, the model frames of `/events`, the assets) as it always could.
- Only a client that holds the cookie can start or stop a turn, list the chat root, list live turns, or read chat events (tool inputs and results included).
- What the cookie does not stop: the link is an argument of the browser opener, so on a host where any user can read other users' process arguments (Linux without `hidepid`) another user can read it and use it first; you would then see a `403` on the link while the board still loads, and should restart. Browsers also send a cookie to every port on `127.0.0.1`, so another local server you browse to there receives the cookie value (its name carries a per-launch tag, so two team-watch instances do not overwrite each other). Another process of your own user can read your browser's cookies or `claude`'s own files anyway. Use a single-user machine, or `--no-open` and paste the printed link yourself.
- The child `claude` inherits team-watch's whole environment, `ANTHROPIC_API_KEY` included: the CLI needs `HOME`, `PATH` and its own credentials, so nothing is removed. Do not start `--chat` with a key in the environment you would not hand the CLI.

A chat request is refused, with no side effect, unless all of these hold, checked in this order:
- `Host` is `127.0.0.1:<port>` or `localhost:<port>` (else 421), and the method is POST (else 405 with `Allow: POST`).
- Exactly one `Origin`, exactly `http://127.0.0.1:<port>` or `http://localhost:<port>` (else 403). A request with no `Origin`, such as plain `curl`, is refused.
- Exactly one `team_watch_chat_<tag>` cookie (the tag is 8 hex digits, new on every start) equal to this launch's cookie value (else 401).
- Exactly one `Content-Type: application/json`, with at most `; charset=utf-8` (else 415).
- A `Content-Length` of 1 to 65536 (400 when missing or 0, 413 above 64 KiB, with no body read), and a body that arrives within 10 s (400 if the client leaves early, 408 if it stalls) and is one JSON object holding only the documented fields (else 400). A `prompt` is not blank and a `session_id` is 1 to 128 of `A-Z a-z 0-9 - _` and starts with a letter or digit, so it can never be read as an option.
- `path` is absolute and, once resolved (symlinks and `..` followed, as far as it exists), is the chat root or inside it (else 403, whether or not it exists), and is an existing directory (else 400).

The chat root is `TEAM_WATCH_CHAT_ROOT`, else `chat.root` in `config.json` (in `$TEAM_CONFIG_DIR`), else `~/Github`. It must be an absolute path to an existing directory and is resolved once at start; the startup output names it. With `TEAM_WATCH_CHAT_ROOT` set, `--chat` does not need `HOME` or a config directory. team-watch writes nothing to disk for chat.

A request that passes every check starts one turn and answers `200` with `{"turn": "t1", "session_id": null}` (the `session_id` you sent, if any). The turn runs `claude -p --output-format stream-json --verbose --permission-prompts none`, plus `--resume <session_id>` when you sent one, directly and never through a shell, with the prompt on its standard input and the resolved path as its working directory. It never passes a bypass permission mode or `--dangerously-skip-permissions`; with prompts off the CLI refuses what its own settings do not allow. At most 2 turns run at once (a third gets `429`), and a session that already has a running turn gets `409`. `POST /chat/stop` with the turn id the start answered (`t` and digits, else 400; works at once, before the CLI has said anything) or the session id of a running turn (the one you resumed, or the one the CLI reported in its `session` event) answers `200` with `{"turn": "t1"}` (the id of the turn it is ending) and ends the turn's whole process group: SIGTERM, 2 s, then SIGKILL; any other id is `404`. `GET /chat/turns` answers `{"turns": [{"turn", "session_id", "path"}]}` for the turns that are running, which is how a reloaded page finds and stops them. A turn that runs longer than `TEAM_WATCH_CHAT_TURN_TIMEOUT` seconds (a whole number from 1 to 31536000, default 1800, empty counts as unset; anything else exits 2 at start) is ended the same way, with an `error` event that says so before its `exit`. Ctrl-C, SIGTERM, SIGHUP and SIGQUIT end every live turn the same way before team-watch exits (130, 143, 129 or 131), and so does the normal end of the server; a second signal while they end exits at once; a start that arrives meanwhile gets `503`; and on Linux a child also dies if team-watch is killed outright. A turn stops counting toward the limit of 2 as soon as its child is reaped, before its `exit` event goes out; its output pipes then get 2 s, and a pipe still open after that (a process the child started in another process group holds it) is reported in an `error` event and left behind.

Each line the CLI prints becomes chat events on `/events` as `event: chat`, with `id:` set to their own sequence number (from 1) and `data:` one JSON object whose `type` is `session`, `text`, `tool_use`, `tool_result`, `result`, `error` or `exit` (the exit code or signal and the tail of standard error), and whose `turn` is the turn id. A line that is not valid output becomes an `error` event and the turn carries on. Chat events never move the board or re-send it. The last 2,000 events or 4 MiB are kept in memory and replayed to a client that reconnects with `Last-Event-ID` or `?since=<n>` (the header wins); a client with neither gets everything kept. A restart loses them; the CLI's own session store is what `--resume` reads.

`GET /chat/dirs` (Host check, and the cookie, else 401) answers `{"root": "<chat root>", "dirs": [...], "truncated": false}`: the names of the root's immediate subdirectories (repos and their sibling worktrees, not worktrees inside a repo), not starting with `.`, sorted, at most 500 (`truncated` says more existed; names that are not UTF-8 are left out, and so is a symlink that resolves outside the root). If the root cannot be read it answers 500 with a message that names the root, and so for an entry it cannot examine. It takes no path.

### The chat pane
With `--chat` the footer has a `Chat` button that opens one pane between the board and the footer; closed, the page is what it was. The pane has a directory picker (filled from `/chat/dirs` the first time it opens), a prompt box (Enter sends, Shift+Enter adds a line), `Send` and `Stop`, and a log. One pane is one session: it remembers the session id from the `session` event and sends it with the next message, and picking another directory starts a new one. The log shows the assistant's text, each tool call as its name and a one-line summary (open it for the whole input), each tool result collapsed and cut at 2,000 characters, errors, and how the turn ended with the tail of standard error. Every string from Claude goes in as text, never as markup. The log shows only the turns this pane started or, after a reload, the turns still running (found through `GET /chat/turns`, so Stop works on them), not another tab's finished ones and not the replayed history of earlier turns, and keys pressed inside the pane never reach the board's shortcuts. The log follows new events unless you have scrolled up, and a replay of events it already shows (a reconnect) adds nothing. It reads chat events from the page's one `/events` stream, so it adds no stream slot.

## Needs you and stuck work
The top bar leads with `Needs you <n>` (`≥n ?` when GitHub is down), the tab title reads `(<n>) team-watch` while anything waits, and each Needs you row shows the issue title and the engineer's own question from its run record (else the record's reason). Needs you never hides a row behind `+n`.

A job is marked `Stuck`, in full ink and never vermillion, with its age, when its engineer process is gone, when a run is older than `max_run_minutes` from `config.json` (default 90), or when its PR at review has failed checks. The bar shows `Stuck <n>` while any job is.

## Open PRs
The `Open PRs <n>` block answers "which PRs wait on me": every open, non-draft PR in an in-scope repo, with `· <k> ready` when any is ready to merge. On a phone (under 600 px) it sits directly below Needs you and above the captains strip (when Needs you is empty it stays in the flow line and Open PRs is the first block, above the strip); from 600 px it is the first block of the overview panel, above Up next. Each row has the repo and number, the title on one line (hover for all of it), what the PR waits on and its age, and links to the PR (only `https://github.com/<owner>/<repo>/pull/<n>` is ever linked).

Rows are sorted `Ready to merge` (checks passed and `REVIEWED`), `Green, not reviewed`, `CI failed`, `CI running`, `No checks`, oldest first within each. Drafts are left out and counted as `prs.drafts` in the model. It reads the PRs the GitHub refresh already fetched, so it adds no call. With no PR it says `No open PRs`; when GitHub or the scope fails it shows `?` and keeps the last good PRs marked stale with their age (their wait words are not guessed), with the reason at the top.

## Keys
- `←` `→` `↑` `↓`: move the selection along the loop, jobs in loop order; a click selects too.
- `Enter`: focus the detail panel.
- `o`: open the PR, else the issue, in a new tab (only `https://github.com/<owner>/<repo>/(issues|pull)/<n>` is ever opened or linked).
- `/`: filter by repo.
- `Esc`: clear the selection and close the panel; with nothing selected it clears the repo filter (inside the filter box it does at once, and focus goes back to what had it when the box opened).
- `?`: show or hide the key list.

`o`, `/` and `?` do nothing while you type in a text field, and the `Single-key shortcuts` checkbox in the keys view turns all three off (on by default, kept in the browser's `localStorage`). The footer `Keys` and `Filter` buttons open the key list and the repo filter without a character key. Arrows, `Enter` and `Esc` are not affected.

## Captains strip and sprites
Above the flow line, one card per role in the order chief, eng, designer, reviewer, security, mechanic, librarian, miner. Each has a small animated sprite, the role name and a count badge of the jobs in that role's hands: chief holds intake and chief-answer jobs, reviewer the review station, and the engineer slots and Needs you jobs go to eng, or to designer, security or mechanic when the issue carries `role:design`, `role:security` or `role:mechanic`. Librarian and miner show 0 and are done when their last report is dated the host's today. A sprite is idle (asleep: slow breathing, a drifting `z`), working, blocked (a job in its hands is stuck or needs you, drawn with a `!`) or done (it shipped today, drawn with a tick). A station that is unknown makes the badge `?` with the reason. The cards are not controls.

`sprites.path` in `config.json` names a directory holding `sheet.png` and `frames.json`; when set and valid it replaces the built-in sheet. A relative path is taken from the config directory. A missing, unreadable or invalid sheet keeps the built-in one and shows a `?` line above the strip with the reason (`--snapshot` also prints it to stderr and still exits 0 when the sources are fine).

Sheet format:
- `sheet.png`: 16 px cells, exactly 8 rows (128 px high) in role order (chief, eng, designer, reviewer, security, mechanic, librarian, miner), width a multiple of 16, columns are frames. At most 1 MiB. The loader checks the PNG header and every chunk checksum; it needs at least one `IDAT` (and a `PLTE` before it for an indexed sheet) but does not decode the pixels; if the browser cannot decode the sheet either, the strip switches to the built-in one and shows the `?` line.
- `frames.json`: `{"<role>": {"idle": n, "working": n, "blocked": n, "done": n}, ...}` for all eight roles, each n at least 1. In a row the states follow in that order, so `idle` starts at column 0 and `working` at column `idle`. A row must fit the sheet width. At most 64 KiB.

The built-in sheet is plain geometric figures, one colour per role, 10 columns (idle 2, working 4, blocked 2, done 2), and `assets/sprites/frames.json` beside it. `cargo run --example make_sprites` regenerates both from `scripts/sprites/draw.rs`; a test fails when the checked-in files differ. `--snapshot` inlines the active sheet as a `data:` URI, since the snapshot CSP allows `img-src data:` only.

## Data sources
Four sources, each with its own fetch time and last error. A failed source keeps its last good data and shows the stations that depend on it as `?` with the reason in the panel; nothing is drawn as empty because of an error.
- local, every 5 s: `team-status --json` (the run records), `config.json` for `owners`, `concurrency`, `dispatch_every_minutes`, `max_run_minutes` and `sprites.path` only (and, once at start under `--chat`, `chat.root`), the sprite sheet that path names (read-only), and the file names (not the contents) of the newest `librarian/*.json` and `miner/*.json`. `config.json` is in `$TEAM_CONFIG_DIR`, default `${XDG_CONFIG_HOME:-~/.config}/do-no-work/team`; the report directories are in `$TEAM_STATE_DIR`, default `${XDG_STATE_HOME:-~/.local/state}/do-no-work/team`.
- GitHub, every 60 s: issue labels, open PRs with their title, creation time, labels and last check state, and PRs merged since yesterday (UTC) and issues closed since yesterday (UTC), read with `gh` for each owner in `config.json`, searching only the repos `team-status --scope-json` lists. Needs `gh` logged in.
- scope, every 60 s with the GitHub refresh: `team-status --scope-json`, the repos the team covers. Only jobs in those repos are shown; a truncated search sets the header's "may be cut off" note.
- schedule, every 60 s: `team-schedule next`, the next dispatcher tick and the librarian and miner times. A time the scheduler cannot tell (launchd, the miner) shows as `?` with its reason.

Each command has a timeout (10 s local, 30 s GitHub) and a failure of one never blocks the others.

## GitHub cost
One refresh, every 60 s after the previous one finished, makes one `gh api graphql` call per owner in `config.json`. Each call holds four aliased searches of at most 100 results, all limited to that owner's in-scope repos (one `repo:` qualifier per repo, so the scope is read first): open team issues by label, open PRs with their title, creation time, labels and last check state (the Open PRs block reads these, so it adds no call), PRs merged since yesterday (UTC) and issues closed since yesterday (UTC). A failed or blocked record whose issue is closed is not in Needs you. There is no paging and never a call per issue or PR, so the cost grows with the number of owners, not with the size of the board. Two owners are two calls a minute.

`team-status --scope-json` also searches GitHub, one search per owner by its own design; that is do-no-work's command, not a call team-watch makes. Open tabs share one model and add no calls. `--once` and `--snapshot` do one refresh each. With `gh` missing, logged out or rate limited the call fails and the GitHub stations show `?` with the reason.

## What it never does
Read-only unless started with `--chat`:
- Writes: no label, comment or issue edit on GitHub, nothing in `$TEAM_CONFIG_DIR` or `$TEAM_STATE_DIR`, and, without `--chat`, no route that changes anything. The only file it creates is the `--snapshot` file you name.
- Runs `claude` without `--chat`, and reads run logs, transcripts or `HANDOFF.md` ever. Without `--chat` the only programs it starts are `gh`, `team-status`, `team-schedule` and your browser opener, never through a shell. With `--chat` it will also start the Claude Code CLI, directly and never through a shell, in a directory under the chat root; the CLI then acts under its own permission rules, which is the one way anything it does changes anything.
- Listens beyond loopback. It binds `127.0.0.1` only, answers GET only (plus the two chat POST routes with `--chat`), rejects a foreign `Host` with 421 and sends no `Access-Control-*` header.
- Phones home. It has no HTTP client, no telemetry and no update check; GitHub is reached only through your `gh`, and the page loads nothing from outside (CSP `default-src 'self'`).

## Screenshots
Both are a `--snapshot` of the fake `team-status`, `team-schedule` and `gh` the page tests use (`tests/page/fixtures.mjs`, `example-owner` names only), with `TEAM_WATCH_NOW=2026-12-16T21:00:00Z` and `TZ=Australia/Sydney`, opened in Chromium in the dark theme.

![team-watch at 1280 px: the flow line with one engineer busy, a job at intake, dispatch, review and shipped, three jobs under Needs you and the footer counts](docs/screenshots/snapshot-desktop.png)

![team-watch at 390 px: the same board as one vertical line with Needs you under the return paths](docs/screenshots/snapshot-390.png)

## Architecture
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/diagrams/architecture-dark.svg">
  <img alt="team-watch v1 architecture: inside one Rust binary that reads and, unless started with --chat, never acts, a local collector every 5 seconds runs team-status --json, reads config.json and lists the file names of the newest librarian and miner reports in TEAM_STATE_DIR, a github collector every 60 seconds runs team-status --scope-json then one gh api graphql per owner, and a schedule collector runs team-schedule next, each with a per-command timeout. They write a shared Sources that keeps the last good value, fetch time and last error per source plus a generation counter. A pure model::build of Sources and now returns the Model, which a std-only HTTP/1.1 server on 127.0.0.1:7341 serves over GET routes (/, assets, /model, /events server-sent events, and with --chat POST /chat and /chat/stop behind an Origin and cookie check, GET /chat/dirs and /chat/turns behind a cookie check, and /chat.js and /chat.css) behind a Host check that returns 421, a strict CSP and no CORS, to the embedded flow-line page in the browser. --once prints the same Model as JSON and --snapshot writes one self-contained HTML file without a server. Over SSH with no display it opens no browser and prints the ssh -L tunnel line." src="docs/diagrams/architecture.svg">
</picture>

The `.html` files next to the SVGs are the editable sources, drawn with the diagram-design plugin (`.diagram-design` names the profile); re-export with its `scripts/export_svg.py --system-fonts`.

## Development
- `cargo test`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`
- `openspec validate --all --strict`
- `bash scripts/public-safety-scan.sh`
- `npm ci`, once, then `npm test` for the page tests
- `TEAM_WATCH_CHROME=/path/to/chrome npm test` to use a specific Chrome or Chromium binary
- `npm run shots -- <dir> [scenario]` writes `<scenario>-mobile.png` (390 px wide, 844 px viewport) and `<scenario>-desktop.png` (1280 px wide, 800 px viewport), both full page from the fixtures; `<dir>` defaults to a `shots` folder inside the gitignored `target`

The page tests (`tests/page/*.test.mjs`, Node 22 with `node:test` and `playwright-core`) build the binary, write `--snapshot` files, serve the page and drive it in a real browser. They need Chrome installed locally, which `playwright-core` finds as the `chrome` channel; with no Chrome, or to pick another, set `TEAM_WATCH_CHROME` to the executable. CI runs them on Chromium's headless shell (`npx playwright-core install --only-shell chromium`, the build the locked `playwright-core` names), which runs the suite about a third faster than full Chrome; the same binary works locally.

The `install.ps1` tests (`cargo test --test install`) run the script under every PowerShell on `PATH` (`pwsh` everywhere, plus `powershell.exe` on Windows) with a fake `cargo`. With no `pwsh` on `PATH` they skip and print `SKIPPED`, which `cargo test` hides unless you pass `-- --nocapture`. Set `TEAM_WATCH_REQUIRE_PWSH=1` to fail instead of skip (on Windows that means `powershell.exe` itself must be on `PATH`); CI sets it on the ubuntu and windows jobs.

CI runs the tests on ubuntu and macOS (GitHub's Intel runner, because its Apple silicon pools (`macos-26`, `macos-15`) often have no free machine: each got none within 15 minutes on one run; the macOS leg skips the `install.ps1` tests, which ubuntu and windows run) and clippy and `cargo fmt --check` on the ubuntu leg only (a test fails if a macOS-only cfg attribute ever hides code from it), builds and tests on windows (the ubuntu test leg and the coverage job install the latest stable Rust; the macOS, windows and page-test jobs build with the runner image's stable), runs gitleaks, the page-test job and a public-safety scan that fails on any owner or org name in any tracked file outside `src/` (and in any snapshot directory) other than `example-owner` / `example-org`. A `coverage` job runs the Rust tests under `cargo llvm-cov`; the page-test job also records Chromium's V8 coverage of `assets/app.js` and `assets/chat.js` (set `TEAM_WATCH_JS_COVERAGE=<dir>` before `npm test`, then `node tests/page/jslcov.mjs <dir> <lcov file>`, which fails when either file has no coverage); `merge-coverage` joins both lcov files; and on pull requests the `diff-coverage` job (the fleet reusable workflow, enforce mode) fails when under 90% of the changed Rust, `assets/app.js` and `assets/chat.js` lines outside `tests/` and fixtures are covered, and fails, rather than being skipped, when the jobs it needs failed. It gates on lines, not branches. The job is not a required check.
