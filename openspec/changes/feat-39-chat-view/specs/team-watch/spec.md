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
`team-watch` SHALL bind `127.0.0.1` on `--port` (default 7341). Unless started with `--chat` it SHALL serve only `GET` routes (`/`, the embedded assets, `/model`, `/events`) and answer any other method on any path with 405 and `Allow: GET`, and every response SHALL be the same as before `--chat` existed, except that `/app.js` gains an inert `team-watch:stream` event and a `#chat` key guard. It SHALL answer any request whose `Host` is missing, repeated, or not `127.0.0.1:<port>` or `localhost:<port>` with 421, send a Content-Security-Policy of `'self'` sources only with `frame-ancestors 'none'` on every response, and never send an `Access-Control-*` header. The server SHALL be a std-only HTTP/1.1 implementation that never reads a request body (except on the two chat routes of a server started with `--chat`, and except that an open `/events` stream reads and discards what its client sends, only to notice the client hanging up: perf-29-release-closed-streams), closes every connection after one response, answers a malformed or ambiguous request with 400, bounds the size of a request head, the time to receive it, the time a client takes to read a response, and the number of open connections, and sends the security headers on every response it can produce, errors included. A slow `/events` stream SHALL NOT delay other requests; at most 4 streams SHALL be open at once and a fifth SHALL get 503; a stream that ends or stalls SHALL have its socket closed and its slot freed; a stream SHALL carry an event or a comment at least every 15 seconds. It SHALL open the browser at launch unless `--no-open` is given or it runs under SSH with no display, and SHALL print the URL, plus an `ssh -L` line under SSH. A port in use SHALL exit 1 naming the port.

#### Scenario: Foreign Host
- **WHEN** a request arrives with `Host: attacker.example:7341`
- **THEN** the response is 421 and holds no model data

#### Scenario: Missing Host
- **WHEN** a request arrives with no `Host` header, or with two
- **THEN** the response is 421

#### Scenario: No cross-origin read
- **WHEN** a request to `/model` carries `Origin: https://attacker.example`
- **THEN** the response has no `Access-Control-*` header

#### Scenario: Streams do not block
- **WHEN** two clients hold `/events` open and a third requests `/model`
- **THEN** `/model` answers within one second, and a fifth concurrent `/events` client gets 503

#### Scenario: Malformed request
- **WHEN** a request has a bad request line, a bad header, a non-ASCII byte, an HTTP version other than 1.0 or 1.1, a `Transfer-Encoding`, a repeated or non-numeric `Content-Length`, or a `GET` that announces a body
- **THEN** the response is 400 with the security headers and the connection is closed

#### Scenario: Hostile body size
- **WHEN** a request announces a `Content-Length` of 2^62, with any `Host`
- **THEN** the server stays up, answers (421, 405 or 400) without reading a body, and `/model` still answers

#### Scenario: Clients that hold a connection
- **WHEN** more clients than the connection limit connect and send nothing, a partial head, or a request they never read the answer to
- **THEN** each is closed within the head deadline or, once the client's and the server's socket buffers are full, within the write deadline, the surplus gets 503, and the server answers again once they are gone

#### Scenario: Stalled stream
- **WHEN** a client stops reading an `/events` stream
- **THEN** once the client's and the server's socket buffers are full, the next event must be taken within the write deadline or the slot is freed and the socket is closed, so a client that resumes reading sees the stream end

#### Scenario: Port in use
- **WHEN** the port is already bound
- **THEN** team-watch exits 1 and the message names the port and `--port`

#### Scenario: Launch under SSH
- **WHEN** `SSH_CONNECTION` is set and neither `DISPLAY` nor `BROWSER` is
- **THEN** no opener runs, and the output holds the URL and an `ssh -L <port>:127.0.0.1:<port>` line

#### Scenario: No open
- **WHEN** `--no-open` is given on a desktop
- **THEN** no opener runs and the URL is printed

