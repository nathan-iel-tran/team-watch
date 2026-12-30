## Why
- Three independent reviews of the chat feature (feat-39) found that the launch token was served to any local process that could reach the port, so it stopped nothing but a cross-site page; that a turn could not be stopped before its session event, after a page reload or when it hung; that a background process holding the child's pipe kept a turn slot and delayed its `exit`; and that SIGHUP, SIGQUIT and the normal return path left children running.

## What Changes
- The page no longer carries the token. The launch prints a one-use link (`/?chat=<link>`); the first request that presents it gets an `HttpOnly; SameSite=Strict` cookie, and the link is dead afterwards. `POST /chat`, `POST /chat/stop`, `GET /chat/dirs`, `GET /chat/turns` and the chat frames of `/events` need that cookie (401 without it). The board model on `/model` and `/events` stays as open as before.
- Turns stop by the turn id the server assigned (`POST /chat/stop` takes `turn` or `session_id`), `GET /chat/turns` lists the live ones so a reloaded page can adopt and stop them, and a turn that runs past `TEAM_WATCH_CHAT_TURN_TIMEOUT` seconds (default 1800) is ended like a stop.
- A turn's slot is freed when its child is reaped; readers are given 2 s after that and are then left behind with an `error` event; `exit` is published before the turn leaves the running list.
- SIGHUP and SIGQUIT end the turns like SIGINT and SIGTERM, a second signal while they end exits at once, and the normal end of `serve` ends them too.
- `--chat` exits 2 when `claude` is not on `PATH`. `/chat/dirs` omits symlinks that leave the root and reports a stat failure. Read failures of the child's pipes are reported, not dropped.
- `chat.js` is covered by the 90 % diff-coverage gate, and that job fails instead of skipping when its input job fails.
- Docs: design and README say who can read what; the module map lists `turns.rs` and `chat_events.rs`.

## Non-goals
- Not a defence against another process of the same user, which can read the browser's cookies, the process list and the CLI's own files anyway.
- No change to `--permission-prompts none`, which is a real CLI flag.
- The child keeps the full environment, `ANTHROPIC_API_KEY` included: the CLI needs `HOME`, `PATH` and its credentials, and API-key mode is a later change. Documented, not scrubbed.
- No change to what team-watch writes, reads or runs beyond feat-39: nothing is written to disk, no logs are read, `claude` runs only with `--chat`.

## Supersedes
- Where feat-39's spec delta says the `X-Team-Watch-Token` header, the `<meta name="team-watch-chat">` tag, 403 for a bad token, `Stop` only by `session_id`, a chat frame open to any stream, or `GET /chat/dirs` behind the token, the requirements here win; feat-39's "Slot freed before exit" scenario still holds (the slot frees at reap, which is before `exit`).

## Impact
- `src/chat.rs`, `src/server.rs`, `src/turns.rs`, `src/page.rs`, `src/launch.rs`, `src/main.rs`, `assets/chat.js`, `tests/`, `.github/workflows/ci.yml`, `tests/page/jscoverage.mjs`, README, `openspec/config.yaml`, feat-39 design, a changelog fragment. No new dependency.
