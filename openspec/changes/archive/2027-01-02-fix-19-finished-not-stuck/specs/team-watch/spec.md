## ADDED Requirements

### Requirement: A finished run is not stuck
A running record whose process is gone and whose `exit_code` is 0 SHALL give its job `finished` (with `since`, the record's `exited` time or null) and no `stuck`; this replaces the `process_gone` sentence of feat-2's stuck requirement for that case. A gone process whose `exit_code` is not 0, or is absent or null (an older `team-status`, or a process that vanished), SHALL stay `stuck` `process_gone`. `header.stuck` SHALL NOT count a finished job. The engineer card SHALL read `finished, waiting for the next tick` with no Stuck tag, and the detail panel's Step row SHALL say the same.

#### Scenario: Normal end
- **WHEN** a running record has `alive` false and `exit_code` 0
- **THEN** its job has `finished`, no `stuck`, and `header.stuck` is 0
- **AND** its card reads `finished, waiting for the next tick`

#### Scenario: Crash
- **WHEN** a running record has `alive` false and `exit_code` 137
- **THEN** its job is stuck `process_gone`

#### Scenario: Older team-status
- **WHEN** a running record has `alive` false and no `exit_code`
- **THEN** its job is stuck `process_gone`
