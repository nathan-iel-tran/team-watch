## Why
- A Stuck card in the Engineers column wraps its text onto a second line and grows from 34 px to 72 px, which shifts the flow-line layout below it (issue 68).

## What Changes
- A Stuck card stays on one line: its text is cut with an ellipsis and the full text is in the title of the card's text.
- The height is the same as a plain card: 34 px on desktop, 44 px on a phone (the existing touch-target minimum).

## Non-goals
- No change to the height or wrapping of any other card, pill or row.
- No change to which jobs are marked Stuck or to the Stuck wording.

## Impact
- Page styles and `assets/app.js` (the `title`), `tests/page/stuckcard.test.mjs`, a changelog fragment.
