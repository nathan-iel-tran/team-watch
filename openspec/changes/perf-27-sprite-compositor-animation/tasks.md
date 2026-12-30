## 1. Compositor sprite animation
- [x] 1.1 Tests first: `tests/page/captains.test.mjs` (right frame at the right time per state, only `transform` and `opacity` animate under `.captains`, paused while disconnected)
- [x] 1.2 `assets/app.js`: a `.cell` span in each sprite
- [x] 1.3 `assets/app.css`: frame strip on `.cell::before`, stepped with `transform`
- [x] 1.4 Before and after screenshots in `docs/screenshots/perf-27/`
- [x] 1.5 The perf-27 changelog fragment
- [x] 1.6 `openspec validate perf-27-sprite-compositor-animation --strict` clean
