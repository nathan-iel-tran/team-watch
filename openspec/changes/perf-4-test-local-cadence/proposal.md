## Why
- Speed pass of 26 Dec: `tests/binary.rs` takes a median 10.6 s, and 9 s of that is one test, `an_event_stream_whose_client_resets_is_not_reported`, waiting for two 5 s local-collector ticks. Under nextest it is the slowest test on every OS job, so it sets the floor of the whole test run.
- The 5 s period is fixed in code, so a test has no way to make the server refresh sooner.

## What Changes
- `TEAM_WATCH_LOCAL_EVERY_MS` sets the period of the server's local collector in milliseconds. Unset, it stays 5 s. A value that is not a whole number above 0 stops the server with exit 1 and one stderr line naming the variable, before it listens.
- The GitHub and schedule collectors keep their 60 s period. `--once` and `--snapshot` run each collector once and ignore the variable.
- The reset-client test sets 500 ms and waits for three model events after the reset instead of two, so one event already in flight cannot make it pass without a write to the reset socket.

## Non-goals
- No change to the default cadence, the model, the page or the routes.

## Impact
- `src/main.rs`, `src/live.rs` (`Collectors::start` takes the local period; `run_collector_every`), `tests/binary.rs`, `tests/collectors.rs`, README environment line.
