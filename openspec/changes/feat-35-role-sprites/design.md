## Context
Direction B (the flow line) is the page. The strip is a second, quiet row above it. Tokens, ink and the vermillion rule come from feat-1's design.md: vermillion stays for Needs you, so no default sprite uses a red.

## Decisions

### Sheet format
- `sheet.png`: 16 px cells, exactly 8 rows (128 px high) in the order chief, eng, designer, reviewer, security, mechanic, librarian, miner; width is a multiple of 16.
- `frames.json`: `{"<role>": {"idle": n, "working": n, "blocked": n, "done": n}, ...}`, all eight roles, all four states, each n at least 1. In a row the states follow in that order: a state starts at the column after the frames of the states before it. A row must fit in the sheet width.
- Default sheet: 10 columns (idle 2, working 4, blocked 2, done 2), 160x128, indexed PNG. Plain geometric figures with a 1 px dark outline so they read on both themes: chief a round figure with a crown bar, eng a square with an antenna, designer a diamond, reviewer a dome, security a shield, mechanic a cross, librarian a tall block, miner a triangle. One muted colour per role, none red.
- Generator: the `make_sprites` example (`cargo run --example make_sprites`) includes `scripts/sprites/draw.rs` and writes `assets/sprites/sheet.png` and `assets/sprites/frames.json`. `tests/sprites.rs` includes the same module and asserts the checked-in files equal its output. The PNG writer is hand-made (fixed-Huffman deflate with greedy matches, no dependency).

### Loading and validation (`src/sprites.rs`)
- `sprites.path` is read from `config.json` by the local collector every tick, like the other keys. A relative path is resolved against the config directory.
- Validation without a decoder: the file is a regular file of at most 1 MiB; PNG signature; chunk walk with a CRC check on every chunk, IHDR first, at least one IDAT (after a PLTE for an indexed sheet), IEND last, IHDR width a multiple of 16 and height 128, a legal bit depth, colour type, compression, filter and interlace; `frames.json` at most 64 KiB, parseable, complete, and every row fitting the width. The first failure becomes the reason: `<file>: <why>`.
- A failure keeps the default sheet active and records the reason; the model's `sprites.source` is `default` and `sprites.error` holds it. A readable `config.json` without `sprites.path` is the default with no error. An unreadable `config.json` is already reported by the config source and leaves the default with no extra error.
- A PNG whose chunks are sound but whose pixels a browser cannot decode is not caught here. The page probes the custom sheet with `Image.decode()`; on failure it draws the built-in sheet (`sprites.fallback`: `/sprites/default.png` live, a `data:` URI in a snapshot) and shows a `?` line with the reason.

### Serving
- The model carries `sprites.sheet`. Live: `/sprites/<rev>.png` where `rev` is the first 16 hex digits of the SHA-256 of the sheet bytes; the server answers only the active rev (404 otherwise), as a PNG, GET only, same Host check and headers as every route. The CSP stays `img-src 'self'`. A new sheet gets a new URL, so the page fetches it once and the global `no-store` cannot cause a refetch per tick.
- `--snapshot`: after the model is built, `sheet` is replaced by `data:image/png;base64,...` of the active sheet. `--once` keeps the URL form.

### Roles and counts (page)
Counts are jobs in the role's hands, taken from the model's stations:
- chief: intake plus chief answer.
- eng: engineer slots whose job has no other role label, plus Needs you jobs likewise.
- designer, security, mechanic: the same, for jobs labelled `role:design`, `role:security`, `role:mechanic`.
- reviewer: the review station.
- librarian, miner: 0; the sprite is done when `stations.<role>.today` is true, which the model sets when the last report's date is the host's today.
State: blocked when any job in the role's hands is stuck or is at Needs you; else working when the count is above 0; else done when the role has shipped work today (a Shipped job of its role, chief answers today, a librarian or miner report today); else idle. When a station feeding the role is unknown the badge reads `?` and its title carries the reason; the sprite state still follows the jobs that are known.

### Drawing
The strip is a grid: 4 columns at 390 px (two rows), 8 across from 600 px. A sprite is a 16 px cell scaled 3x (48 px) with `image-rendering: pixelated`. The sheet is a `background-image` set through a CSS variable with the CSSOM (no `style=` attribute, CSP `style-src` holds). Animation is `steps(n)` over `background-position-x` from the state's first frame to one past its last; idle runs slow (2.4 s), working fast (0.6 s). The idle "z" is an `::after` that drifts up and fades. No `prefers-reduced-motion` guard (house rule). The "!" and tick are light glyphs on a dark disc with a light ring, so they read on every sprite colour and a contrast checker can measure them.

A `?` line above the strip states the reason when the sheet failed, as text, not only a tooltip.

## Risks / Trade-offs
- Infinite animations never settle, so the page tests' "animations finished" helper ignores `.captains` animations.
- The role of a job comes from `role:*` labels only. Until do-no-work labels security and mechanic work that way, those two show 0. Stated in the README.
