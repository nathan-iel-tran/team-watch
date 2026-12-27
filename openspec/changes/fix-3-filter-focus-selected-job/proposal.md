## Why
- Issue #28: leaving the repo filter with `Esc` must not drop keyboard focus to the page body, so the next `Tab` does not restart at the first job (WCAG 2.4.3). feat-2 returns focus to the control that had it when the box opened (verified again on the busy fixture at 390x844: `Tab` six times, `/`, `app`, `Esc`, `Tab`). One case in the issue's done-when is open: when that control is gone (a live update removed the job while the box was open) focus lands on the board, not on the selected job.

## What Changes
- `leaveFilter` in `assets/app.js` falls back to the control the open panel is anchored to (the selected job's pill or its `+<n>`, an open list's `+<n>`, or the `Keys` button in the keys view) before the board, only when the opener was a control that no longer exists.
- Page tests in `tests/page/needs.test.mjs`: the issue's repro on the busy fixture at 390x844, and the gone-opener case on a live page.

## Non-goals
- No change when the opener was the board or the `Filter` button, or when nothing is selected: focus still goes to the opener, else the board.

## Impact
- `assets/app.js` only, one expression. No model, route or key change.
