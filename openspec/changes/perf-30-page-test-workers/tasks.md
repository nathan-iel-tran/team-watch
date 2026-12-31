## 1. Split and raise the worker count
- [x] 1.1 Split `tests/page/chat.test.mjs` into four files and a helper with the same 36 test names and unchanged bodies
- [x] 1.2 `package.json`: `npm test` passes `--test-concurrency=6`

## 2. Proof
- [ ] 2.1 Five or more CI runs on the final head: "Page tests" step seconds, job seconds and any failed test, against the 66 s median on main
- [ ] 2.2 `openspec validate perf-30-page-test-workers --strict`, `openspec validate --all --strict`
