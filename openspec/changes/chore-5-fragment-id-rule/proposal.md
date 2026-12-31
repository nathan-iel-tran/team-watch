## Why
- chore-2 review (PR #58) left two gaps: the ID rule says "next free number", which reuses gaps such as perf-13..20 and feat-3..32, and the fragment check accepts `+ x`, `1. x` and a line led by another change's ID.

## What Changes
- An ID's N is the highest existing N for that type plus 1; gaps are never reused. `CLAUDE.md`, `openspec/config.yaml` and the README in `changelog.d/` say so, and `CLAUDE.md` carries the open-branches-and-worktrees reservation step.
- `tests/layout.rs` also rejects a line starting `+ ` or a numbered item, a line led by another ID as a label (`fix-2: x`, `[fix-1] x`, a bare ID); `fix-10 regression guard` in `fix-1.md` stays accepted.

## Non-goals
- No CI check that PRs leave `CHANGELOG.md` alone.

## Impact
- `tests/layout.rs`, `CLAUDE.md`, `openspec/config.yaml`, `changelog.d/`.
