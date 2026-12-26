## 1. Filter focus (issue 28)
- [x] 1.1 Page tests first (`tests/page/needs.test.mjs`): the issue's repro on the busy fixture at 390x844; focus returns to the selected job when the opener is gone (red before the fix)
- [x] 1.2 `assets/app.js`: `leaveFilter` falls back to the panel anchor before the board
- [x] 1.3 CHANGELOG entry fix-3
- [x] 1.4 `openspec validate fix-3-filter-focus-selected-job --strict` clean
