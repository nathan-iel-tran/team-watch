## 1. CI
- [x] 1.1 `tests/workflows.rs`: the macOS leg filters out `powershell::` tests and no other leg does (red against the old workflow)
- [ ] 1.2 `.github/workflows/ci.yml`: filter on the macOS leg
- [ ] 1.3 Trial `macos-26`, then `macos-15`: queue time per image, at least 3 runs of the one that starts; keep or revert to `macos-26-intel`

## 2. Docs and gates
- [ ] 2.1 README line 111 and CHANGELOG perf-23
- [ ] 2.2 PR proof table: before and after per image, queue included
- [ ] 2.3 `openspec validate perf-23-macos-leg --strict` clean; `cargo test`, clippy, fmt
