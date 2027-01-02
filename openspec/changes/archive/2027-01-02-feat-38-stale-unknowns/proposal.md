## Why
- A GitHub or scope failure empties the intake and needs you jobs: the page shows a bare `?` where the owner saw work a minute earlier, so the one list that matters goes blank exactly when it cannot be refreshed.

## What Changes
- When GitHub or the scope fails after a good fetch, the model keeps the jobs the last good data placed at intake and needs you. Each carries `stale_since`, the time of that data. The stations stay `unknown` with their error.
- The page draws those jobs under the `?` header, marked stale with their age.
- A job the live data places is never marked stale, and a source that never fetched has nothing stale to show.

## Non-goals
- Dispatch, review and shipped stay as they are: they are `unknown` with no jobs.
- No change to the counters, `needs_you_first`, sources or collectors; `Source` already keeps the last good value.

## Impact
- New optional `stale_since` field on a job, omitted when absent; existing snapshots are unchanged.
- No new dependency.
