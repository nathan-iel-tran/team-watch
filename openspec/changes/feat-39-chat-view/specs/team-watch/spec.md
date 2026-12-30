## MODIFIED Requirements

### Requirement: Read-only sources
team-watch SHALL read the run records from `team-status --json`, the scope from `team-status --scope-json`, the next dispatcher tick from `team-schedule next`, the newest librarian and miner records under `$TEAM_STATE_DIR`, `owners`, `concurrency` and `dispatch_every_minutes` from `$TEAM_CONFIG_DIR/config.json`, and labels, PR state and checks from one `gh api graphql` query per owner per GitHub refresh. It SHALL NOT write to GitHub, `$TEAM_STATE_DIR` or `$TEAM_CONFIG_DIR`, and SHALL NOT read run logs, transcripts or `HANDOFF.md`. It SHALL NOT run `claude` unless it was started with `--chat`.

#### Scenario: Bounded GitHub calls
- **WHEN** the config has two owners and 30 open team issues
- **THEN** one GitHub refresh makes exactly two `gh api graphql` calls of its own (the scope search inside `team-status --scope-json` is that command's, and the fake `team-status` makes none) and no per-issue call

#### Scenario: Nothing written
- **WHEN** `team-watch --once` runs against fixture sources
- **THEN** the fake `gh` log holds only `api graphql` calls and the config and state directories are unchanged

### Requirement: Local read-only server
`team-watch` SHALL bind `127.0.0.1` on `--port` (default 7341). Unless started with `--chat` it SHALL serve only `GET` routes (`/`, the embedded assets, `/model`, `/events`) and answer any other method on any path with 405 and `Allow: GET`; its responses SHALL be the same as before `--chat` existed. Every other rule of the server, the Host check (421), the security headers, no `Access-Control-*`, the bounded head, deadlines and connection counts, the 4 event streams, and the launch and SSH behaviour, is unchanged.

#### Scenario: No write routes without the flag
- **WHEN** a `POST` is sent to any path, `/chat` and `/chat/stop` included, on a server started without `--chat`
- **THEN** the response is 405 with `Allow: GET` and nothing runs

## ADDED Requirements

### Requirement: Chat mode
`--chat` SHALL turn on `POST /chat` and `POST /chat/stop` and nothing else, on Unix only; on Windows `--chat` SHALL exit 2 with a message on stderr and no server. It SHALL NOT combine with `--once` or `--snapshot`. At start it SHALL generate a token of 256 bits from the operating system's random source, resolve the chat root and print one line naming the root, and any failure there SHALL exit 2 with a message and no server. The token SHALL be embedded in `/` as `<meta name="team-watch-chat" content="<hex>">` and appear in no other response.

A chat request SHALL be refused, with no side effect, unless all hold, checked in this order: `Host` is ours (else 421); the method is `POST` (else 405 with `Allow: POST`); exactly one `Origin` that is exactly `http://127.0.0.1:<port>` or `http://localhost:<port>` (else 403); exactly one `X-Team-Watch-Token` equal to the launch token, compared in constant time (else 403); exactly one `Content-Type` of `application/json`, optionally with `charset=utf-8` (else 415); a `Content-Length` of at least 1 (else 400) and at most 65536 (else 413, before any body byte is read); a body that arrives complete within the head deadline (400 if the client leaves early, 408 if it stalls) and is one JSON object holding only the documented fields (else 400). `POST /chat` takes `path`, `prompt` and optional `session_id`; `POST /chat/stop` takes `session_id`. A `prompt` SHALL be non-empty after trimming and a `session_id` SHALL be 1 to 128 characters of `[A-Za-z0-9_-]` and start with a letter or digit, so it can never be read as an option.

The `path` SHALL be absolute and the server SHALL resolve it (symlinks and `..`), as far as it exists and then by name. A result outside the chat root SHALL be 403 whether or not the path exists. Inside the root, a path that is missing or not a directory SHALL be 400. The root SHALL be `TEAM_WATCH_CHAT_ROOT` if set and non-empty, else `chat.root` in `$TEAM_CONFIG_DIR/config.json`, else `$HOME/Github`; it SHALL be absolute and an existing directory, and is canonicalised once at start.

#### Scenario: Flag off
- **WHEN** a `POST` to `/chat` carries a valid Origin, token and body but the server was started without `--chat`
- **THEN** the response is 405 with `Allow: GET`, and `/` carries no token

#### Scenario: Windows
- **WHEN** `--chat` is given on Windows
- **THEN** team-watch exits 2 with a message on stderr and starts no server

#### Scenario: Token reaches only the page
- **WHEN** a server runs with `--chat`
- **THEN** `GET /` holds a 64-hex-digit token, a second launch holds a different one, and `/model`, `/events` and the assets hold none

#### Scenario: Foreign origin
- **WHEN** a request carries a missing, repeated, foreign, `null`, `https` or wrong-port `Origin`
- **THEN** the response is 403 with the security headers and nothing runs

#### Scenario: Bad token
- **WHEN** the token header is missing, repeated, wrong or a prefix of the right one
- **THEN** the response is 403

#### Scenario: Not JSON
- **WHEN** `Content-Type` is missing, repeated, a plain-text type, a form type or `application/json` with another charset
- **THEN** the response is 415

#### Scenario: Body size
- **WHEN** `Content-Length` is missing or 0, then 65537
- **THEN** the answers are 400 and 413, and with 65537 the server reads no body; a valid body of exactly 65536 bytes is accepted

#### Scenario: Bad body
- **WHEN** the body is not JSON, not an object, lacks a field, has an unknown field, a wrong type, an empty prompt or a bad `session_id`
- **THEN** the response is 400

#### Scenario: Path outside the root
- **WHEN** `path` is outside the root, escapes it with `..`, or is a symlink inside the root that points outside it, and whether or not it exists
- **THEN** the response is 403

#### Scenario: Path that is not a directory
- **WHEN** `path` is relative, or inside the root and missing or a file
- **THEN** the response is 400

#### Scenario: Root selection
- **WHEN** `TEAM_WATCH_CHAT_ROOT`, `chat.root` and `$HOME` are all available
- **THEN** the environment variable wins, then `chat.root`, then `$HOME/Github`; a relative or missing root exits 2

#### Scenario: Root variable without HOME
- **WHEN** `TEAM_WATCH_CHAT_ROOT` is set and `HOME`, `TEAM_CONFIG_DIR` and `XDG_CONFIG_HOME` are not
- **THEN** `--chat` starts

### Requirement: Chat turns
`POST /chat` that passes every check SHALL start one turn: the program `claude` with the arguments `-p --output-format stream-json --verbose --permission-prompts none`, plus `--resume <session_id>` when the request has a `session_id`, started directly and never through a shell, with the prompt on its standard input and its working directory the canonical path the check returned (the raw path is never resolved again). A bypass permission mode and `--dangerously-skip-permissions` SHALL never be passed. The answer is 200 with `{"turn": "<id>", "session_id": <string or null>}`. At most 2 turns SHALL run at once and a third SHALL get 429; a `session_id` that already has a running turn SHALL get 409. If the child cannot start the answer is 500.

Each child SHALL lead its own process group. `POST /chat/stop` for a running turn's session id (the one resumed, or the one the CLI reported) SHALL answer 200 and end the whole group: SIGTERM, a 2 s grace, then SIGKILL; any other session id is 404. On SIGINT or SIGTERM team-watch SHALL end every live group and exit with 128 plus the signal; on Linux a child SHALL also get SIGKILL if team-watch dies outright.

#### Scenario: Argv, stdin and working directory
- **WHEN** a valid start names a directory inside the root
- **THEN** the fake `claude` sees exactly the arguments above, the prompt on stdin and that directory as its working directory, and no bypass flag

#### Scenario: Resume
- **WHEN** the request has `session_id` `sess-abc`
- **THEN** `claude` gets `--resume sess-abc` as two arguments

#### Scenario: Third turn
- **WHEN** two turns run and a third valid start arrives
- **THEN** the answer is 429 and no process starts; when a turn ends a new start is accepted

#### Scenario: Stop
- **WHEN** a turn's child has started a process of its own and `POST /chat/stop` names its session
- **THEN** both are gone, and a child that ignores SIGTERM is killed after 2 s

#### Scenario: Signal
- **WHEN** team-watch gets SIGTERM or SIGINT with a turn running
- **THEN** the turn's group is gone and team-watch exits 143 or 130

### Requirement: Chat events
Every line of the child's output SHALL become zero or more chat events: `session` (the CLI's init session id), `text`, `tool_use`, `tool_result`, `result`, `error` and, once the child has ended, `exit` with its code or signal and the tail of its standard error. A line that is not JSON or has the wrong shape SHALL be one `error` event, never a panic or a dropped turn. They SHALL go out on `/events` as `event: chat` with the `id:` field set to their own sequence number, starting at 1, and SHALL NOT change the board generation or cause the board model to be serialised. The server SHALL keep the last 2000 events or 4 MiB, whichever is hit first and never fewer than the newest event, in memory, and a client that connects with `Last-Event-ID` or `?since=` (the header wins) SHALL be sent the events after it first; with neither, or one past the newest, every event kept. Nothing SHALL be written to disk.

#### Scenario: Recorded stream
- **WHEN** a turn's child prints a recorded `stream-json` session
- **THEN** `/events` carries `session`, `text`, `tool_use`, `tool_result`, `text`, `result` and `exit` in order with ids 1 to 7

#### Scenario: Malformed output
- **WHEN** the child prints text that is not JSON between valid lines
- **THEN** each bad line is an `error` event and the valid lines still arrive

#### Scenario: Board untouched
- **WHEN** a turn runs with an `/events` stream open
- **THEN** the board generation does not move and no `model` event follows the first

#### Scenario: Reconnect
- **WHEN** a client reconnects with `Last-Event-ID: 5` after 7 events
- **THEN** it is sent events 6 and 7

#### Scenario: Token not in the stream
- **WHEN** a turn has run and `/events` is read
- **THEN** the launch token is not in it
