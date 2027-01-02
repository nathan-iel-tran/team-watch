## 1. Fragments
- [x] 1.1 `tests/layout.rs`: every file in `changelog.d/` other than `README.md` is `<type>-<N>.md` with one non-empty line that does not start with its ID (red before the fragment convention exists)
- [x] 1.2 the README and the chore-2 fragment in `changelog.d/`, a note under `## Unreleased` in `CHANGELOG.md`

## 2. Stale docs
- [x] 2.1 `CLAUDE.md`, `README.md`, `openspec/config.yaml`: fragments, `openspec validate --all --strict`, new-change rule, ID scheme, real layout paths
- [x] 2.2 `openspec validate --all --strict` clean; `cargo test`, clippy, fmt
