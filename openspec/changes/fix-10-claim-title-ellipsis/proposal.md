## Why
- A long issue title in an Up next claim row is clipped with no sign that text is missing, and the cut can land mid-word, so the row reads as a different, shorter title.

## What Changes
- The claim title in an Up next row truncates with a visible ellipsis on one line. The rank stays fully visible at every width.

## Non-goals
- No change to which claims are listed, their order or the countdown.
- No tooltip or expand-on-click for the full title.

## Impact
- Page styles for the Up next claim row, `tests/page/upnext.test.mjs`, a changelog fragment.
