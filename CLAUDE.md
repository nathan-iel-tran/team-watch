# team-watch

Live local web view of the do-no-work team. Read-only: it never writes to GitHub or the state directory and never runs `claude`. The repo is PUBLIC: no personal names, emails, hostnames, IPs, private repo names or home paths in any tracked file. Fixtures use `example-owner/app` style names.

## Stack
Rust stable, edition 2021. `tiny_http`, `serde`, `serde_json`, `clap`, `jiff`, `wait-timeout`; dev: `insta`. Page is plain HTML/CSS/JS, no build step. Design: `openspec/changes/feat-1-factory-view/design.md`; look: `design/refs/flow-line.html`.

## Commands
- `cargo test`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`
- `bash ci/public-safety-scan.sh tests/fixtures design/refs`
- `openspec validate feat-1-factory-view --strict`

## Rules
- OpenSpec repo: the change comes first; scope grows only by updating the change and re-validating.
- Tests first. Clippy, fmt and tests clean before each commit.
- Commits `[ID] type: description`, branches `<id>-description`. Never push to main; PRs only.
- Update CHANGELOG.md (`type-N` IDs), TODO.md and PLAN.md in every PR.
