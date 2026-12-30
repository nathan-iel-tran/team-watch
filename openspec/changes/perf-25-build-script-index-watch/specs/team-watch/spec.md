## ADDED Requirements

### Requirement: Build commit rerun triggers
The build script SHALL rerun when HEAD, the current branch ref, packed-refs or the reftable stack (including the common-dir reftable stack of a linked worktree) changes, and SHALL NOT rerun because the git index changed. A build whose only change since the last run is an index update MAY keep a stale `-dirty` suffix until a build input file changes or the commit changes.

#### Scenario: Commit reruns the build
- **WHEN** a commit, checkout, reset or amend moves HEAD or its branch ref, in a plain or linked worktree, with loose, packed or reftable refs
- **THEN** the watched git paths change and the build string is recomputed

#### Scenario: Index refresh does not rerun
- **WHEN** `git status` or `git add` updates only the index
- **THEN** the index is not among the watched paths and the crate is not rebuilt

#### Scenario: Index-only dirty staleness
- **WHEN** the only change is staging an edit already present in the work tree
- **THEN** the build string may keep its previous `-dirty` state until a build input file changes or the commit changes
