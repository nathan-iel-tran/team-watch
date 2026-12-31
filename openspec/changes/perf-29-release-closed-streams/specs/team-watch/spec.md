## MODIFIED Requirements

### Requirement: Local read-only server
`team-watch` SHALL bind `127.0.0.1` on `--port` (default 7341). Unless started with `--chat` it SHALL serve only `GET` routes (`/`, the embedded assets, `/model`, `/events`) and answer any other method on any path with 405 and `Allow: GET`, and every response SHALL be the same as before `--chat` existed, except that `/app.js` gains an inert `team-watch:stream` event and a `#chat` key guard. It SHALL answer any request whose `Host` is missing, repeated, or not `127.0.0.1:<port>` or `localhost:<port>` with 421, send a Content-Security-Policy of `'self'` sources only with `frame-ancestors 'none'` on every response, and never send an `Access-Control-*` header. The server SHALL be a std-only HTTP/1.1 implementation that never reads a request body (except on the two chat routes of a server started with `--chat`), closes every connection after one response, answers a malformed or ambiguous request with 400, bounds the size of a request head, the time to receive it, the time a client takes to read a response, and the number of open connections, and sends the security headers on every response it can produce, errors included. A slow `/events` stream SHALL NOT delay other requests; at most 4 streams SHALL be open at once; a stream request that finds all 4 slots taken SHALL make every open stream that is not in the middle of a write look, on its own thread and its own socket, without waiting and without reading anything, for a client that has closed, half-closed or reset the connection, and SHALL go on asking for up to 1 second; it SHALL be served as soon as a slot is given up and SHALL get 503 when none is; a stream that ends or stalls, whose client is found to have left, or whose thread panics SHALL have its socket closed and its slot freed; a client that has only left SHALL NOT be reported on standard error; a client that sent bytes after its request head and then closed is found as before, by the next write that fails; a stream SHALL carry an event or a comment at least every 15 seconds, however often it is asked to look. It SHALL open the browser at launch unless `--no-open` is given or it runs under SSH with no display, and SHALL print the URL, plus an `ssh -L` line under SSH. A port in use SHALL exit 1 naming the port. This requirement SHALL replace feat-39's "Local read-only server", of which it keeps every clause and scenario and changes only the clauses on the stream limit and on closing a stream.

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
- **THEN** `/model` answers within one second, and a fifth concurrent `/events` client, the other four still connected, gets 503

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

#### Scenario: Quick reloads
- **WHEN** a client opens `/events` and closes it twenty times in a row on a server that has nothing to send
- **THEN** every one of the twenty is served, without any write to a closed client, and nothing is printed on standard error

#### Scenario: Client closes while a request waits
- **WHEN** four clients hold `/events` open, a fifth request is waiting for a slot, and one of the four then closes
- **THEN** the fifth is served and the other three keep receiving events

#### Scenario: Half-closed stream
- **WHEN** a client shuts the sending side of an open `/events` connection and a fifth stream is requested
- **THEN** the fifth is served and the half-closed client sees its connection closed

#### Scenario: Reset stream
- **WHEN** clients close `/events` connections with an event still unread, so that the connection is reset, whether the stream was idle or in the middle of a write
- **THEN** their slots are freed and nothing is printed on standard error

#### Scenario: Live clients keep their slots
- **WHEN** four clients hold `/events` open and stay, and a fifth stream is requested
- **THEN** the fifth gets 503 no sooner than the wait, nothing is printed on standard error, and each of the four still receives the next event in full, however large

#### Scenario: Client that sent more bytes
- **WHEN** a client holding `/events` open has sent bytes after its request head and a fifth stream is requested
- **THEN** it keeps its slot and receives the next event, and once it closes its slot is freed by the writes that follow

#### Scenario: Requests arriving together
- **WHEN** four clients have closed their streams and twelve stream requests arrive at once
- **THEN** four are served, eight get 503, and no connection is left held but the four streams'

#### Scenario: Comments while a request waits
- **WHEN** a stream request keeps waiting for a slot that four live clients hold
- **THEN** each of the four still receives its comment

#### Scenario: Stream thread panics
- **WHEN** the thread serving a stream panics
- **THEN** its slot and its connection are freed, its client sees the connection closed, and new streams are served

#### Scenario: Stopped with streams open
- **WHEN** the server stops while some stream clients are connected and others have closed
- **THEN** every slot is freed, the connected clients see the stream end, and nothing is printed on standard error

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
