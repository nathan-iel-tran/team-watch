## Why
- The captains strip animates each of the 8 sprites with `background-position-x`, which cannot run on the compositor. An idle page recalculates style about 60 times a second (about 1,650 to 1,840 recalcs per 30 s, measured on the `healthy` fixture) although a sprite changes frame only 2 to 10 times a second.

## What Changes
- Each sprite holds a clipped cell whose `::before` carries the row of frames and steps across it with `transform: translateX(...)`, so the frame stepping runs on the compositor.
- Same frames, same step timing per state, same `image-rendering: pixelated`, same pause while disconnected.

## Non-goals
- No change to the sprite sheet, `frames.json`, `sprites.path`, the fallback sheet or the `z` and mark overlays.
- No pausing, slowing or gating of the animation.

## Impact
- `assets/app.css`, `assets/app.js` (one extra span in each sprite), `tests/page/captains.test.mjs`, before and after screenshots, a changelog fragment.
