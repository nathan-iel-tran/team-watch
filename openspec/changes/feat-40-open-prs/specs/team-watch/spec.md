## ADDED Requirements

### Requirement: Open PRs
The model SHALL carry a top-level `prs` object with `state`, `error`, `drafts` and `jobs`: one job for every open, non-draft PR in an in-scope repo, taken from the existing `open_prs` search with no further GitHub call. Each job SHALL carry `repo`, `number`, `title`, `url`, `created`, `ci`, `reviewed` (the `REVIEWED` label is present), `needs_human` (the `needs-human` label is present) and `wait`: `ready` (checks passed and REVIEWED), `review` (checks passed, not REVIEWED), `red` (checks failed), `running` (checks pending) or `none` (no checks or an unknown state). Jobs SHALL be sorted ready, review, red, running, none, oldest first within a group. Draft PRs SHALL be left out and counted in `drafts`; PRs of repos outside the scope SHALL be left out. When GitHub or the scope fails, `state` SHALL be `unknown` with the reason, and after a good fetch the jobs the last good data held SHALL stay, each with `stale_since`, `ci` `unknown`, `reviewed` null and `wait` `none`.

The page SHALL draw an `Open PRs <n>` block, with `· <k> ready` when any PR is ready. On a viewport under 600 px wide it SHALL sit directly after Needs you and above the captains strip when Needs you is drawn first (feat-36), and otherwise be the first block of the board, above the captains strip, with Needs you staying in the flow line; from 600 px it SHALL be the first block of the overview panel, above Up next. Each row SHALL show the repo dot, `#<n> <short repo>`, the title on one line with an ellipsis (the full title as its `title`), the wait word (`Ready to merge`, `Green, not reviewed`, `CI failed`, `CI running`, `No checks`) and the age of the PR, and SHALL link to the PR only through the page's GitHub link check, opening in a new tab with `rel="noopener noreferrer"`. Rows SHALL be at least 44 px tall at 390 px. Every string SHALL be set as text. With no PR it SHALL read `No open PRs`; with `state` unknown it SHALL show `?` and say the reason is at the top, where the page shows each failed source's reason once, never an empty list. The block SHALL use no new colour.

#### Scenario: Each wait group
- **WHEN** the board holds open PRs that are green and REVIEWED, green and not REVIEWED, red, pending and without checks
- **THEN** `prs.jobs` lists them as `ready`, `review`, `red`, `running` and `none` in that order

#### Scenario: Oldest first
- **WHEN** two PRs share a wait group
- **THEN** the one created earlier comes first

#### Scenario: Drafts and other scopes
- **WHEN** an open PR is a draft, or belongs to a repo outside the scope
- **THEN** it is not in `prs.jobs`, and a draft in scope adds one to `prs.drafts`

#### Scenario: No extra call
- **WHEN** the board is fetched
- **THEN** it is the same single `gh api graphql` call per owner, with the `open_prs` search also asking for `title` and `createdAt`

#### Scenario: Board answer without a title
- **WHEN** an open PR in the answer has no `title`
- **THEN** the fetch is an error and the stations show `?` with that reason

#### Scenario: GitHub fails
- **WHEN** an owner's board fetched at 20:58 held an open PR and the next refresh failed
- **THEN** `prs.state` is `unknown` with the reason, the PR stays with `stale_since` 20:58, and the page shows `?`, says the reason is at the top, and shows the PR marked stale

#### Scenario: Phone placement
- **WHEN** the page is 390 px wide and Needs you holds a job
- **THEN** Open PRs is directly below Needs you and above the captains strip

#### Scenario: Phone placement with nothing waiting
- **WHEN** the page is 390 px wide and Needs you holds no job
- **THEN** Open PRs is above the captains strip and Needs you stays in the flow line

#### Scenario: Desktop placement
- **WHEN** the page is 1280 px wide and nothing is selected
- **THEN** the overview panel shows Open PRs above Up next

#### Scenario: Title is text
- **WHEN** a PR title contains `<b>x</b>`
- **THEN** the row shows that text and the page holds no `b` element from it

#### Scenario: Unsafe link
- **WHEN** a PR url is not a `https://github.com/<owner>/<repo>/pull/<n>` address
- **THEN** its row is not a link
