## 1. Free the slot when the client closes
- [x] 1.1 Tests first: a closed, half-closed or reset client frees its slot with no write; a stream opened after four closed ones is served; a silent or chatty client that is still there keeps its slot
- [x] 1.2 `src/live.rs`, `src/server.rs`: `Signal::Gone`, `Shared::wake_streams`, one watcher thread per stream

## 2. Watcher setup and errors
- [x] 2.1 Tests first, on a stand-in socket: no second handle, a timeout refused after a reset and with nothing pending, no thread, an interrupted read, a read that fails, a read that says the client left
- [x] 2.2 `src/server.rs`: the watcher setup is generic over the socket and passes a refused timeout through the pending socket error
- [x] 2.3 Test that runs on Windows too: a stream the server ends leaves no watcher thread and prints no error
- [x] 2.4 Every way a stream ends (stop, stall, close, half-close, reset under a write) is tested for no watcher thread left and for what standard error holds; a watcher that cannot start gives its permit back
- [x] 2.5 `Config.watch` names how the watcher thread is started, so a server whose watcher cannot start is tested for its one line on standard error, and for none when the client had already reset the connection
- [x] 2.6 Windows: the watcher reads under a one-second timeout and reads again, because a shutdown there does not end a read that is already waiting (the Windows CI run of 2.3 and 2.4 showed the watcher left behind)

## 3. Docs
- [x] 3.1 README, changelog fragment perf-29
- [x] 3.2 The body-reading clause in the feat-1 and feat-39 deltas
- [x] 3.3 `openspec validate perf-29-release-closed-streams --strict`, `openspec validate --all --strict`, `cargo test`, clippy, fmt
