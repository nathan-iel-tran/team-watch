# team-watch

PUBLIC repo. Live local web view of the do-no-work team (flow line, direction B). Read-only unless started with `--chat`: it never writes to GitHub or the state directory and never reads run logs; it runs `claude` only with `--chat` (feat-39-chat-view).

## Rules
- OpenSpec repo: new work goes in a new `openspec/changes/<id>/` (`proposal.md`, `tasks.md`, spec delta, `design.md` when warranted), one folder per change. Scope grows: update the change, `openspec validate <id> --strict`, then code. `openspec validate --all --strict` before the PR.
- Tests first. Fixtures, snapshots and `design/refs` use `example-owner` / `example-org` names only; `scripts/public-safety-scan.sh` enforces it in CI.
- No personal details in any tracked file (names, emails, hostnames, IPs, private repos, home paths).
- Branch + PR; never push main. Commits `[type-N] type: description`. IDs are `type-N`, N the highest existing N for that type across `CHANGELOG.md` and `changelog.d/`, plus 1 (gaps such as perf-13..20 and feat-3..32 are never reused; check open branches and worktrees named `<type-N>-<slug>` too, a branch name reserves its ID; existing IDs are mixed, never renumber).
- Changelog: never edit `CHANGELOG.md` in a PR (only the release fold does). Add `changelog.d/<type-N>.md` with one line and no ID; the README in `changelog.d/` has the rule and `tests/layout.rs` checks it.
- No comments except public API docs and constraints forced by something external. Never swallow errors: a failed source shows as `?` with its reason.
- Keep `install.sh` and `install.ps1` at parity; keep README and a changelog fragment in step with flags, keys and routes.

## Commands
- `cargo test`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`
- `openspec validate --all --strict`
- `npm ci` once, then `npm test` (page tests; needs `npx playwright-core install --only-shell chromium` once, or `TEAM_WATCH_CHROME=/path/to/chrome`)
