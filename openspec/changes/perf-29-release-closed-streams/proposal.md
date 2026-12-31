## Why
- A page reloaded 4 times within 5 to 10 s got `503 too many event streams` and then waited 3 s per retry: 10 of 40 loads took 9.1 to 9.6 s to data and fonts. The server only learned that a stream's client had gone from a failed write (a board change or the 15 s comment), and the first write to a closed socket succeeds, so the 4 slots stayed held by clients that had already left.

## What Changes
- A closed stream only matters when a new one needs its slot. A stream request that finds all 4 slots taken asks the open streams to look for a client that has left, and goes on asking every 50 ms for up to 1 second (`Config.slot_wait`). Each stream that is waiting for something to send looks on its own thread and its own socket: one non-blocking peek, which reads nothing. A client that closed, half-closed or reset the connection ends the stream quietly and gives up the slot, which the waiting request takes at once; a client that is still there keeps its slot and the socket goes back to blocking. A request that gets no slot within the wait gets today's 503.
- No second thread, no second socket handle and no timer per stream, so a server with a free slot does no work for this, on Linux, macOS and Windows alike.
- A stream in the middle of a write is not asked: a reset fails the write, and a client that stopped reading is dropped at the existing write deadline.
- The slot, the connection and the socket each have one owner on the stream's thread, so a panic there frees all three.
- The 15 s comment is timed from the last write, not from the last time the stream was asked to look.

## Non-goals
- No change to the 4-stream limit, the 15 s comment, the stall deadline or what a stream carries.
- Nothing a stream client sends is read. A client that sent bytes after its request head and then closed is therefore found as before, by the next write that fails; no browser does this.

## Supersedes
- feat-39's requirement "Local read-only server" clauses "at most 4 streams SHALL be open at once and a fifth SHALL get 503", which now lets the fifth wait up to 1 second for a slot, and "a stream that ends or stalls SHALL have its socket closed and its slot freed", which now also names a client found to have left and a thread that panics.

## Impact
- `src/server.rs`, `src/live.rs`, `tests/server.rs`, README, a changelog fragment. No new dependency.
