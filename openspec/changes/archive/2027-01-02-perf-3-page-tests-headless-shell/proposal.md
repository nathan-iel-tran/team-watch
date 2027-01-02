## Why
- Speed pass of 26 Dec: across the last 13 CI runs the page-tests job is a median 80 s and its `npm test` step 57 s. That makes it the second longest job after the macOS test.
- Each of the 250 page tests opens a fresh browser context. Against the same suite on the dev machine, full Chrome (the `chrome` channel CI uses now) took a median 35.2 s and Chromium's headless shell 23.9 s (n=3 each, all 250 passing on both).

## What Changes
- The page-tests job installs Chromium's headless shell with `npx playwright-core install --only-shell chromium`. That is the exact build the locked `playwright-core` names. The job points `TEAM_WATCH_CHROME` at it and prints its version.
- `~/.cache/ms-playwright` is cached under a key built from `package-lock.json`. A new `playwright-core` means a new key and a fresh download, so the cache can never serve a browser from another version.
- `tests/workflows.rs` fails if the cache key loses the lockfile hash or the steps fall out of order.

## Non-goals
- No change to any page test, the page, or `tests/page/browser.mjs`. Locally the tests still default to the installed Chrome.
- team-watch still writes nothing, runs no `claude` and reads no logs.

## Impact
- `.github/workflows/ci.yml` (owner merge), `tests/workflows.rs`, README.
- The page tests run on the same Blink engine as before, but in the headless shell, not the full Chrome binary. The owner decides whether CI still needs full Chrome.
