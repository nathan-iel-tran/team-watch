## Why
- The `sprites::` tests took 8.2 s of user CPU in the debug `it` binary (median of 3), about 8% of the binary. Two causes: the test's inflate helper re-counted and re-scanned the 288 code lengths for every bit it read, and `draw::zlib` compared candidate matches one byte at a time, 1024 candidates of 258 bytes for every step of a 100 KB zero run.

## What Changes
- `tests/sprites.rs`: the inflate helper builds its canonical Huffman tables once and decodes from them.
- `scripts/sprites/draw.rs`: `run_at` compares eight bytes at a time. The candidate cap, the window and the match choice are unchanged, so `zlib` output is byte-identical.

## Non-goals
- No change to served code, to the sheet the generator writes, or to what any test asserts.

## Impact
- `tests/sprites.rs`, `scripts/sprites/draw.rs`, a changelog fragment.
