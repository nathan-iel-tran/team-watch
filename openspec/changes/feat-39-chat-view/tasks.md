## 1. Flag, routes and checks (PR 1)
- [x] 1.1 Tests first (`tests/chat.rs`): every rejection and the flag-off 405 identity
- [x] 1.2 `src/chat.rs`: token from the OS RNG, chat root resolution, request authorisation, body and path validation
- [x] 1.3 `src/server.rs`: `POST /chat` and `POST /chat/stop` behind `--chat`, body read, 501 after every check
- [x] 1.4 `src/main.rs`: `--chat`, Unix only (exit 2 elsewhere), the token in `/`
- [x] 1.5 Identity text in README.md, CLAUDE.md and `openspec/config.yaml`; README flag, routes and root; the feat-39 changelog fragment

## 2. Session runner, hygiene, events (PR 2)
- [x] 2.1 Tests first with a fake `claude`: argv, stdin, cwd, resume, no bypass flag, 429 on a third turn
- [x] 2.2 Runner: spawn without a shell, own process group, TERM then KILL, stop kills the group
- [x] 2.3 SIGINT/SIGTERM handler and `PR_SET_PDEATHSIG`
- [x] 2.4 `event: chat` on `/events` with its own sequence, the ring, replay by `Last-Event-ID` or `since`, no board generation bump
- [x] 2.5 Replace the 501
- [x] 2.6 Review items from group 1: one status for a path outside the root, `--chat` without HOME when the root variable is set, the token never in `/events`, a real over-cap body, the body read on the head deadline

## 3. Page panel (PR 3)
- [x] 3.1 Page tests first: Claude text, tool names and results render as text, never markup
- [x] 3.2 The chat pane, repo and worktree picker (worktrees listed lazily), send and stop
- [x] 3.3 Screenshots at 390 px and desktop width
- [x] 3.4 `GET /chat/dirs`, `/chat.js` and `/chat.css` behind `--chat`; the page unchanged without it
- [x] 3.5 Group 2 review items: admission closed in `stop_all`, `pipe2(O_CLOEXEC)`, slot freed before `exit`, `getppid()` after `PR_SET_PDEATHSIG`, the `/chat/stop` 200 body in the README
- [x] 3.6 README, diagrams and alt text no longer say GET-only or "reads and never acts"; the feat-1 scenarios restored in the MODIFIED requirement

## 4. Gates
- [x] 4.1 `openspec validate --all --strict`, `cargo test`, clippy, fmt (groups 1 and 2)
