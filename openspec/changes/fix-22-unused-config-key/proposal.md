## Why
- team-watch parses `dispatch_every_minutes` from `config.json` and never uses it, yet a bad value there (`"10"`) fails the whole config source and turns every GitHub station `unknown`.

## What Changes
- The `Config` struct drops `dispatch_every_minutes` and its default. The parser already ignores unknown keys, so any value of the key is ignored.
- The "Read-only sources" requirement and the README no longer list the key.

## Non-goals
- No validation of the other config keys.
- No change to the page.

## Impact
- `src/sources.rs`, `README.md`, `tests/state.rs`, `tests/once.rs`, a changelog fragment.
- Fixtures that still hold the key stay as they are: they show it is ignored.
