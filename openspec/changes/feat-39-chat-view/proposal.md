## Why
- The owner wants one chat pane beside the factory board: type a request, have team-watch run the Claude Code CLI in a chosen repo, and watch messages, tool calls and results stream live. Today team-watch only reads and never runs `claude`, so the owner switches to a terminal for every conversation. The owner has approved changing that identity.

## What Changes
- A `--chat` flag, off by default. With it off the server behaves as before: GET only, any POST gets 405, no token anywhere, and every response is the same except `/app.js`, which gains an inert `team-watch:stream` event and a `#chat` key guard.
- With it on, two JSON routes, `POST /chat` (start a turn) and `POST /chat/stop`, plus `GET /chat/dirs` (the chat root's subdirectories, for the picker) and the page's `/chat.js` and `/chat.css`; the POST routes sit behind a Host check, an exact Origin check, a per-launch token, `Content-Type: application/json` and a 64 KiB body cap, and a chat root that every path must resolve inside.
- Per turn, the CLI runs as `claude -p --output-format stream-json --verbose --permission-prompts none [--resume <id>]`, directly and never through a shell, with the prompt on stdin, in its own process group, at most 2 at once, and stops with team-watch. Its events stream on `/events` as `event: chat` from an in-memory ring. team-watch writes nothing to disk.
- A chat panel on the page that renders every Claude string with `textContent`.
- The identity text in README, CLAUDE.md and `openspec/config.yaml` becomes: read-only unless started with `--chat`.

This change lands in three PRs, one per task group in `tasks.md`:
1. Flag, routes, Origin, token and Content-Type checks, the chat root, the identity text. `POST /chat` and `POST /chat/stop` answer 501 after every check passes, because no runner exists yet.
2. Session runner, process hygiene, chat events and ring.
3. Page panel.

## Non-goals
- API-key mode. A later change runs the same CLI with `ANTHROPIC_API_KEY` in the child's environment.
- Windows. `--chat` exits 2 there in v1.
- Any bypass of the CLI's permission model: `--dangerously-skip-permissions` and bypass permission modes are never passed.
- Persisting transcripts, prompts or tokens. The ring is memory only.
- Reading run logs or transcripts from disk; the chat shows only what its own child prints.
- Listening beyond `127.0.0.1`, CORS, or any non-JSON body.

## Safety statement
- Writes: team-watch itself still writes nothing to GitHub, the state or config directories, or any file. With `--chat`, the Claude Code CLI it starts acts in the chosen repo under the CLI's own permission rules; that is the one new way anything changes, and it needs the flag.
- Runs `claude`: only with `--chat`, in groups 2 onward; group 1 runs nothing.
- Reads logs: no.

## Impact
- New flag, five routes (`POST /chat`, `POST /chat/stop`, `GET /chat/dirs`, `/chat.js`, `/chat.css`), one env var (`TEAM_WATCH_CHAT_ROOT`) and one optional `config.json` key (`chat.root`). No new dependency: the token comes from `/dev/urandom` through `std`.
- With `--chat` off, every response is byte-identical to today except `/app.js`, which gains an inert `team-watch:stream` event and a `#chat` key guard.
