## 1. Access
- [x] 1.1 Tests first: no cookie is 401 on POST /chat, POST /chat/stop, GET /chat/dirs, GET /chat/turns and gets no chat frame on /events; link exchange once; page holds no secret
- [x] 1.2 `src/chat.rs`, `src/server.rs`, `src/page.rs`, `src/launch.rs`, `src/main.rs`: link, cookie, 401, gated chat frames
- [x] 1.3 `assets/chat.js`: no token, cookie by the browser, a 401 says to use the printed link

## 2. Turns
- [x] 2.1 Tests first: stop by turn id before the session event, live turn list, timeout kills the group, a sleeper in another process group holding the pipes, SIGHUP and SIGQUIT, a second signal, stop on the normal end
- [x] 2.2 `src/turns.rs`: turn-id stop, `GET /chat/turns`, timeout, slot at reap, bounded readers, exit before leaving the list, reported read errors, signals, second signal
- [x] 2.3 `assets/chat.js`: stop by turn id, adopt live turns after a reload, ownership check before showing an unreadable event
- [x] 2.4 Startup check for `claude` on `PATH`; `TEAM_WATCH_CHAT_TURN_TIMEOUT`

## 3. Lows and docs
- [x] 3.1 `/chat/dirs` symlink filter and reported stat errors
- [x] 3.2 `chat.js` in the page-coverage gate; `diff-coverage` job runs and fails when its input fails
- [x] 3.3 README Chat section, feat-39 design wording, `openspec/config.yaml` module map, chore-8 task 2.3 note, perf-24 fragment capital, changelog fragment sec-1
- [x] 3.4 `openspec validate --all --strict`, `cargo test`, clippy, fmt, `npm test`
