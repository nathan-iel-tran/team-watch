## Why
- On a 390x844 phone with Needs you above 0, the Needs you section starts near y=680: below the two-row captains strip (about 200 px) and five empty stations, and its second row is below the fold. The one thing the owner must act on is the least visible.
- The Needs you reason is clamped to 2 lines (`.need .reason`), which cuts the instruction off (for example "close the issue").

## What Changes
- On a phone (under 600 px), when Needs you holds at least one job, Needs you is drawn first on the board, above the captains strip and the stations. With none it keeps its place in the flow line.
- On a phone the captains strip is one horizontally scrollable row of eight cards instead of two rows of four.
- The Needs you reason is shown in full at every width.
- Desktop and tablet layout is otherwise unchanged.

## Non-goals
- No change to the model, the stations, the detail panel, the footer or the top bar.
- No reordering of any other station.

## Impact
- `assets/app.css` only for layout; `assets/app.js` only if the hot state cannot be selected in CSS.
- No new dependency, no model field.
