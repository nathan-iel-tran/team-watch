## ADDED Requirements

### Requirement: Local collector period override
The server SHALL run its local collector every `TEAM_WATCH_LOCAL_EVERY_MS` milliseconds when that variable is set, and every 5 seconds when it is unset. A value that is not a whole number of milliseconds above 0 SHALL stop the server with exit 1 and one stderr line naming the variable, before it listens. The GitHub and schedule periods SHALL NOT change. This is the one exception to the 5 second local refresh of the Collectors requirement in feat-1-factory-view.

#### Scenario: Short period
- **WHEN** the server starts with `TEAM_WATCH_LOCAL_EVERY_MS=200`
- **THEN** an `/events` client receives five model events within 4 seconds

#### Scenario: Bad value
- **WHEN** the server starts with `TEAM_WATCH_LOCAL_EVERY_MS` set to `0`, `-5`, `1.5`, `soon` or empty
- **THEN** it exits 1 with one stderr line starting `team-watch: TEAM_WATCH_LOCAL_EVERY_MS` and prints no URL
