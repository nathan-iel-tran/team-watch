## Why
- The CI "Page tests" step took a median 66 s over the last 5 runs on main (66, 83, 55, 57, 67 s). `node --test` runs one file per core minus one, so 3 at a time on the 4 vCPU runner, and those 3 workers are always busy.
- Raising the workers to 6 on the same runner was tried and gave nothing: the step took 84, 50 and 84 s on three attempts of one run. The summed time of all tests rose from 149-221 s on 3 workers to 246-424 s on 6, so the 4 vCPUs were already saturated. Hosted runners also come in a fast and a slow kind (about 55-67 s and 80-84 s for the same work).
- More cores are needed, not more workers. Total test work stays the same; the gain comes from two extra runners.
- The unsplit chat file takes 28 s or more alone, so it is split to keep any one file from setting the floor.

## What Changes
- The `page-tests` job becomes a matrix of 3 shards (`fail-fast: false`) and each runs `node --test --test-shard=<n>/3 "tests/page/*.test.mjs"`. The flag comes before the pattern: node reads an option placed after the pattern as a file argument and ignores it. `npm test` is unchanged and still runs every file.
- Each shard uploads its raw V8 coverage files as `coverage-v8-<n>`. `merge-coverage` checks out the repo, installs node, copies every shard's files into one directory, runs `tests/page/jslcov.mjs` once over them and joins the result with the Rust lcov. `jslcov.mjs` fails when an asset has no coverage and per-shard lcov files would repeat `SF` records, so it is not run per shard.
- `tests/page/chat.test.mjs` is split into `chat-access`, `chat-input`, `chat-stop` and `chat-turns` `.test.mjs` plus `chat.helpers.mjs`. Test names and bodies are unchanged: 36 chat tests before and after.
- `tests/workflows.rs` pins the shard list as exactly `1..=N` with N the denominator of the test command, and that merge-coverage reads every shard before `jslcov` runs.

## Non-goals
- No change to any assertion, timeout or wait, and no retry or skip. No change to the page, the server or `jslcov.mjs`.

## Impact
- Runner time: two more jobs each install the toolchain cache, build and install node packages, so the summed page-tests and merge-coverage job seconds rise; the wall time of the workflow is what falls.
- `.github/workflows/ci.yml` (page-tests, merge-coverage), `tests/workflows.rs`, `tests/page/chat*.mjs`, `README.md`, a changelog fragment. Rolling back is reverting the PR.
