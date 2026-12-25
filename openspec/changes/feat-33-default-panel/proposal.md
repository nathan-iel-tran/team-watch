## Why
- Issue #33: the detail panel with nothing selected listed source status, which tells the owner nothing to act on. The owner picked direction A, Up next.

## What Changes
- The model gains `up_next`: `free_slots`, `claims` (the jobs the next dispatcher tick claims, in dispatch's pick order, each `new` or `resume`; null when the queue cannot be known), `skipped` (ready issues dispatch will pass over, with the reason), and `librarian` and `miner` next run times from `team-schedule next` (a time, or null with the reason).
- With nothing selected the panel shows the countdown to the next claim, the free slots, the next claims up to the free slot count, the skipped issues, and the librarian and miner next runs. Failed sources and record warnings are listed only when present. An unknown queue says so with the source error and is never drawn as empty.

## Non-goals
- No change to the flow line, the footer counts or the selected-job panel.
- team-watch still writes nothing and runs no `claude`.

## Impact
- Model JSON gains `up_next`; no field is renamed or removed.
