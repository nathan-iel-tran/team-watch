## Why
- All 18 of the last 18 merged PRs edited `CHANGELOG.md` at the same line under `## Unreleased`, so parallel team PRs conflict on every merge.
- `CLAUDE.md`, `README.md` and `openspec/config.yaml` still name `feat-1-factory-view` as the live change and `config.yaml` lists paths that do not exist (`src/source/`, `web/`), so engineers start from wrong instructions.

## What Changes
- A new entry is one file, `changelog.d/<type-N>.md`, holding one line (the description, no ID). PRs never edit `CHANGELOG.md`; the README in `changelog.d/` and `CLAUDE.md` state the rule (guidance, not a CI check).
- `tests/layout.rs` fails when a fragment is misnamed, empty, has more than one line, is a bullet or repeats its ID.
- `CLAUDE.md`, `README.md` and `openspec/config.yaml` point at fragments, validate with `openspec validate --all --strict`, say new work goes in a new `openspec/changes/<id>/`, and give the ID scheme (`type-N`, N the next free number for that type across `CHANGELOG.md` and `changelog.d/`). The `config.yaml` layout block lists the real `src/` and `assets/` files.

## Non-goals
- No compile or fold script: fragments are folded into `CHANGELOG.md` by hand at release.
- No renumbering of existing IDs.
- No change to `src/`, `assets/`, `.github/` or `.claude/`. team-watch still writes nothing, runs no `claude` and reads no logs.

## Impact
- `changelog.d/`, `CHANGELOG.md` (a note only), `CLAUDE.md`, `README.md`, `openspec/config.yaml`, `tests/layout.rs`.
