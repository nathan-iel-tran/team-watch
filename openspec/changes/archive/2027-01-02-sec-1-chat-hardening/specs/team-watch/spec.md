## ADDED Requirements

### Requirement: Chat access cookie
With `--chat`, team-watch SHALL generate at start two independent values of 256 bits from the operating system's random source: a link token and a session value. It SHALL print, and pass to the browser opener, the URL `http://127.0.0.1:<port>/?chat=<link token>` and SHALL put neither value in any response body, in `/model`, in `/events` or in an asset. `GET /?chat=<value>` after the Host check SHALL, when the value equals the link token (compared in constant time) and the link has not been used, mark it used and answer 302 to `/` with `Set-Cookie: team_watch_chat_<tag>=<session value>; HttpOnly; SameSite=Strict; Path=/` (`<tag>` the first 8 characters of the session value, so two instances do not share a name); any other value, or a second use, SHALL be 403 with no cookie. `POST /chat`, `POST /chat/stop`, `GET /chat/dirs` and `GET /chat/turns` SHALL, after their Host (and for POST, method and Origin) checks, answer 401 unless the request has exactly one cookie named `team_watch_chat_<tag>` equal to the session value. A chat frame SHALL be sent on `/events` only to a request that has that cookie. The `X-Team-Watch-Token` header is no longer read. This requirement SHALL replace the token clauses of feat-39's requirements "Chat mode" (the token generated at start and embedded in `/` as `<meta name="team-watch-chat">`, the `X-Team-Watch-Token` check and its 403, and its scenarios "Token reaches only the page" and "Bad token"), "Chat directory list" (the token check and its scenario "Token required") and "Chat panel" (the token read from the meta tag), and the openness of chat frames on `/events` that feat-39's design accepted.

#### Scenario: Page holds no secret
- **WHEN** `GET /` is read by a client with no cookie on a server started with `--chat`
- **THEN** the body holds neither the link token nor the session value, and the printed URL holds the link token

#### Scenario: Link works once
- **WHEN** the printed link is requested twice
- **THEN** the first answer is 302 to `/` with an `HttpOnly; SameSite=Strict` cookie and the second is 403 with no `Set-Cookie`

#### Scenario: No cookie
- **WHEN** a client with a correct Host and Origin but no cookie sends `POST /chat`, `POST /chat/stop`, `GET /chat/dirs` or `GET /chat/turns`, or reads `/events` while a turn runs
- **THEN** the first four answers are 401 and nothing starts, and the stream carries board events and no chat frame

#### Scenario: Wrong cookie
- **WHEN** the cookie is wrong, a prefix of the right one, or repeated
- **THEN** the answer is 401

### Requirement: Chat turn control
`POST /chat/stop` SHALL take exactly one of `turn` (`t` and 1 to 20 digits) and `session_id` (else 400) and end the running turn that has that turn id, or that session id, with the TERM, 2 s, KILL of feat-39; any other value SHALL be 404. This SHALL replace feat-39's "Chat turns" clause that `POST /chat/stop` takes `session_id` only, and the panel's Stop SHALL send the turn id. `GET /chat/turns` SHALL answer 200 with `{"turns": [{"turn", "session_id", "path"}]}` for the turns that are running. A turn that runs longer than `TEAM_WATCH_CHAT_TURN_TIMEOUT` seconds (a whole number from 1 to 31536000, default 1800, an empty value counts as unset; anything else exits 2 at start) SHALL be ended the same way, with an `error` event that names the timeout before its `exit` event.

#### Scenario: Stop before the session event
- **WHEN** a turn has started and its child has printed nothing
- **THEN** `POST /chat/stop` with its turn id answers 200 and the turn ends with an `exit` event

#### Scenario: Live turns after a reload
- **WHEN** a turn runs and `GET /chat/turns` is read with the cookie
- **THEN** the answer lists it with its turn id and path, and a finished turn is not listed

#### Scenario: Timeout
- **WHEN** a turn outlives the timeout
- **THEN** its whole process group is gone, an `error` event names the timeout and an `exit` event follows

### Requirement: Chat turn slot
A turn SHALL stop counting toward the limit of 2, and its session SHALL stop being resumable-busy, as soon as its child has been reaped and its group killed. It SHALL then wait at most 2 s in all for its output readers and its stdin writer; a reader still open after that SHALL be reported in an `error` event and left behind. The `exit` event SHALL be published, with the standard error read so far, before shutdown treats the turn as gone. This SHALL replace the part of feat-39's "Chat turns" that frees the slot after the readers end; its scenario "Slot freed before exit" still holds.

#### Scenario: Background holder
- **WHEN** the child starts a process of its own, in another process group, that keeps its standard output open and then exits
- **THEN** the `exit` event arrives within 5 s of the child's exit, an `error` event names the open pipe, and a new start is accepted

### Requirement: Chat shutdown
This SHALL extend feat-39's signal clause (SIGINT and SIGTERM). SIGHUP and SIGQUIT SHALL end every live turn, refuse later starts and exit with 128 plus the signal, like SIGINT and SIGTERM. A SIGHUP or SIGQUIT that team-watch inherited as ignored SHALL stay ignored. A second such signal while the turns end SHALL exit at once. The normal end of the server SHALL end every live turn. With `--chat`, team-watch SHALL exit 2 at start when `claude` is not found on `PATH`.

#### Scenario: Hangup
- **WHEN** team-watch gets SIGHUP or SIGQUIT with a turn running
- **THEN** the turn's group is gone and team-watch exits 129 or 131

#### Scenario: Normal end
- **WHEN** the server is stopped with a turn running
- **THEN** the turn's group is gone before the stop returns

#### Scenario: No claude
- **WHEN** `--chat` is given and `PATH` holds no `claude`
- **THEN** team-watch exits 2 naming `claude` and starts no server

### Requirement: Chat directory list roots
This SHALL extend feat-39's "Chat directory list" (its symlink and error clauses). `GET /chat/dirs` SHALL leave out an entry whose resolved path is not inside the chat root, and SHALL answer 500 naming the entry when it cannot be examined.

#### Scenario: Symlink out of the root
- **WHEN** the root holds a symlink to a directory outside it and a symlink to a directory inside it
- **THEN** only the second is listed

### Requirement: Chat page coverage gate
The page-test coverage SHALL include `assets/chat.js` beside `assets/app.js` in the merged report the diff-coverage gate reads, and the `diff-coverage` job SHALL run, and so fail, on a pull request when the job that produces its input has failed.

#### Scenario: chat.js in the report
- **WHEN** the page tests run with coverage on
- **THEN** the lcov holds a record for `assets/chat.js` and one for `assets/app.js`
