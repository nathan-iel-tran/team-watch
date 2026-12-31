## Why
- A blocked run whose issue has no `needs-human` label sits in Needs you until local midnight, then drops out, and the page says "Nothing waiting" while the job still needs a person (31 Dec review; the dispatcher only logs an error when its label write fails). Cause: rule 6 of feat-1's station rules placed a `failed` or `blocked` record only on the day it ended.

## What Changes
- Rule 6 splits by status. A `blocked` record stays in Needs you until it is resolved: its issue is closed, the issue is labelled `ready` (rule 3 places it at intake first), or a newer run replaces the record. A `failed` record keeps the ended-today rule.
- feat-1's design table and the sentence beneath it say so.
- `today.failed` is unchanged: it still counts records that ended today.

## Non-goals
- No change to the Needs you layout, wording or ordering.
- Failed jobs are not kept past midnight; that is a separate decision.

## Impact
- `src/model.rs`, `README.md`, feat-1's `design.md`, tests, a changelog fragment.
- A closed issue is known only from the closed search (since yesterday, UTC); the dispatcher drops the record of a closed issue on its next cleanup, so an old blocked record of an issue closed long ago leaves with that cleanup.
