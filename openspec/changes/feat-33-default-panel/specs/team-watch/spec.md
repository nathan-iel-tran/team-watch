## ADDED Requirements

### Requirement: Up next panel
With no job selected the detail panel SHALL show the countdown to the next dispatcher claim, the free engineer slots, the jobs the next tick will claim in dispatch's pick order (as many as there are free slots, the rest as a count), the ready issues dispatch will skip with the reason, and the next librarian and miner run times. When the queue cannot be known the panel SHALL say so with the source error and SHALL NOT draw an empty queue.

#### Scenario: Healthy
- **WHEN** one slot is free and two issues are ready
- **THEN** the panel lists the first in dispatch order as `1st` and counts the second as waiting for a slot

#### Scenario: Nothing ready
- **WHEN** no issue is ready
- **THEN** the panel reads `Nothing is waiting`

#### Scenario: GitHub down
- **WHEN** the GitHub source failed
- **THEN** the panel reads `The queue is unknown` with the reason and never `Nothing is waiting`
