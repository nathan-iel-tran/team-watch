## Why
- An Open PRs row shows only the CI colour and REVIEWED. The 31 Dec review of the running page found a PR that conflicts with main reading "Green, not reviewed", another reading "CI failed" with a conflict and a single failing check (`pr-template`) as the real blocker, and a `needs-human` PR reading "Ready to merge". The model already sends `needs_human` and the page ignores it.

## What Changes
- The `open_prs` search also asks for `mergeable` and, for the last commit's rollup, the check contexts (name and conclusion). Same single call per owner.
- Each open PR gains `merge` (`clean`, `conflict` or `unknown`) and `failing` (names of the failed checks, when the rollup failed).
- `wait` gains `conflict`, `unknown` (green and REVIEWED but GitHub has not worked out the merge state) and `human` (green and REVIEWED but labelled `needs-human`). Only a clean, unlabelled, green, REVIEWED PR is `ready`, so the `· <k> ready` count is honest.
- Row words: `Conflicts with main` (with ` · CI failed: <check>` when checks also failed), `CI failed: <check>` (`CI failed: <check> +<n>` for more than one, plain `CI failed` when no name is known), `Needs a person`, `Merge state unknown`.

## Non-goals
- No layout change, no new colour, no change to the Review station pills.
- No change to how a PR is found or placed.

## Impact
- `src/sources.rs`, `src/model.rs`, `assets/app.js`, `assets/app.css`, `README.md`, tests, a changelog fragment.
- GraphQL cost per owner per fetch (dry run, 100 PRs): 3 before, 4 after.
