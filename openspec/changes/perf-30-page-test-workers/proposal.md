## Why
- The CI "Page tests" step took a median 66 s over the last 5 runs on main (66, 83, 55, 57, 67 s). `node --test` runs one file per core minus one, so 3 at a time on the 4 vCPU runner, and the top-level suites add up to about 178 s, so all 3 workers are always busy.
- The files mostly wait: six of them used 2.3 to 3.4 s of CPU each (browser included) against 5.5 to 11.9 s of wall. The chat file alone ran 28 s in CI, serially, so it sets the floor once more files run at once.
- A split of that file without more workers gained nothing in CI (closed PR #98); more workers without the split cannot go below the chat file's 28 s. The two changes go together.

## What Changes
- `npm test` passes `--test-concurrency=6` to `node --test`.
- `tests/page/chat.test.mjs` is split into `chat-access`, `chat-input`, `chat-stop` and `chat-turns` `.test.mjs` plus `chat.helpers.mjs`. Test names and bodies are unchanged: 36 chat tests before and after.

## Non-goals
- No change to `.github/workflows/ci.yml`, to any assertion, timeout or wait, and no retry or skip.
- No change to the page, the server or the other page-test files.

## Impact
- `package.json`, `tests/page/chat*.mjs`, a changelog fragment. Rolling back is reverting the PR.
