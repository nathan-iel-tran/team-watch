# team-watch

PUBLIC repo. Live local web view of the do-no-work team (flow line, direction B). Read-only: it never writes to GitHub or the state directory, never runs `claude`, never reads run logs.

## Rules
- OpenSpec repo: work follows `openspec/changes/feat-1-factory-view/` (`proposal.md`, `design.md`, `tasks.md`). Scope grows: update the change, `openspec validate feat-1-factory-view --strict`, then code.
- Tests first. Fixtures, snapshots and `design/refs` use `example-owner` / `example-org` names only; `scripts/public-safety-scan.sh` enforces it in CI.
- No personal details in any tracked file (names, emails, hostnames, IPs, private repos, home paths).
- Branch + PR; never push main. Commits `[type-N] type: description`; CHANGELOG entries carry `type-N` IDs.
- No comments except public API docs and constraints forced by something external. Never swallow errors: a failed source shows as `?` with its reason.
- Keep `install.sh` and `install.ps1` at parity; keep README and CHANGELOG in step with flags, keys and routes.

## Commands
- `cargo test`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`
- `openspec validate feat-1-factory-view --strict`
- `npm ci` once, then `npm test` (page tests; needs local Chrome or `TEAM_WATCH_CHROME=/path/to/chrome`)
