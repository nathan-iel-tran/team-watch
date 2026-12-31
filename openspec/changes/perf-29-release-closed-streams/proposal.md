## Why
- A page reloaded 4 times within 5 to 10 s got `503 too many event streams` and then waited 3 s per retry: 10 of 40 loads took 9.1 to 9.6 s to data and fonts. The server only learned that a stream's client had gone from a failed write (a board change or the 15 s comment), and the first write to a closed socket succeeds, so the 4 slots stayed held by clients that had already left.

## What Changes
- Each open `/events` stream gets one watcher thread that blocks reading a second handle on the client's socket and discards what arrives. When the client closes or half-closes the connection, the watcher wakes the stream, which ends at once and frees its slot. No probe writes, std only, and no timers except on Windows: a read that is already blocked there is not ended when the server shuts the socket down, so the Windows watcher reads under a one-second timeout and reads again, and the read after a shutdown ends it.
- A watcher that cannot start (no second handle, a refused timeout, no thread) ends the stream with one line on standard error, unless the socket only says the client has already left. A watcher read that fails for any other reason than the client leaving is reported the same way.
- A stream the server ends (a stop, or a stalled client) leaves no watcher thread behind, on Linux, macOS and Windows (on Windows within about a second).

## Non-goals
- No change to the 4-stream limit, the 15 s comment, the stall deadline or what a stream carries.
- No request body is parsed on `/events`; what the client sends is thrown away.

## Supersedes
- feat-39's requirement "Local read-only server" clause "never reads a request body (except on the two chat routes of a server started with `--chat`)", which now also excepts an open `/events` stream, and its clause "a stream that ends or stalls SHALL have its socket closed and its slot freed", which now also names a client that closes.

## Impact
- `src/server.rs`, `src/live.rs`, `tests/server.rs`, README, a changelog fragment, and the same body-reading clause in the feat-1 and feat-39 deltas. No new dependency.
