## Context
feat-39 embedded the launch token in `/`. Any process that can reach `127.0.0.1:<port>` and send a matching `Host` could read it and then post, so the token stopped only cross-site pages, while design.md said it also stopped other local users.

## Decisions

### Link, then cookie
The launch makes two random values: a link token and a session value. Only the link token is ever printed or passed to the browser opener (`http://127.0.0.1:<port>/?chat=<link>`). A `GET /?chat=<link>` that matches, once, answers 302 to `/` with `Set-Cookie: team_watch_chat_<tag>=<session>; HttpOnly; SameSite=Strict; Path=/`. A second use, or a wrong value, is 403 and sets nothing. Using the link is an atomic compare-and-swap, so two racing requests cannot both win. The session value is a different secret, so the link read from `ps` or a terminal log is worthless once the owner's browser has used it. A reader of `ps` who is faster than the browser wins the cookie and the owner sees a 403, which is loud; the owner restarts for a new link. That is the residual, and it is not limited to the same user: on a host where any user can read other users' process arguments (Linux without `hidepid`) another user can read the link from the opener's arguments; `--no-open` with a pasted link avoids it. A browser also sends the cookie to every port on `127.0.0.1`, so another local server the owner browses to receives its value; the cookie's name is `team_watch_chat_<tag>`, the tag the first 8 characters of the session value, so two team-watch instances do not overwrite each other's. `Secure` is not set because the origin is plain `http` on loopback.

`/` carries no secret and is the same for everyone. Chat routes check the cookie after the Host and Origin checks: no cookie or a wrong one is 401. `SameSite=Strict`, the exact Origin, `Content-Type: application/json` and the body cap stay, so a cross-site page still cannot post. Chat frames on `/events` go only to a stream whose request carried the cookie (an `EventSource` sends cookies); a stream without it still gets the board and never a chat frame, and the ring keeps its sequence numbers, so a client that gains the cookie later and sends `Last-Event-ID` sees the events it missed. Who can read what: any process that reaches the port reads the board (`/model`, `/events` model frames, assets), as before; only a client holding the cookie reads chat events, the directory list and the live turns, or starts and stops turns.

### Stop by turn id, a timeout, listing
`POST /chat/stop` takes exactly one of `turn` and `session_id`. A turn exists from the moment `POST /chat` answers, so stop works before the CLI reports its session. `GET /chat/turns` answers `{"turns": [{"turn", "session_id", "path"}]}` for the running ones; a reloaded page adopts them (their earlier events come from the ring replay) and can stop them. A turn that runs past the timeout is ended by the same TERM, 2 s, KILL path as a stop and an `error` event says why. The timeout is `TEAM_WATCH_CHAT_TURN_TIMEOUT` (whole seconds above 0, default 1800); anything else exits 2 at start.

### Slot, readers and `exit`
A turn's slot frees when the child has been reaped (and its group killed). After that the turn gives its readers and writer 2 s in all to finish, so a process outside the group that holds the pipe (a daemon that called `setsid`) cannot hold the slot or delay `exit`; a reader that is still open then is reported in an `error` event and left to end by itself with the pipe. Stderr is kept in a shared tail, so the exit event carries what had been read. The `exit` event is published before the turn leaves `running()`, so `stop_all` waits for it, and the slot already counts as free at that point (admission looks at turns that have not ended), which keeps the feat-39 rule that a client acting on `exit` is never answered 429.

### Signals
SIGHUP and SIGQUIT are handled like SIGINT and SIGTERM (exit 128 plus the signal), except that either one inherited as ignored (`nohup`, a background job) stays ignored. While the turns end a second signal exits at once. `Server::stop`, which `serve` calls on the normal end, ends the turns too.

### Child environment
The child inherits the full environment, `ANTHROPIC_API_KEY` included. The CLI needs `HOME`, `PATH` and its own credentials, an allow-list would break installs team-watch cannot see, and API-key mode is a later change. README says so.

### Worktrees
`/chat/dirs` lists the immediate subdirectories of the root only (repos and their sibling worktrees live side by side), not worktrees inside a repo; feat-39's wording that worktrees are listed lazily was wrong and is corrected. Symlinks that resolve outside the root are left out.
