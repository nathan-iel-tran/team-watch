## Why
- Issue #35: the flow line shows jobs but not who holds them. The owner wants a captains strip, one small animated card per role, above the line, and a way to swap the art without a rebuild. #33 (the Up next panel) merged as PR #36, so `assets/app.js` is free to edit.

## What Changes
- A captains strip above the flow line: one card per role in the order chief, eng, designer, reviewer, security, mechanic, librarian, miner. Each card has a sprite, the role name and a count badge (jobs in that role's hands). The sprite shows one of four states: idle (asleep: slow breathing and a drifting "z"), working, blocked and done. Blocked and done draw a "!" and a tick with a dark outline so they read on any sprite colour.
- Sprites are animated with CSS `steps()` from a sheet: 16x16 cells, one row per role in the order above, columns are frames. A `frames.json` beside the sheet gives the frame count per state per role.
- team-watch ships a default sheet of plain geometric figures, one colour per role, and its `frames.json`. A checked-in generator (`examples/make_sprites.rs`) writes both; a test fails when the files differ from its output.
- `config.json` gains `sprites.path`: a directory holding `sheet.png` and `frames.json`. When set and valid it replaces the default. A missing or bad sheet shows the default and a `?` with the reason, never a blank strip.
- The model gains `sprites` (`source`, `error`, `sheet`, `cols`, `frames`). The live server serves the active sheet at `/sprites/<rev>.png`; `--snapshot` inlines it as a `data:` URI because the snapshot CSP allows `img-src data:` only.
- Role counts and states are derived on the page from the model's stations (see design.md). The flow line keeps its layout.

## Non-goals
- No change to the flow line, the footer counts, the detail panel or any station rule.
- No new data source: no new field from `team-status`, GitHub or the run records.
- The cards are not controls: no selection, focus stop or filter.
- team-watch still writes nothing, runs no `claude` and reads no logs. It reads two more files, the sheet and `frames.json`, read-only, from the directory the owner names.

## Impact
- Model JSON gains `sprites`; no field is renamed or removed. `--once` snapshots are refreshed.
- `config.json` gains one read key, `sprites.path`. A bad value never changes an exit status: it is shown on the page and printed to stderr by `--snapshot`.
- No new dependency.
