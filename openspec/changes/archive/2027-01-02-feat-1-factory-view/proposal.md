## Why
The do-no-work software team runs unattended: a dispatcher on a timer, headless engineers, a chief that answers questions, review in CI, a nightly librarian and a weekly miner. Today the only view is `team-status`, a list of run records. It does not show where each job is in the loop, what is waiting on the owner, or how long until the next tick. The owner wants one live, good-looking picture of every job from every repo moving through the same loop, started from any terminal.

## What Changes
- New public repo `team-watch`: one Rust binary. Running `team-watch` in any terminal starts a read-only server on `127.0.0.1` and opens the browser on the flow-line view (direction B on the design canvas). `Ctrl-C` stops it. Over SSH, with no browser to open, it prints the URL and the `ssh -L` line to reach it.
- **The view (direction B).** The loop as one quiet horizontal line: YOU + CHIEF, DISPATCH (countdown to the next tick), ENGINEERS (one card per slot up to `concurrency`: job, step from phase 2, blank until then, elapsed), REVIEW (CI state, REVIEWED), SHIPPED. Return paths branch below the line and stay faint until a job is on them: HANDOFF back to dispatch, QUESTION down to CHIEF ANSWER, which resumes the engineer or escalates to NEEDS YOU, LIBRARIAN (nightly) under SHIPPED, MINER (weekly) back to intake. NEEDS YOU is the only vermillion element. A detail panel on the right shows the selected job. A footer shows `Needs you <n>` with the first reason and today's shipped, failed and answered counts.
- **Jobs** are pills with a per-repo colour dot, issue number and repo name; a legend sits under the line. More than 5 jobs at a station shows 4 and `+<n>`, which opens the station's full list in the panel.
- **Live.** The page gets model updates over server-sent events; no reload. Local state every 5 s, GitHub every 60 s. The age of the GitHub data is shown; a failed source shows its stations as `?` with the reason in the panel.
- **Keys and pointer.** Click a job to select it; arrow keys move between jobs in loop order; `Enter` focuses the panel; `o` opens the issue or PR on GitHub; `/` filters by repo; `Esc` clears; `?` lists keys. `o`, `/` and `?` are inactive while typing in a field and can be turned off in the keys view (WCAG 2.1.4); footer `Keys` and `Filter` buttons open that view and the repo filter without a character key.
- **Responsive.** At phone width (390 px) the line turns vertical and the panel becomes a sheet.
- **Flags:** `--port <n>` (default 7341), `--no-open`, `--once` (print the model JSON once and exit; tests and scripts use it), `--snapshot <file.html>` (write one self-contained static page of the current state and exit; the PR proof uses it).
- **Data, read-only:** do-no-work's `team-status --json`, its `team-status --scope-json` and `team-schedule next` (companion PR there), the newest librarian and miner records, three keys of `config.json`, and one GraphQL board query per owner per GitHub refresh through `gh`.
- `install.sh` and `install.ps1` build and install the binary with `cargo install --locked --path .`.

## Non-goals
- No writes of any kind: no label, comment, issue edit or state file, and no HTTP endpoint that changes anything. Retry and relabel actions are a later change.
- Never runs `claude`; never reads run logs, transcripts or `HANDOFF.md`.
- No in-terminal rendering in this change. A `--tui` mode on the same model is a possible later change.
- No remote access: the server binds `127.0.0.1` only; reaching it from elsewhere is the owner's own SSH tunnel.
- The live step line (engineers reporting build, verify, PR) is phase 2: a do-no-work change on the engineer path (a guard file), then a team-watch change to show it. Until then the engineer card shows elapsed time and no step.
- No desktop app wrapper (Tauri) in this change.

## Impact
- Writes nothing, runs no `claude`, reads no logs. Processes it starts: `gh`, `team-status`, `team-schedule`, and the platform opener (`open`, `xdg-open`, `$BROWSER`, `rundll32 url.dll,FileProtocolHandler` on Windows) once at launch unless `--no-open`.
- Network: listens on `127.0.0.1` only. It rejects requests whose `Host` is not `127.0.0.1:<port>` or `localhost:<port>` (DNS rebinding), serves a strict Content-Security-Policy, and exposes only `GET` routes.
- GitHub cost per 60 s refresh: one scope search per owner (inside `team-status --scope-json`) and one GraphQL query per owner. Never one call per issue.
- Needs `gh` logged in, do-no-work's team scripts on `PATH`, and the do-no-work companion change for scope and tick; without it those show `?`.
