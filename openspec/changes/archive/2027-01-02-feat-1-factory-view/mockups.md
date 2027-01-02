# Mockups

The owner picked direction B, the flow line. The reference is `design/refs/flow-line.html` in this repo (open it in a browser); the original is on the owner's design canvas. Directions A (styled terminal) and C (repo lanes) stay on the canvas for reference and are not built.

What the artboard fixes, in words, for anyone building without the canvas open:

- Top bar: `team-watch` on the left; on the right `engineers 2 of 4`, `next tick 6:12` (mono), `GitHub 12s ago`.
- One horizontal 2 px line with five 16 px ring nodes, labels in 11 px tracked uppercase under each: You + chief, Dispatch, Engineers, Review, Shipped. The active station's node is filled tetsu.
- Above each node, its jobs as pills: a colour dot, `#<issue>` in mono, the short repo name. Dispatch shows the countdown in 24 px mono with "to next claim" under it. Engineers shows one card per slot (job, step from phase 2, blank until then, elapsed); idle slots are dashed outlines. Review shows its pill and `CI running · REVIEWED` under it.
- Below the line: a dashed U from Engineers back to Dispatch labelled `handoff · none` (half opacity when empty); a dashed drop from Engineers to the Chief answer node with `1 answered today`; a dashed vermillion line from Chief answer to the Needs you card, labelled `escalated`; a dashed drop from Shipped to Librarian with its last night; a bottom strip with the Miner and the legend.
- The Needs you card is the only vermillion element: border `#D06A4C`, label `#E8937A`, a tinted ground.
- Right panel, 290 px: repo and issue in mono, title at 16 px, a two-column list (Station, Step, Labels, Run, PR), and an "Open issue" or "Open PR" button at the bottom.
- Footer: `Needs you 1 · worker #301 failed: tests red` on the left, `Today 2 shipped · 1 failed · 1 answered` on the right.
