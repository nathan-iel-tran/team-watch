## 1. CI
- [x] 1.1 `tests/workflows.rs`: the coverage job, the artifact and the enforcing fleet caller are pinned (red against the old workflow)
- [x] 1.2 `.github/workflows/ci.yml`: add the `coverage` and `diff-coverage` jobs

## 2. Docs and gates
- [x] 2.1 changelog fragment chore-8
- [x] 2.2 `openspec validate chore-8-diff-coverage --strict` clean; `cargo test`, clippy, fmt
- [ ] 2.3 PR proof: the check's real result on the PR, and a failing run on an untested branch
