## 1. Compressed writer
- [x] 1.1 Tests first (`tests/sprites.rs`): sheet at most 4,096 bytes; a test-only inflate decodes the checked-in sheet to the drawn scanlines with a valid Adler-32; the writer round-trips noise and runs
- [x] 1.2 `scripts/sprites/draw.rs`: fixed-Huffman deflate with longest matches; `scanlines()` split out of `sheet()`
- [x] 1.3 Regenerate `assets/sprites/sheet.png`; its palette, chunks and inflated scanlines equal the old file's
- [x] 1.4 Update the three `once` snapshots (new sheet rev)

## 2. Docs and gates
- [x] 2.1 Changelog fragment `changelog.d/perf-26.md`
- [x] 2.2 Before and after sizes in the PR proof
- [x] 2.3 `openspec validate perf-26-compress-sprite-sheet --strict` clean; `cargo test`, clippy, fmt, page tests
