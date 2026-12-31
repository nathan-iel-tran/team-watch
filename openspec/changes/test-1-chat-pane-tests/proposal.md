## Why
- The final review of the chat panel left four findings (issue 91): behaviours in `assets/chat.js` that no page test fails without: the stderr tail of an exit, the turn filter in `adopt`, the Stop button's disabled terms, and focus, tool-name reset and Content-Type handling.

## What Changes
- New page tests in `tests/page/chatpane.test.mjs`, each shown to fail when the behaviour it covers is removed:
  - an exit shows its stderr tail in a `pre`, and adds none when stderr is empty;
  - a turn another pane started while this pane's start request is pending never shows;
  - Stop is disabled while a start is pending and while a stop is in flight;
  - closing with the button or Escape puts focus back on the Chat button;
  - tool names do not carry over from one turn to the next;
  - only requests with a body send a Content-Type.

## Non-goals
- No change to `assets/chat.js` or any runtime code.

## Impact
- `tests/page/chatpane.test.mjs`, a changelog fragment.
