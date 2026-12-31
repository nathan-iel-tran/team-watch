## Why
- On the live instance at 70ff7d1 a Needs you row shows only the repo pill, the title and the reason. Two rows, none shows how long it has waited, what kind of stop it is, or the PR's CI. A job that has waited three days reads the same as one that stopped a minute ago, and a blocked job with a red PR says only "proof gate failed: test".
- The owner reads Needs you on a phone to decide what to clear first.

## What Changes
- Each Needs you row gets one meta line under the title: a status word (`Failed`, `Blocked`, `Needs your answer`, or `Needs a human` for a label-only job), then `· waiting <age>` from the record's `ended`, else `started` (left out when neither parses), then `· PR <ci word>` when the job has a PR.
- The detail panel of a Needs you job gets a `Waiting` fact with the same age.
- The age ticks with the existing tick repaint.

## Non-goals
- No model change: every field is already in `/model`.
- No new colour, no change to the order of rows or to any existing element of a row.

## Impact
- `assets/app.js` (row and panel only), `assets/app.css` (one rule), README, page tests.
- No new dependency, no Rust change; `--once` output is unchanged.
