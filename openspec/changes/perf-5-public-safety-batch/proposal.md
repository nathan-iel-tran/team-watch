## Why
- Speed pass of 26 Dec: the public-safety scan runs four times per CI run (its own job, and `tests/public_safety.rs` `repo_design_refs_and_tracked_files_are_clean` on ubuntu, macOS and windows). On macOS Intel that one test takes 15 to 18 s and is the slowest test of the nextest run.
- Locally a scan of the repo takes a median 3.59 s, almost all of it starting processes: about 16 `grep`s per file over about 100 files.

## What Changes
- Each of the eight checks runs one `grep -H` over every file and walks the hits in bash. The findings, their wording and their per-file order do not change.
- The scan fails with a message when `grep` exits with an error (it was ignored before), when it prints a line for no scanned file, when a file name holds a colon (the `file:line:match` output cannot carry one) and when a tracked file is named `-` (grep reads that as standard input, a hole the old script had too).

## Non-goals
- No pattern, allow list or file selection changes. The duplicate runs stay: they are gates on each OS.

## Impact
- `scripts/public-safety-scan.sh`, `tests/public_safety.rs`.
