## Why
- perf-25: `build.rs` watched the git index, so `git status` and `git add` (which refresh the index) recompiled the crate for no change in the build string's hash.

## What Changes
- The build script reruns when HEAD, the branch ref, packed-refs or the reftable stack changes, including the common-dir reftable stack of a linked worktree. It no longer reruns on index changes.
- This supersedes task 1.2 of the unarchived `feat-37-build-commit`, which listed the index as a rerun trigger; that change is left as written.

## Trade-off
- An index-only change (`git add` of an edit to a build input, or `git add` of a new file) does not rerun the build script on its own. The `-dirty` suffix can then be stale until a build input file changes (edits to `src`, `assets`, `Cargo.toml` and `Cargo.lock` already rerun it) or a commit, checkout or reset happens. Staging a file that was already edited does not change the work tree, so a stale `-dirty` after an index-only change is accepted.

## Non-goals
- No change to the build string format, `--version` or the footer.

## Impact
- Fewer recompiles; no new dependency.
