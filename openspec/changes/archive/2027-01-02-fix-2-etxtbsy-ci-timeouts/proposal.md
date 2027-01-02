## Why
- Issue #27: tests that write a fake executable and run it in the same process fail intermittently with `ETXTBSY` ("text file busy"). A thread that forks while another thread holds the script's write descriptor hands that descriptor to its child, and the kernel refuses to exec the script until the child has exec'd. It was seen on CI as `ExecutableFileBusy` in `tests/launch.rs` (fixed there with a mutex) and earlier as a `tests/once.rs` timing flake. `tests/runner.rs`, `tests/sources.rs`, `tests/board.rs` and `tests/collectors.rs` run scripts from parallel test threads with no serialisation, and `tests/binary.rs` and `tests/once.rs` write scripts the spawned `team-watch` runs moments later.
- The pipeline review found no `timeout-minutes` on any CI job, so a hung job holds a runner for the 6 hour default. Windows `cargo test` once ran for 10 minutes on a hung test before it finished (run 51566883200, about 70 s now).

## What Changes
- Test fakes stop being written as executables. One shared helper (`tests/common/mod.rs`) writes the fake's body to a plain data file (`<name>.body`) and symlinks `<name>` to one checked-in executable shim (`tests/common/fake.sh`) that runs the body with `/bin/bash`. No test process ever holds a write descriptor on a file it then executes, so the race cannot occur, whichever thread forks and whenever.
- A stress test (`tests/fake_scripts.rs`) runs many fakes from parallel threads while other threads fork, and fails on any `ETXTBSY`.
- Every CI job gets `timeout-minutes`, set from the longest recent runs (ubuntu test 82 s, macOS test 286 s, windows about 130 s on average, page tests 79 s, gitleaks and public-safety under 10 s): 5 for the ubuntu test and the page tests, 12 for the macOS test, 10 for windows, 3 for gitleaks and the public-safety scan. `tests/workflows.rs` fails when a job in any workflow has none.

## Non-goals
- No change to what team-watch does: it still writes nothing, runs no `claude` and reads no logs. No `src/` change.
- No retry on `ETXTBSY` in the test code or the command runner: a retry would hide the cause.
- No change to the page tests, the installers or the CI steps themselves. The page tests write executables from Node, but each test file is its own process with synchronous writes, so no thread can fork while a write is open.

## Impact
- Tests only, plus `timeout-minutes` lines in `.github/workflows/ci.yml`. A job that now exceeds its timeout fails instead of hanging; a PR that adds a job must give it `timeout-minutes` or `tests/workflows.rs` fails.
- Fakes run as `bash <name>.body`, so `$0` inside a fake is the body path. No test reads `$0`.
