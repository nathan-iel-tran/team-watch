## Context
team-watch is a std-only HTTP server on loopback. A browser on the same machine, or any page the owner opens in it, can reach `127.0.0.1:<port>`. A route that runs a program must therefore resist cross-site requests and DNS rebinding, not only listen on loopback.

## Decisions

### Opt in, and identical when off
`--chat` is a flag, off by default. Off, `Config.chat` is `None`, the router never looks at `/chat`, and every response is byte-identical to the build before this change (GET only, any POST 405 with `Allow: GET`). Unix only in v1: `--chat` on Windows exits 2 with a message, because process groups, `PR_SET_PDEATHSIG` and the signal handler are Unix designs and a half-working Windows kill is worse than none.

### Why four checks, all required
A request is refused with no side effect unless every one holds:
- Host is `127.0.0.1:<port>` or `localhost:<port>` (the existing check, 421): stops DNS rebinding.
- Origin is exactly `http://127.0.0.1:<port>` or `http://localhost:<port>` (403): a page on another site cannot forge it, and a missing Origin is refused, so a plain `curl` needs the header too. That is deliberate: the page is the only intended client.
- A per-launch token in `X-Team-Watch-Token` (403): 256 bits from the OS RNG (`/dev/urandom`, no crate), compared in constant time, embedded in `/` as a `<meta>` tag and never in `/model`, `/events` or an asset. The page is served only to a request whose Host passed, and without CORS headers, so another origin cannot read it. A token also stops another local user's process that can reach the port but did not read the page.
- `Content-Type: application/json` (415): a cross-site form or plain-text fetch cannot send it without a preflight, and the server sends no CORS headers, so the preflight fails. Only `charset=utf-8` is accepted as a parameter.
- A body of at most 64 KiB (413 over, 400 when missing), read after the head from the announced `Content-Length`. Transfer-Encoding is already refused, so the length is the only framing. The cap is checked before any body byte is read.
Order: Host 421, method 405, Origin 403, token 403, Content-Type 415, length 400/413, body 400/408, path 400/403.

### The chat root
A turn runs in a directory the page names, so the server decides which directories are allowed. The path is canonicalised server-side (symlinks and `..` resolved) and must be a directory inside the canonical chat root, so a symlink inside the root pointing out is refused (403), as is `..`. The root defaults to `~/Github`, can be set in `config.json` as `chat.root` or by `TEAM_WATCH_CHAT_ROOT` (the environment wins), must be absolute and exist, and is canonicalised once at start; a bad root exits 2. The root itself is allowed. Worktrees are listed lazily by the page when the owner opens a repo, not scanned at start, so a large root costs nothing until used.

### Request shape
`POST /chat` takes `{"path": string, "prompt": string, "session_id"?: string}` and `POST /chat/stop` takes `{"session_id": string}`. Unknown fields, wrong types, an empty prompt and a session id that is not 1 to 128 of `[A-Za-z0-9_-]` starting with a letter or digit are 400 (a leading `-` would let the CLI read the id as an option). This session id goes to `--resume` as one argument, never through a shell.

### Group 1 stops at 501
With routes and checks but no runner, every request that passes all checks answers 501, so the checks and their tests land and are reviewed before anything is spawned. Group 2 replaces the 501.

### The child (group 2)
`claude -p --output-format stream-json --verbose --permission-prompts none [--resume <id>]` is spawned directly, with the prompt on stdin and the cwd set to the checked path. `--dangerously-skip-permissions` and any bypass permission mode are never passed; with prompts off the CLI denies what its settings do not allow, which is the safe failure. At most 2 turns run at once and a third gets 429.
Each child gets its own process group (the Runner's `process_group(0)` and its `terminate`: TERM, 2 s, KILL). A SIGINT/SIGTERM handler terminates live children on Ctrl-C, `PR_SET_PDEATHSIG` covers a team-watch that is killed outright on Linux, and stop kills the whole group, so a tool the child started dies with it.

### Events (group 2)
Chat events go out on the existing `/events` as `event: chat` with their own sequence number as the SSE `id`. They never bump the board model's generation and never re-serialise the board. An in-memory ring of about 2,000 events or 4 MiB, whichever is hit first, is replayed on reconnect from `Last-Event-ID` or a `since` parameter. team-watch writes nothing to disk, so a restart loses the chat; the CLI's own session store is what `--resume` reads.

### Who can read chat events
`/events` stays GET, behind the Host check and with no token, because an `EventSource` cannot send a header. Chat events (tool inputs and results included) are therefore readable by any process on this machine that can reach the port, which is the same set that can already read `/model`. A cross-origin page cannot read them (no CORS headers, Host check). Gating chat frames on the token, for example as a query parameter, is a group 3 decision with the page.

### The page (group 3)
Every Claude string, whether text, tool name, tool input or result, goes in with `textContent`, never `innerHTML`, as GitHub text already does.

The panel is its own pair of files, `chat.js` and `chat.css`, served and linked only with `--chat`, so without the flag the page is byte for byte what it was: `/chat.js` and `/chat.css` are 404 and `index.html` is not touched. `app.js` gains one line, a `team-watch:stream` event on `document` carrying each new `EventSource`, because the page keeps one `/events` stream (a second would spend one of the 4 stream slots per tab); `chat.js` is loaded before `app.js` so it hears the first stream. The panel dedupes by the event's sequence id, which is also what makes a manual reconnect (a new `EventSource` has no `Last-Event-ID`, so the server replays the whole ring) show nothing twice. A server restart resets the sequence to 1 and the panel then drops events until the sequence passes its last id; reloading the page clears that, and the lost chat was already lost with the restart. The token is new at every start too, so an old page can send nothing after a restart (403, and the pane says to reload); the turn ids and sessions it remembers are never reused against the new server.

The directory picker needs a listing, and the page cannot read the disk, so `GET /chat/dirs` returns the names of the chat root's immediate subdirectories (repos and their sibling worktrees live side by side there). It takes no path, so it cannot be steered below the root, needs the token (a custom header a cross-site page cannot send) and the Host check, and the page calls it the first time the pane opens, never at load. The chat events stay readable without the token, as decided under "Who can read chat events"; gating them is not done in v1, because an `EventSource` cannot send the header and a query-parameter token would put it in URLs.

The pane docks between the board and the footer, closed by default and opened by a `Chat` footer button, so it takes no board space until used. It uses the page's tokens (Tetsu for the owner's message and focus, ink and secondary text otherwise, vermillion only for errors as the story accent is not for state) and Plex Mono for tool calls.

### Review items from group 2 (done here)
`Turns::stop_all` closes admission first (a later `POST /chat` is 503); the signal pipe comes from `std::io::pipe`, which std opens with `pipe2(O_CLOEXEC)` where the platform has it (a hand-written `cfg` split would hide code from the ubuntu-only clippy); a turn frees its slot before it publishes `exit`; the child re-checks `getppid()` after `PR_SET_PDEATHSIG`, which closes the window in which the parent died before the flag was set.

### Not here
API-key mode: a later change runs the same CLI with `ANTHROPIC_API_KEY` in the child's environment.
