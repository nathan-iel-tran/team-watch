## 1. Build string
- [x] 1.1 Tests first (`tests/binary.rs`): `--version` names the short hash of `git rev-parse --short HEAD`, or the unknown marker when there is no git checkout
- [x] 1.2 `build.rs`: `TEAM_WATCH_BUILD`, rerun when HEAD, the index, the branch ref or packed-refs changes (only paths that exist; git never takes optional locks)
- [x] 1.3 `src/main.rs`: `--version` prints it

## 2. Footer
- [x] 2.1 Tests first (`tests/server.rs`, `tests/binary.rs`): the served `/` and a snapshot carry the build string in the footer
- [x] 2.2 `assets/index.html` slot, `src/page.rs` fills it, `src/server.rs` serves it

## 3. Docs and gates
- [x] 3.1 README flags line and the feat-37 changelog fragment
- [x] 3.2 `openspec validate --all --strict`, `cargo test`, clippy, fmt
