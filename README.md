# team-watch
Live terminal view of the do-no-work software team: every job from every repo moving through the team loop.

## Status
Scaffold only. The binary does nothing yet; see `openspec/changes/feat-1-factory-view/`.

## Development
- `cargo test`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`

CI runs these on ubuntu and macOS, builds and unit-tests on windows, runs gitleaks, the page-test job and a public-safety scan that fails on any owner or org name in fixtures, snapshots or `design/refs` other than `example-owner` / `example-org`.
