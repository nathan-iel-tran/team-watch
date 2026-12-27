# Changelog fragments

A PR never edits `CHANGELOG.md` (only the release fold does). Each change adds one file, `changelog.d/<type-N>.md`, where `<type-N>` is the change ID (`feat-36`, `fix-9`, `perf-24`, `chore-3`).

- The file holds exactly one non-empty markdown line: the description, without the ID.
- `<type>` is lower-case letters, `<N>` is the next free number for that type across `CHANGELOG.md` and the files here. Check open branches and worktrees named `<type-N>-<slug>` too; a branch name reserves its ID. Existing IDs are mixed and are never renumbered.
- `tests/layout.rs` fails on a misnamed file, a file with no line or more than one, or a line that is a bullet (`- `, `* `) or starts with its ID (any case, with or without markdown emphasis). It does not check that a PR leaves `CHANGELOG.md` alone; that rule is in `CLAUDE.md`. `<N>` has no leading zero.
- At release, fold the fragments into `CHANGELOG.md` under the new version, each line prefixed `- <type-N>: `, then delete the fragments.
