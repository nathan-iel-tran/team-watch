## Why
- With no `team-*` command on PATH every `?` source reads `team-status could not start: No such file or directory (os error 2)`, which does not say the do-no-work team is not installed (issue 96).

## What Changes
- `Runner` keeps "not found" apart from other spawn failures. A missing `team-*` program reads `<program> is not on PATH, so the do-no-work team is not installed on this machine`; any other missing program reads `<program> is not on PATH`.
- Every other spawn failure keeps `<program> could not start: <os error>`.
- `spawn_session` shares the same handling.

## Non-goals
- No page layout, styling or copy change other than the reason string.
- No single board-level banner.
- No other way of detecting the team install.

## Impact
- `src/runner.rs`, `tests/runner.rs`, `tests/collectors.rs`, a changelog fragment.
