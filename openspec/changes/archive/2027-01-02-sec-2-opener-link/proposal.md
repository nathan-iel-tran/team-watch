## Why
- sec-1 passed the one-use chat link to the browser opener as an argument. On Linux `/proc/<pid>/cmdline` is world-readable and `/proc` has no `hidepid`, so another local user could read the link from `ps` while the opener (or a browser it started fresh, which keeps the URL in its arguments) ran, redeem it first, get the chat cookie and run `claude` as the owner. The owner then saw a 403. sec-1's design recorded this as a residual with `--no-open` as the workaround. Measured before: a scraper loop over `ps -eo args` found the link and redeemed it, and the owner's redeem was then 403, 1 run of 1.

## What Changes
- With `--chat` and a browser opener to run, team-watch writes a small HTML page that redirects to the link (`<meta http-equiv="refresh">`, no script) into a new directory only the owner can read (mode 0700, the file 0600, both created with those modes), and the opener receives that file's path instead of the link. The link is no longer in any process's arguments.
- The directory is under `$XDG_RUNTIME_DIR` when that is an absolute path, else under the temp directory. It and the file are removed when team-watch ends: the normal end and the signal exits (SIGINT, SIGTERM, SIGHUP, SIGQUIT). A SIGKILL leaves them behind; `$XDG_RUNTIME_DIR` is cleared by the system at logout.
- When the page cannot be written, team-watch reports it on stderr, runs no opener and does not fall back to the link as an argument; the link line still prints.
- The terminal line `chat link (works once): <url>` is unchanged, and so is everything without `--chat`: the opener still gets the plain URL.

## Non-goals
- No defence against a process of the same user, which can read the file, the cookie store and the process list anyway.
- `--no-open` and a pasted link stay the way for a host where the owner does not trust the temp directory.
- No change to the link, the cookie or any route.

## Supersedes
- sec-1's requirement "Chat access cookie" clause "print, and pass to the browser opener, the URL" and the residual in sec-1's design (the link readable from the opener's arguments, with `--no-open` as the workaround) for the default path.

## Impact
- `src/launch.rs`, `src/main.rs`, `tests/launch.rs`, `tests/binary.rs`, README, a changelog fragment. No new dependency.
