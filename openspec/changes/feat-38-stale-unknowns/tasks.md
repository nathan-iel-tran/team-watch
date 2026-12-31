## 1. Model
- [x] 1.1 Tests first (`tests/model.rs`): last good intake and needs you jobs survive a failed refresh with `stale_since`; live data wins; never fetched holds none
- [x] 1.2 `src/model.rs`: second pass over the last good values, merged into intake and needs you

## 2. Page
- [x] 2.1 Test first (`tests/page/stale.test.mjs`): stale jobs render under `?` with a stale mark and age
- [x] 2.2 `assets/app.js`: draw `stale_since`

## 3. Docs and gates
- [x] 3.1 The feat-38 changelog fragment
- [x] 3.2 `openspec validate --all --strict`, `cargo test`, clippy, fmt, `npm test`
