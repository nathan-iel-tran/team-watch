## 1. Build reruns
- [x] 1.1 Tests first (`tests/buildinfo.rs`): the index is not watched; commits, resets, branch switches, packed refs and reftable (plain and linked worktree) change the watched paths
- [x] 1.2 `build.rs`: watch HEAD, the branch ref, packed-refs, the reftable stack and the common-dir reftable stack, never the index

## 2. Docs and gates
- [x] 2.1 README `--version` line and perf-25 changelog fragment state the index-only `-dirty` staleness
- [x] 2.2 `openspec validate --all --strict`, `cargo test --locked`, clippy, fmt
