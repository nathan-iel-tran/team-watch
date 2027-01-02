## 1. Batched scan
- [x] 1.1 Tests first (`tests/public_safety.rs`): findings across several files come out per file in file order (passes on the old script too); a file name with a colon, a file named `-`, a grep error and stray grep output each fail the scan
- [x] 1.2 `scripts/public-safety-scan.sh`: one `grep -H` per check over every file; a `grep` error or a colon file name fails the scan
- [x] 1.3 Old and new script give byte-identical output on the repo, on a corpus of bad and allowed strings and on the repo's `tests`, `docs`, `design`, `assets`, `openspec` and `src` as scan roots

## 2. Docs and gates
- [x] 2.1 CHANGELOG perf-5
- [x] 2.2 Before and after timings (n = 5, same machine) in the PR proof
- [x] 2.3 `openspec validate perf-5-public-safety-batch --strict` clean; `cargo test`, clippy, fmt