#### Scenario: Opener fails
- **WHEN** the opener cannot start, exits non-zero or cannot be waited for
- **THEN** one line on stderr names the program and why (the exit status when it ran), never the URL, and the server keeps running with its exit code unchanged

#### Scenario: No write routes without the flag
- **WHEN** a `POST` is sent to any path, `/chat` and `/chat/stop` included, on a server started without `--chat`
- **THEN** the response is 405 with `Allow: GET` and nothing runs

#### Scenario: Live updates
- **WHEN** a page is connected to `/events` and a collector produces new data
- **THEN** the page receives one `model` event with the new model without a reload

#### Scenario: Silent stream
- **WHEN** an open `/events` stream delivers no `model` event for 30 seconds
- **THEN** the page fetches `/model`, shows itself as disconnected with the reason, freezes its clocks, and opens a new stream, returning to live on the next `model` event

#### Scenario: Server gone
- **WHEN** the connection to the server is lost
- **THEN** the page shows itself as disconnected, not live, and goes live again by itself when the server is back

#### Scenario: Disconnected text stays readable
- **WHEN** the page is disconnected, in the dark or the light theme, at desktop width or 390 px
- **THEN** every text element measures at least 4.5:1 (3:1 for text of 24 px and up) once its opacity and its real background are applied, and the frozen look comes from dimmed lines, nodes and dots and text inks chosen to keep 4.5:1, not from fading the text

## ADDED Requirements

### Requirement: Chat mode
`--chat` SHALL turn on `POST /chat`, `POST /chat/stop`, `GET /chat/dirs` and the page's `GET /chat.js` and `GET /chat.css`, and nothing else, on Unix only; on Windows `--chat` SHALL exit 2 with a message on stderr and no server. It SHALL NOT combine with `--once` or `--snapshot`. At start it SHALL generate a token of 256 bits from the operating system's random source, resolve the chat root and print one line naming the root, and any failure there SHALL exit 2 with a message and no server. The token SHALL be embedded in `/` as `<meta name="team-watch-chat" content="<hex>">` and appear in no other response.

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

Each child SHALL lead its own process group. `POST /chat/stop` for a running turn's session id (the one resumed, or the one the CLI reported) SHALL answer 200 and end the whole group: SIGTERM, a 2 s grace, then SIGKILL; any other session id is 404. On SIGINT or SIGTERM team-watch SHALL end every live group, refuse any `POST /chat` that arrives from then on with 503 and start no child, and exit with 128 plus the signal; on Linux a child SHALL also get SIGKILL if team-watch dies outright.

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

#### Scenario: Shutdown closes admission
- **WHEN** every turn has been stopped for shutdown and a valid `POST /chat` arrives before the process exits
- **THEN** the answer is 503 and no process starts

#### Scenario: Slot freed before exit
- **WHEN** the `exit` event of a turn is on `/events`
- **THEN** that turn no longer counts toward the limit of 2, so a start made on seeing it is accepted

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

### Requirement: Chat directory list
With `--chat`, `GET /chat/dirs` SHALL answer, after the Host check (421) and a single `X-Team-Watch-Token` equal to the launch token (else 403), 200 with `{"root": "<canonical chat root>", "dirs": [<names>], "truncated": <bool>}`: the names of the root's immediate subdirectories (symlinks to directories included), without names that start with `.` or that are not UTF-8, sorted, at most 500. When the root cannot be read it SHALL answer 500 with a message that names the root. It SHALL list nothing below the root and take no path. Without `--chat` the path SHALL be 404.

#### Scenario: Listing
- **WHEN** the root holds the directories `app` and `web`, a file `notes.txt` and a directory `.cache`
- **THEN** `dirs` is `["app", "web"]` and `truncated` is false

#### Scenario: Token required
- **WHEN** the token header is missing, repeated or wrong
- **THEN** the response is 403 and lists nothing

