## Why
- The owner watches the team from a phone and keeps asking which PRs wait on him to merge. team-watch already fetches every open in-scope PR (labels, draft flag, last check rollup) but only uses it to decorate team jobs: on the live instance GitHub had 2 open in-scope PRs and the page showed none of them as PRs.

## What Changes
- The existing `open_prs` search also asks for each PR's `title` and `createdAt`. No new alias and no new call.
- The model gains a top-level `prs` object shaped like a station: `state`, `error`, `jobs`, plus `drafts`. One job per open, non-draft PR in an in-scope repo, each with its `wait` group: `ready`, `review`, `red`, `running` or `none`. Sorted by group, oldest first within it.
- When GitHub or the scope fails after a good fetch the model keeps the last good PRs, each with `stale_since`, as feat-38 does for intake and needs you.
- The page draws an `Open PRs` block: on a phone directly after Needs you and above the captains strip, on desktop at the top of the overview panel above Up next.
- README: data sources, GitHub cost and an Open PRs section.

## Non-goals
- No new GitHub call, no paging, no write to GitHub, no merge button.
- No new colour: vermillion stays reserved for Needs you.
- Draft PRs are counted in `prs.drafts`, not listed.

## Impact
- New top-level `prs` field in `/model`, `--once` and `--snapshot`; existing fields unchanged.
- The board answer now requires `title` and `createdAt` on every open PR; an answer without them is an error.
- Fixtures that hand-write an open PR gain those two fields.
- No new dependency.
