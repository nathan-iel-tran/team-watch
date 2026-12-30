## MODIFIED Requirements

### Requirement: Chat access cookie
With `--chat`, team-watch SHALL generate at start two independent values of 256 bits from the operating system's random source: a link token and a session value. It SHALL print the URL `http://127.0.0.1:<port>/?chat=<link token>` and SHALL put neither value in any response body, in `/model`, in `/events` or in an asset. When a browser opener is to run, team-watch SHALL NOT pass it the link token or the URL, in any argument or environment variable; it SHALL pass the absolute path of an HTML file as the opener's one URL argument instead, as the requirement "Chat opener page" says. `GET /?chat=<value>` after the Host check SHALL, when the value equals the link token (compared in constant time) and the link has not been used, mark it used and answer 302 to `/` with `Set-Cookie: team_watch_chat_<tag>=<session value>; HttpOnly; SameSite=Strict; Path=/` (`<tag>` the first 8 characters of the session value, so two instances do not share a name); any other value, or a second use, SHALL be 403 with no cookie. `POST /chat`, `POST /chat/stop`, `GET /chat/dirs` and `GET /chat/turns` SHALL, after their Host (and for POST, method and Origin) checks, answer 401 unless the request has exactly one cookie named `team_watch_chat_<tag>` equal to the session value. A chat frame SHALL be sent on `/events` only to a request that has that cookie. The `X-Team-Watch-Token` header is no longer read. This requirement SHALL replace sec-1's "Chat access cookie", of which it keeps every clause except "and pass to the browser opener".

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

#### Scenario: The opener never sees the link
- **WHEN** team-watch is started with `--chat` and a `BROWSER` that records its arguments and process list entry
- **THEN** no argument it received, and no `/proc/<pid>/cmdline` of it or of team-watch, holds the link token

## ADDED Requirements

### Requirement: Chat opener page
With `--chat`, when a browser opener is to run, team-watch SHALL write, before it starts the opener, a directory named `team-watch-<64 lower-case hex digits from the operating system's random source>` created with mode 0700 and in it a file `open.html` created with mode 0600, both with those modes from the start and never widened. The directory SHALL be under `$XDG_RUNTIME_DIR` when that is set to an absolute path, else under the temp directory (`$TMPDIR`, else `/tmp`). The file SHALL be an HTML document whose only active content is `<meta http-equiv="refresh" content="0;url=<link URL>">`, with no script. The opener's arguments SHALL be what they are without `--chat` with the absolute path of that file where the URL was. The terminal line `chat link (works once): <link URL>` SHALL still be printed. The directory and file SHALL be removed when team-watch exits normally and when it exits on SIGINT, SIGTERM, SIGHUP or SIGQUIT; the handler for those signals SHALL be installed, and the removal arranged, before the directory is made. A removal that fails SHALL be reported on one line on standard error naming the directory and not the link. When the directory or file cannot be made, team-watch SHALL print one line on standard error naming the failure, SHALL run no opener, SHALL NOT pass the link in any form to one, and SHALL keep serving. Without `--chat`, and with `--chat` when no opener is to run (`--no-open`, or SSH with no `DISPLAY` and no `BROWSER`), no file SHALL be written and the opener's arguments SHALL be unchanged.

#### Scenario: Opener argument
- **WHEN** team-watch starts with `--chat` and `BROWSER` names a program
- **THEN** the program's one argument is the absolute path of a file named `open.html` with mode 0600 in a directory with mode 0700, and the file's body redirects to the printed link

#### Scenario: Removed at exit
- **WHEN** team-watch is stopped by SIGTERM, or returns from `main`
- **THEN** the directory and the file no longer exist

#### Scenario: Removal fails
- **WHEN** the directory cannot be removed at exit
- **THEN** one line on standard error names the directory and does not hold the link

#### Scenario: Plain launch unchanged
- **WHEN** team-watch starts without `--chat`
- **THEN** the opener receives the URL as before and no file is written

#### Scenario: Page cannot be written
- **WHEN** the directory cannot be made
- **THEN** stderr names the failure, no opener runs, the link line is printed and the server answers
