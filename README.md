# team-watch
Live terminal view of the do-no-work software team: every job from every repo moving through the team loop.

## Status
Sources and model are built. `team-watch --once` runs each collector once, prints the model as JSON and exits 0, or 1 when a source failed (the JSON is still printed), or 2 with a message on stderr when it cannot run at all (a bad `TEAM_WATCH_NOW`, no host time zone, stdout unwritable). `TEAM_WATCH_NOW` (RFC 3339) fixes the clock for tests. `team-watch --snapshot <file>` does the same and writes one self-contained HTML page of the model (no server, no network) instead of printing JSON. The file is overwritten if it exists, and it holds your repo names, issue titles and PR links, so treat it as private when your repos are. It exits 1 when a source failed and names each failed source on stderr, or 2 with a message on stderr when it cannot write the file. The page is the flow line. Keys: arrows move the selection, `Enter` focuses the detail panel, `o` opens the PR (else the issue), `/` filters by repo, `Esc` clears the selection and panel and, pressed again, the filter (inside the filter box it clears the filter first), `?` shows or hides the keys. `o`, `/` and `?` do nothing while you type in a text field, and the `Single-key shortcuts` checkbox in the keys view turns all three off (it is on by default and kept in the browser's `localStorage`); the `Keys` and `Filter` buttons in the footer open that view and the repo filter without a character key. Arrows, `Enter` and `Esc` are not affected. See `openspec/changes/feat-1-factory-view/`.

## Run
`team-watch` serves on `127.0.0.1:7341`, prints `team-watch on http://127.0.0.1:<port>` and opens your browser.
- `--port <n>` picks the port; a port in use exits 1 and names it. `--port 0` picks a free one.
- `--no-open` prints the URL and opens nothing.
- Under SSH with neither `DISPLAY` nor `BROWSER` set no browser opens; the `ssh -L <port>:127.0.0.1:<port> <host>` line is printed under any SSH session (`<host>` is the server address from `SSH_CONNECTION`).
- `BROWSER` names the program to open (just the program, run directly with the URL as its one argument, never through a shell). Otherwise it is `open` on macOS, `xdg-open` on Linux and `rundll32 url.dll,FileProtocolHandler` on Windows. An opener that fails to start or exits non-zero is reported on one stderr line (the program and why, with the exit status when it ran); the server keeps running.

Routes, GET only (any other method is 405): `/` page, `/app.js`, `/app.css`, `/icon.svg`, `/fonts/*.woff2`, `/model` the model as JSON, `/events` the model as server-sent events (one on connect, one per refresh, a comment every 15 s; at most 4 at once, a fifth gets 503). A request whose `Host` is missing, repeated, or not `127.0.0.1:<port>` / `localhost:<port>` gets 421. The server is a small std-only HTTP/1.1 implementation: a malformed request or a head over 8 KiB gets 400, a head not complete within 10 s gets 408 (a client that sent nothing is just closed), a client that does not take its response, or each event, within 10 s in total is closed (that clock only runs once its and the server's socket buffers are full), at most 64 connections (the surplus gets 503), request bodies are never read, and every response is `Connection: close`. Every response carries the CSP, `X-Content-Type-Options: nosniff` and `Cache-Control: no-store`, and none carries an `Access-Control-*` header.

## Architecture
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/diagrams/architecture-dark.svg">
  <img alt="team-watch planned v1 architecture (only the scaffold is merged): inside one Rust binary that reads and never acts, a local collector every 5 seconds runs team-status --json and reads the newest librarian and miner JSON in TEAM_STATE_DIR and config.json, a github collector every 60 seconds runs team-status --scope-json then one gh api graphql per owner, and a schedule collector runs team-schedule next, each with a per-command timeout. They write a shared Sources that keeps the last good value, fetch time and last error per source plus a generation counter. A pure model::build of Sources and now returns the Model, which a std-only HTTP/1.1 server on 127.0.0.1:7341 serves over GET-only routes (/, assets, /model, /events server-sent events) behind a Host check that returns 421, a strict CSP and no CORS, to the embedded flow-line page in the browser. --once prints the same Model as JSON and --snapshot writes one self-contained HTML file without a server. Over SSH with no display it opens no browser and prints the ssh -L tunnel line." src="docs/diagrams/architecture.svg">
</picture>

The `.html` files next to the SVGs are the editable sources, drawn with the diagram-design plugin (`.diagram-design` names the profile); re-export with its `scripts/export_svg.py --system-fonts`.

## Development
- `cargo test`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`
- `openspec validate feat-1-factory-view --strict`
- `bash scripts/public-safety-scan.sh`
- `npm ci`, once, then `npm test` for the page tests
- `TEAM_WATCH_CHROME=/path/to/chrome npm test` to use a specific Chrome or Chromium binary

The page tests (`tests/page/*.test.mjs`, Node 22 with `node:test` and `playwright-core`) build the binary, write `--snapshot` files, serve the page and drive it in a real browser. They need Chrome installed locally, which `playwright-core` finds as the `chrome` channel; with no Chrome, or to pick another, set `TEAM_WATCH_CHROME` to the executable.

CI runs these on ubuntu and macOS (GitHub's Intel runner, because its Apple silicon pool often has no free machine), builds and tests on windows, runs gitleaks, the page-test job and a public-safety scan that fails on any owner or org name in any tracked file outside `src/` (and in any snapshot directory) other than `example-owner` / `example-org`.
