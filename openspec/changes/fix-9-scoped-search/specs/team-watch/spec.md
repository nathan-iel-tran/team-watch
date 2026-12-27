## ADDED Requirements

### Requirement: GitHub searches are scoped to the in-scope repos
For each owner the GitHub collector SHALL make one `gh api graphql` call whose searches name that owner's in-scope repos (`repo:<owner>/<name>`) and never `user:<owner>`. An owner with no repo in scope SHALL NOT be queried.

#### Scenario: Two repos in scope
- **WHEN** the scope lists `example-owner/app` and `example-owner/web`
- **THEN** the issue, open PR, merged PR and closed issue searches each start with `repo:example-owner/app repo:example-owner/web`

### Requirement: A closed issue is not in Needs you
A failed or blocked record whose issue was closed since yesterday (UTC) SHALL NOT appear in Needs you or count in `today.failed`.

#### Scenario: Blocked record, issue closed
- **WHEN** a record is blocked and ended today and its issue is in the closed search
- **THEN** Needs you does not list it

### Requirement: A finished engineer waits for the next tick
A `running` record whose process is gone and which started less than `dispatch_every_minutes` ago SHALL NOT be Stuck; its job SHALL carry the flag "finished, waiting for the next tick". An older one SHALL be Stuck with kind `process_gone`.

#### Scenario: Gone under one tick
- **WHEN** the process is gone, the run started 5 minutes ago and `dispatch_every_minutes` is 10
- **THEN** the job has no `stuck` and its `flag` is "finished, waiting for the next tick"

#### Scenario: Gone over one tick
- **WHEN** the process is gone and the run started 11 minutes ago
- **THEN** the job is Stuck with kind `process_gone`
