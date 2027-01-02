## 1. CI
- [x] 1.1 `tests/workflows.rs`: the PR template workflow is pinned, hosted and calls the fleet workflow (red before the file exists); workflow-calling jobs are exempt from the timeout test
- [x] 1.2 `.github/workflows/pr-template.yml`

## 2. Docs and gates
- [x] 2.1 CHANGELOG chore-1
- [x] 2.2 `openspec validate chore-1-pr-template-check --strict` clean; `cargo test`, clippy, fmt
