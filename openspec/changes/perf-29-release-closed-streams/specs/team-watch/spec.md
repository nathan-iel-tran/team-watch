## MODIFIED Requirements

### Requirement: Local read-only server
`team-watch` SHALL bind `127.0.0.1` on `--port` (default 7341). Unless started with `--chat` it SHALL serve only `GET` routes (`/`, the embedded assets, `/model`, `/events`) and answer any other method on any path with 405 and `Allow: GET`, and every response SHALL be the same as before `--chat` existed, except that `/app.js` gains an inert `team-watch:stream` event and a `#chat` key guard. It SHALL answer any request whose `Host` is missing, repeated, or not `127.0.0.1:<port>` or `localhost:<port>` with 421, send a Content-Security-Policy of `'self'` sources only with `frame-ancestors 'none'` on every response, and never send an `Access-Control-*` header. The server SHALL be a std-only HTTP/1.1 implementation that never reads a request body (except on the two chat routes of a server started with `--chat`, and except that an open `/events` stream reads and discards what its client sends, only to notice the client hanging up), closes every connection after one response, answers a malformed or ambiguous request with 400, bounds the size of a request head, the time to receive it, the time a client takes to read a response, and the number of open connections, and sends the security headers on every response it can produce, errors included. A slow `/events` stream SHALL NOT delay other requests; at most 4 streams SHALL be open at once and a fifth SHALL get 503; a stream that ends or stalls, or whose client closes or half-closes the connection, SHALL have its socket closed and its slot freed, and a client that closes SHALL free its slot without waiting for the next event or comment; a stream SHALL carry an event or a comment at least every 15 seconds. A stream the server ends SHALL leave no thread reading its socket, at once on Linux and macOS and within two seconds on Windows, where the thread that watches for the hang-up reads again once a second because a shutdown does not end a read that is already waiting. A stream whose hang-up watch cannot start, or whose watch fails for a reason other than the client leaving, SHALL end with one line on standard error naming the reason; a client that has only left SHALL NOT be reported. It SHALL open the browser at launch unless `--no-open` is given or it runs under SSH with no display, and SHALL print the URL, plus an `ssh -L` line under SSH. A port in use SHALL exit 1 naming the port. This requirement SHALL replace feat-39's "Local read-only server", of which it keeps every clause and scenario and changes only the body-reading and stream-closing clauses.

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

#### Scenario: Closed stream
- **WHEN** four clients hold `/events` open on a server that has nothing to send, and all four close
- **THEN** every slot is free without any write, and a fifth stream opened afterwards is served

#### Scenario: Half-closed stream
- **WHEN** a client shuts the sending side of an open `/events` connection
- **THEN** its slot is freed

#### Scenario: Quiet or chatty client that stays
- **WHEN** a client holds `/events` open and sends nothing for longer than the head deadline, or keeps sending bytes
- **THEN** it keeps its slot and receives the next event

#### Scenario: Stream ended by the server
- **WHEN** the server stops, or drops a stream whose client stopped reading, while the clients hold `/events` open and stay connected
- **THEN** no thread is left reading their sockets, and standard error holds nothing for the stop and only the one line that reports each stall

#### Scenario: Client gone while an event is being sent
- **WHEN** a client closes an `/events` connection with an event still unread, so that the connection is reset under a write
- **THEN** its slot is freed, no thread is left reading its socket and nothing is printed on standard error

#### Scenario: Watch cannot start
- **WHEN** a second handle on the socket cannot be made, the socket refuses its timeout with no error pending, or no thread can be started
- **THEN** the connection is closed with nothing sent, its slot is freed and one line on standard error names that reason, and a socket that refuses its timeout because the client already reset it counts as a client that left, which is not reported

#### Scenario: Watch fails
- **WHEN** the read that watches for the hang-up fails for a reason other than the client leaving
- **THEN** one line on standard error names the reason and the slot is freed; an interrupted read is retried and a reset is not reported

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
