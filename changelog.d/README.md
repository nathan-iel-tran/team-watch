# Changelog fragments

A PR never edits `CHANGELOG.md` (only the release fold does). Each change adds one file, `changelog.d/<type-N>.md`, where `<type-N>` is the change ID (`feat-36`, `fix-9`, `perf-24`, `chore-3`).

- The file holds exactly one non-empty markdown line: the description, without the ID.
- `<type>` is lower-case letters, `<N>` is the highest existing number for that type across `CHANGELOG.md` and the files here, plus 1; gaps such as perf-13..20 and feat-3..32 are never reused. Check open branches and worktrees named `<type-N>-<slug>` too; a branch name reserves its ID. Existing IDs are mixed and are never renumbered.
- `tests/layout.rs` fails on a misnamed file, a file with no line or more than one, or a line that is a list item (`- `, `* `, `+ `, `1. `) or starts with its own ID (any case, with or without markdown emphasis, brackets or parentheses) or with another ID used as a label (`fix-2: x`, `[fix-2] x`, a bare `fix-2`). A different ID followed by a space and prose (`fix-10 regression guard`) is accepted. It does not check that a PR leaves `CHANGELOG.md` alone; that rule is in `CLAUDE.md`. `<N>` has no leading zero.
- At release, fold the fragments into `CHANGELOG.md` under the new version, each line prefixed `- <type-N>: `, then delete the fragments.
