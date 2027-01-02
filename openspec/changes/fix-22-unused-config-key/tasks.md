## 1. Ignore the unused key
- [x] 1.1 Tests first: `tests/state.rs` (string-valued `dispatch_every_minutes` is ignored, bad `concurrency` still fails naming the file), `tests/once.rs` (`--once` exits 0 with the string value)
- [x] 1.2 `src/sources.rs`: remove the field and `default_every`
- [x] 1.3 README line, the fix-22 changelog fragment
- [x] 1.4 `openspec validate fix-22-unused-config-key --strict` clean
