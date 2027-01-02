## Why
- The built-in sheet `assets/sprites/sheet.png` is 20,734 bytes, of which 20,619 are one stored (uncompressed) deflate block of 20,608 bytes of scanlines. The same scanlines through zlib level 9 are 1,134 bytes, so about 94% of the file is avoidable.
- The sheet is embedded in the binary, served on every page load (about 10% of the roughly 193 KB a load transfers) and inlined as base64 in every `--snapshot` file (27,650 of 207,975 bytes with no sources).

## What Changes
- The generator's PNG writer (`scripts/sprites/draw.rs`) now compresses: one fixed-Huffman deflate block with greedy longest matches over the 32 KiB window, still with the zlib header and Adler-32 and still with no dependency. This replaces the feat-35 design note "The PNG writer is hand-made (stored deflate, no dependency)": it stays hand-made and dependency-free, but no longer stored.
- The checked-in `assets/sprites/sheet.png` is regenerated (`cargo run --example make_sprites`): 1,479 bytes, the same header, palette, transparency and pixels. Its URL rev changes with its bytes, so the `once` snapshots change.
- Tests: the sheet stays within 4,096 bytes; a small test-only inflate (no crate, nothing in the shipped binary) decodes the checked-in sheet and the writer's output on noise and runs, and the scanlines and Adler-32 must equal the drawing's.

## Non-goals
- No new dependency, not even a dev-dependency: the independent decoder is about 90 lines of test code, so `Cargo.toml` and `Cargo.lock` stay as they are.
- No 4-bit depth and no change to `src/sprites.rs` validation; custom sheets are unaffected.

## Impact
- `scripts/sprites/draw.rs`, `assets/sprites/sheet.png`, `tests/sprites.rs`, `tests/snapshots/it__once__*.snap`.