#### Scenario: Flag off
- **WHEN** `GET /chat/dirs`, `/chat.js` or `/chat.css` is requested on a server started without `--chat`
- **THEN** the response is 404

### Requirement: Chat panel
On a server started with `--chat` the page SHALL load `/chat.css` and `/chat.js` and show a `Chat` button in the footer that opens one chat pane between the board and the footer; without `--chat` the page SHALL be unchanged and load neither file. The pane SHALL hold a directory picker filled from `GET /chat/dirs` the first time the pane opens, a prompt box where Enter sends and Shift+Enter adds a line, a Send button and a Stop button, and a log. Each send SHALL be one `POST /chat` with the chosen directory and the token from the page's `<meta name="team-watch-chat">`; the pane SHALL remember the `session_id` from the `session` event of its turns and send it with the next message, and Stop SHALL send it to `POST /chat/stop`. While a turn runs Send SHALL be off, the pane SHALL say a turn is running, and an `exit` event SHALL end that state.

The pane SHALL render `text` as the assistant's message, a `tool_use` as its name and a one-line summary of its input that expands to the whole input, a `tool_result` collapsed and cut to 2000 characters with the cut said, `error` and `result` errors as errors, and `exit` with its code or signal and the standard error tail. Every string from Claude, and every error text of a failed request, SHALL be put in the page with `textContent`, never `innerHTML` or any other parser. The log SHALL stay at the bottom as events arrive unless the user has scrolled up, and SHALL jump to the bottom when the user sends. The pane SHALL take chat events from the page's one `/events` stream, SHALL show only the events of turns it started (never another tab's turns or the replayed ring of earlier turns), SHALL show an event once however often the stream replays it, and SHALL NOT make the board, its keys or its selection behave differently: keys pressed with focus inside the pane SHALL not reach the board's shortcuts. At 390 px the open pane SHALL fit the width with no sideways scroll and leave the board and footer reachable.

#### Scenario: Flag off
- **WHEN** the page is served without `--chat`
- **THEN** it has no Chat button and no request is made for `/chat.js` or `/chat.css`

#### Scenario: A turn end to end
- **WHEN** the owner picks a directory, types a prompt and presses Enter, with a fake `claude` that prints a recorded session
- **THEN** the log shows the owner's message, the assistant text, a tool call and its result, the final text and the exit, in that order, and the session id is kept for the next message

#### Scenario: Text, never markup
- **WHEN** Claude's text, tool name, tool input or tool result holds `<img src=x onerror=...>` or `<script>`
- **THEN** the log shows those characters as text and the page has no new element of that kind and runs no script

#### Scenario: Stop
- **WHEN** a turn is running and the owner presses Stop
- **THEN** one `POST /chat/stop` carries the turn's session id, the turn ends with an `exit` event and Send is on again

#### Scenario: Shift+Enter
- **WHEN** the owner presses Shift+Enter in the prompt box
- **THEN** a new line is added and nothing is sent

#### Scenario: Scroll pinned
- **WHEN** events arrive while the log is at the bottom, and then while the user has scrolled up
- **THEN** the log follows the first and stays where it is for the second

#### Scenario: Reconnect without duplicates
- **WHEN** the event stream drops and reconnects and the server replays events the pane has shown
- **THEN** each event is in the log once

#### Scenario: Another pane's turn
- **WHEN** a turn is started from another tab, or already ran before this page loaded
- **THEN** this pane's log shows none of its events and its next send does not resume its session

#### Scenario: Keys stay in the pane
- **WHEN** focus is on the chat log or a chat button and an arrow key, `?`, `o`, `/` or Esc is pressed with a board job selected
- **THEN** the board selection, filter and help are unchanged, and Esc closes only the pane

#### Scenario: Phone width
- **WHEN** the pane is open at 390 px
- **THEN** it has no sideways scroll, and the footer and the board can still be reached
