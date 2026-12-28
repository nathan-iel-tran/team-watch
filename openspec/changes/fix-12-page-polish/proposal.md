## Why
- The page repeats itself: the dispatch countdown shows three times, a failed source's reason up to four times, and the footer repeats a Needs you reason. An empty station reads like a failed one, a title-less Needs you row says nothing, "0 shipped" hides hand merges, times show seconds from the browser's clock, and the flow line sits under a tall empty band. Issues #64, #66, #67, #69, #70, #71.

## What Changes
- The countdown shows once, in the header, on every panel view; Up next and Dispatch drop it.
- A source's failure text shows once, in the notes banner; every other place points to it.
- The model names the cause of each unknown it produces (`up_next.claims_unknown_because`, `header.next_tick_cause`, `up_next.librarian|miner.cause`: records, config, scope, github, truncated, schedule). The page renders that cause and never infers it.
- `today.by_hand` is `null` when a GitHub search hit its result limit.
- A Needs you row with no title says `closed` (the board lists the issue closed) or `title unavailable`; the footer says the same. The footer no longer repeats a reason or question.
- An empty, healthy station says `none`; a failed one keeps `?`.
- Uppercase labels are 12px.
- The footer's Today line adds `n merged by hand` (`?` while GitHub is unknown). The model gains `today.by_hand` and `jobs[].closed`.
- Times drop seconds and the "today" test uses the model's `now`.
- The flow line's top band shrinks to its content.

## Non-goals
- No change to layout, palette, type, sprites, or to #65 and #68.

## Impact
- `assets/`, `src/model.rs`, `tests/model.rs`, snapshots, page tests, a changelog fragment.
