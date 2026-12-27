## Why
- Issue #37: `team-watch --version` prints `team-watch 0.1.0` for every build, so an installed binary, which lags main, cannot say which commit it was built from.

## What Changes
- `build.rs` records the short git commit hash at build time, `-dirty` appended when the work tree has uncommitted changes.
- `--version` prints `team-watch <version> (<build>)`.
- The page footer shows the same build string, in the live page and in `--snapshot` files.
- With no git checkout (a crate tarball, no `git` on PATH) the build string is `unknown (no git checkout)`, printed as is, never an empty or invented hash.

## Non-goals
- No change to any route, flag, model field or the footer's other content.
- No build timestamp: it would make builds irreproducible.

## Impact
- `--version` output changes shape; nothing parses it in this repo.
- Builds need no network and no new dependency; a missing `.git` or `git` never fails the build.
