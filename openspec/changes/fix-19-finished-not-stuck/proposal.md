## Why
- A finished engineer shows as Stuck, "process gone", until the next schedule tick closes the run: 4 to 9 minutes on real jobs, and the bar's `Stuck <n>` counts it (issue 65). Nothing is wrong, so the page cries wolf.

## What Changes
- A run record may carry `exit_code` and `exited` (do-no-work `team-status --json` since fix-147). A running record whose process is gone and whose `exit_code` is 0 gives its job `finished`, not `stuck`. The engineer card and the detail panel read `finished, waiting for the next tick`.
- A gone process with a non-zero `exit_code`, with no `exit_code`, or from a `team-status` that has no such field stays `stuck` `process_gone`, as before.
- A finished job is not counted in `header.stuck` and does not make the engineer sprite blocked.

## Non-goals
- No change to how or when the dispatcher closes a run.
- No layout change.

## Impact
- `src/sources.rs`, `src/model.rs`, `assets/app.js`, `README.md`, tests, a changelog fragment.
- Needs do-no-work PR fix-147 for the field; works without it, as before.
