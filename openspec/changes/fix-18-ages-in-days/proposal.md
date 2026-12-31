## Why
- A Needs you row reads `waiting 78h ago`: "ago" is wrong for a duration, and 78h is slower to read than `3d`.
- Every age on the page tops out at hours, so a PR open for four days reads `98h ago`.

## What Changes
- The Needs you wait reads `waiting <age>` with no `ago` (`28m`, `5h`, `3d`), and the `Waiting` fact in the panel shows the same text.
- Every other `ago` age (Open PRs, stuck since, stale since, `GitHub` in the top bar) reads `<n>d ago` from 24 hours, rounded down.
- An engineer's elapsed run time reads `<n>d <n>h` from 24 hours.

## Non-goals
- No server or model change, no layout or styling change, no change to `formatTime` or `formatDay`.

## Impact
- `assets/app.js`, README, page tests, one changelog fragment.
