## 1. Page polish
- [x] 1.1 Tests first: `tests/model.rs` (by_hand, closed), `tests/page/polish.test.mjs` at 390x844 and 1280x800
- [x] 1.2 Model: `today.by_hand`, `jobs[].closed`; snapshots
- [x] 1.3 Page: countdown once, failure text once, none vs ?, title fallback, footer, 12px labels, times, top band
- [x] 1.4 The fix-12 changelog fragment
- [x] 1.5 `openspec validate --all --strict` clean

## 2. Redesign: the model names each cause
- [x] 2.1 Model tests for every cause (records, config, scope, github, truncated, schedule) and by_hand under truncation
- [x] 2.2 Model: `Cause`, `up_next.claims_unknown_because`, `header.next_tick_cause`, `Next.cause`
- [x] 2.3 Page: render the cause, countdown back in the header, each reason once, page tests
- [x] 2.4 `openspec validate --all --strict` clean
