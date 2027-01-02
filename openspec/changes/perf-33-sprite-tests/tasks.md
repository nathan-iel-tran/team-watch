## 1. Speed
- [x] 1.1 Inflate helper in `tests/sprites.rs` decodes from tables built once
- [x] 1.2 `run_at` in `scripts/sprites/draw.rs` compares eight bytes at a time; `zlib` output is byte-identical on empty, one byte, window-edge repeats, zero runs and noise
- [x] 1.3 Changelog fragment `perf-33.md`
- [x] 1.4 `openspec validate perf-33-sprite-tests --strict` clean
