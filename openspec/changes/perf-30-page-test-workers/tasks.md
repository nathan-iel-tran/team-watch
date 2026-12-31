## 1. Shard the page tests
- [x] 1.1 Split `tests/page/chat.test.mjs` into four files and a helper with the same 36 test names and unchanged bodies
- [x] 1.2 `package.json`: `test` as on main (a 6-worker flag was tried and removed)
- [x] 1.3 `tests/workflows.rs` first: shard list is `1..=N`, N is the test command's denominator, flag before pattern, merge reads every shard, `jslcov` once before the join
- [x] 1.4 `ci.yml`: `page-tests` matrix of 3 shards uploading `coverage-v8-<n>`; `merge-coverage` checks out, installs node, gathers the shards, runs `jslcov`, joins
- [x] 1.5 README CI paragraph

## 2. Proof
- [ ] 2.1 Test counts over the 3 shards add up to 410 with 0 fail and every file runs in one shard
- [ ] 2.2 Merged JS lcov matches an unsharded run by file, line set and covered lines
- [ ] 2.3 Five or more CI runs on the final head: per-shard "Page tests" seconds, job seconds, merge-coverage seconds, workflow wall time, failed tests
- [ ] 2.4 `openspec validate perf-30-page-test-workers --strict`, `openspec validate --all --strict`
