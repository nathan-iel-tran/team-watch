# team-watch
Live terminal view of the do-no-work software team: every job from every repo moving through the team loop.

## Status
Sources and model are built. `team-watch --once` runs each collector once, prints the model as JSON and exits 0, or 1 when a source failed (the JSON is still printed), or 2 with a message on stderr when it cannot run at all (a bad `TEAM_WATCH_NOW`, no host time zone, stdout unwritable). `TEAM_WATCH_NOW` (RFC 3339) fixes the clock for tests. The server and page are not built yet; see `openspec/changes/feat-1-factory-view/`.

## Architecture
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/diagrams/architecture-dark.svg">
  <img alt="team-watch planned v1 architecture (only the scaffold is merged): inside one Rust binary that reads and never acts, a local collector every 5 seconds runs team-status --json and reads the newest librarian and miner JSON in TEAM_STATE_DIR and config.json, a github collector every 60 seconds runs team-status --scope-json then one gh api graphql per owner, and a schedule collector runs team-schedule next, each with a per-command timeout. They write a shared Sources that keeps the last good value, fetch time and last error per source plus a generation counter. A pure model::build of Sources and now returns the Model, which a tiny_http server on 127.0.0.1:7341 serves over GET-only routes (/, assets, /model, /events server-sent events) behind a Host check that returns 421, a strict CSP and no CORS, to the embedded flow-line page in the browser. --once prints the same Model as JSON and --snapshot writes one self-contained HTML file without a server. Over SSH with no display it opens no browser and prints the ssh -L tunnel line." src="docs/diagrams/architecture.svg">
</picture>

The `.html` files next to the SVGs are the editable sources, drawn with the diagram-design plugin (`.diagram-design` names the profile); re-export with its `scripts/export_svg.py --system-fonts`.

## Development
- `cargo test`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`

CI runs these on ubuntu and macOS (GitHub's Intel runner, because its Apple silicon pool often has no free machine), builds and tests on windows, runs gitleaks, the page-test job and a public-safety scan that fails on any owner or org name in any tracked file outside `src/` (and in any snapshot directory) other than `example-owner` / `example-org`.
