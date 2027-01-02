## ADDED Requirements

### Requirement: GitHub searches are scoped to the in-scope repos
For each owner the GitHub collector SHALL make one `gh api graphql` call whose searches name that owner's in-scope repos (`repo:<owner>/<name>`) and never `user:<owner>`. An owner with no repo in scope SHALL NOT be queried.

#### Scenario: Two repos in scope
- **WHEN** the scope lists `example-owner/app` and `example-owner/web`
- **THEN** the issue, open PR, merged PR and closed issue searches each start with `repo:example-owner/app repo:example-owner/web`

### Requirement: A closed issue is not in Needs you
A failed or blocked record whose issue was closed since yesterday (UTC) SHALL NOT appear in Needs you or count in `today.failed`. While any board is unavailable, `today.failed` SHALL be unknown, since the closed issues cannot be known.

#### Scenario: Blocked record, issue closed
- **WHEN** a record is blocked and ended today and its issue is in the closed search
- **THEN** Needs you does not list it
