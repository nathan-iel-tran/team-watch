## Why
- Speed pass of 26 Dec: in the last 113 CI runs (17-26 Dec), 7 pull_request runs were superseded by a newer push to the same PR while still running. Their jobs kept running about 1,745 job-seconds after the newer run started (about 249 per superseded run), on hosted macOS and windows runners the fleet shares, for a head nobody will merge.
- `ci.yml` has no `concurrency:` block, so nothing cancels the older run.

## What Changes
- `ci.yml` gets a top-level `concurrency:` block. The group is `ci-<PR number>` for pull requests and `ci-<commit SHA>` for pushes to main. `cancel-in-progress` is true only for `pull_request` events.
- `tests/workflows.rs` fails if the block is missing or changed.

## Non-goals
- A run on main is never cancelled: each main push has its own group, so none is cancelled or dropped while pending (a shared `refs/heads/main` group would drop a pending run even with `cancel-in-progress: false`).
- No job or check is removed or changed.

## Impact
- `.github/workflows/ci.yml` (owner merge), `tests/workflows.rs`, CHANGELOG.
- Edge: a reopen while a run is in flight on the same head cancels that run, which leaves a cancelled row on that head next to the new run.
