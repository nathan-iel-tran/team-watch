## Why
- The 25 Dec product review found the page does not answer "what needs me" or "what is stuck", which is its whole job for the owner. At 390 px the Needs you box starts one full screen down, the count sits only in the footer, and the tab title is a fixed `team-watch`.
- A Needs you row shows the repo and the label name twice (`needs-human`, `question`). The issue title is already in the model and the engineer's own question is in the run record, but `Record` drops it. Needs you also hides everything past 4 rows behind `+n`.
- A dead engineer (`process gone`), a run far past `max_run_minutes` and a PR whose CI failed all read as the same grey text as a healthy run, and no pill shows an age.
- Issue #28: `Esc` in the filter box drops focus to the document body.

## What Changes
- The top bar leads with `Needs you <n>` (vermillion when above zero, `≥n ?` when unknown) and a quiet `Stuck <n>` when above zero. `document.title` reads `(<n>) team-watch` while anything needs the owner.
- `Record` and `Job` carry the engineer's `question`. A Needs you row is the pill, the issue title on one line and the question (else the record's reason) on up to two. The label-name fallback reason is gone; `failed` and `blocked` keep their status word as the reason. Needs you shows every job, never `+n`. The footer names the first job by title.
- `config.json`'s `max_run_minutes` is read (default 90, as do-no-work). The model marks a job `stuck` with a kind and the time it began: `process_gone` and `overrun` on an engineer slot, `ci_failed` at review. `header.stuck` counts them. The page draws a stuck card or caption in full ink with a `Stuck` tag, the reason and its age; the detail panel adds a Stuck and a Question row.
- `Esc` (and `Enter`) in the filter box returns focus to what had focus when the box opened: the `Filter` button, a job, or the board.

## Non-goals
- No sprites or layout B, no new default panel, no use of open PR labels, librarian or miner counts, or chief escalations (review items 4 and 5): listed as follow-ups.
- No repaint or SSE change.
- No new stuck kinds beyond the three named (no ready-for-N-ticks, no claimed-with-no-run age).
- team-watch still writes nothing, runs no `claude` and reads no logs. The question comes from the run record that `team-status --json` already prints.

## Impact
- Model JSON gains `jobs[].question`, `jobs[].stuck` (both omitted when empty), `header.stuck`, and `needs_you_first.title`. The `reason` of a label-driven Needs you job is now null instead of the label name. The public feed that maps `--once` keeps working: no field is renamed.
- `config.json` gains one read key; a `max_run_minutes` of 0 is a config error.
