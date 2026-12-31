## ADDED Requirements

### Requirement: A blocked job stays in Needs you until resolved
A record with status `blocked` SHALL place its job in Needs you with cause `blocked` on any day, whatever its `ended` time or whether it has one, until the issue is closed (shown by the closed search, which covers issues closed since yesterday, UTC), the issue carries `ready` without a blocking label (rule 3, intake), or a newer run replaces the record; this SHALL replace the `ended today` condition of rule 6 in feat-1's station rules for `blocked` records. A record with status `failed` SHALL stay in Needs you only on the day it ended and while its issue is not closed. `today.failed` SHALL keep counting only records that ended today. Without good GitHub data for the owner the record SHALL NOT be placed, as before. A blocked record whose issue was closed before the closed search's window stays until the record goes.

#### Scenario: Blocked yesterday
- **WHEN** a record is `blocked`, ended yesterday, and its open issue has no labels
- **THEN** its job is in Needs you with cause `blocked` and `today.failed` does not count it

#### Scenario: Blocked, issue closed
- **WHEN** a `blocked` record's issue is in the closed search
- **THEN** it is not in Needs you

#### Scenario: Blocked, then relabelled ready
- **WHEN** a `blocked` record's issue now carries `ready`
- **THEN** its job is at intake and not in Needs you

#### Scenario: Failed yesterday
- **WHEN** a record is `failed` and ended yesterday
- **THEN** it is not in Needs you

#### Scenario: GitHub down
- **WHEN** a `blocked` record ended days ago and the owner's board failed
- **THEN** it is not in Needs you

#### Scenario: Closed out of sight
- **WHEN** a `blocked` record's issue was closed before the closed search's window and the record is still there
- **THEN** it stays in Needs you
