## Why
- The macOS test leg is the CI critical path: job 72, 44, 82, 146, 122, 121 s over the last 6 runs (median 102 s) against windows 56-78 s (median 74 s) and ubuntu 34-54 s. One run queued 522 s for a runner.
- 15 `powershell::` tests (`tests/install.rs`, `mod powershell`) run `install.ps1` under `pwsh` on the macOS leg. They take 11-95 s of summed test time per run (median about 40 s, slowest single test 1.7-16 s), a large share of a 16-77 s nextest step. ubuntu (`TEAM_WATCH_REQUIRE_PWSH=1`) and windows already run them, and the `run` module's shell installer tests still run on macOS.
- fix-1 moved the leg to `macos-26-intel` because `macos-latest` got no runner within 15 minutes. Apple silicon is worth a trial: its runners are faster per core.

## What Changes
- The macOS leg runs nextest with `-E 'not test(/^powershell::/)'`; ubuntu and windows run everything.
- The macOS leg is trialled on `macos-26` (Apple silicon), then `macos-15` if that never starts. Queue time per image is measured as job `startedAt` minus run `createdAt`. If neither starts within 15 minutes, the leg returns to `macos-26-intel` and the queue result is recorded in the PR and CHANGELOG.
- `tests/workflows.rs` fails if the powershell filter is missing from the macOS leg or present on another leg.

## Result
- `macos-26` and `macos-15` each got no runner within 15 minutes on one run, so the leg stays on `macos-26-intel`; the `powershell::` filter stays.

## Non-goals
- No self-hosted runner in this public repo.
- No test is deleted or weakened; the same tests still run on ubuntu and windows.

## Impact
- `.github/workflows/ci.yml` (owner merge), `tests/workflows.rs`, README line 111, CHANGELOG.
