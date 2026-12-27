## 1. Scoped searches, closed issues
- [x] 1.1 Tests first: `tests/board.rs` (searches built from scope repos, closed alias, no call without repos), `tests/model.rs` (closed record absent from Needs you, long run with a gone process stays Stuck), `tests/collectors.rs` (scope read before the owners)
- [x] 1.2 `src/sources.rs`: scoped queries and the closed alias; `src/collect.rs`: scope first, then one call per owner
- [x] 1.3 `src/model.rs`: drop closed-issue records from Needs you
- [x] 1.4 README cost and stuck sections, the fix-9 changelog fragment
- [x] 1.5 `openspec validate fix-9-scoped-search --strict` clean
