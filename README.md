# team-watch
Live local web view of the do-no-work software team: every job from every repo moving through the team loop.

Status: scaffold only. See `openspec/changes/feat-1-factory-view/` for the design and task list.

## Develop
- `cargo test`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`
- `bash ci/public-safety-scan.sh tests/fixtures design/refs`
