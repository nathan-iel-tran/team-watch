## Why
- The GitHub searches ask for everything under `user:<owner>` with `first:100` and no paging. An owner with more than 100 open or merged PRs makes `header.truncated` always true, and a team PR can drop out of Review or Shipped.
- `place()` keeps a failed or blocked record that ended today even when its issue is already closed, so a closed issue still shows as Needs you with no title.
- A `running` record whose process is gone is labelled Stuck, but between the engineer exiting and the next dispatch tick (`dispatch_every_minutes`) that is normal.

## What Changes
- `sources::board` builds the issue, open PR and merged PR searches from the owner's in-scope repos (one repo search qualifier per repo) instead of the whole owner, still one `gh api graphql` call per owner. `fetch_github` reads the scope first and then queries the owners at the same time. An owner with no repo in scope is not queried.
- The same call carries a fourth alias, issues closed since yesterday (UTC). A failed or blocked record whose issue is in it is left out of Needs you and of `today.failed`.
- A `running` record whose process is gone and whose run started less than `dispatch_every_minutes` ago is not Stuck: its job carries `flag` "finished, waiting for the next tick". Older, or with no start time or no config, it stays `Stuck (process_gone)`.

## Non-goals
- No paging. A scope with so many repos that the search query is too long fails the owner's board with GitHub's reason.
- No page change: the engineer card still reads `process gone`; the new label is in the job's `flag` field.

## Impact
- `src/sources.rs`, `src/collect.rs`, `src/model.rs`, tests. `Board` gains `closed`.
