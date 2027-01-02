## Context
The link is the only secret between the owner and the chat cookie, and it is good for one use. Anything that puts it in a process's arguments gives it to every local user on a host without `hidepid`.

## Decisions

### A redirect page, as Jupyter does
The opener gets `<dir>/open.html`, whose body is a `<meta http-equiv="refresh" content="0;url=<link>">` and a title. No script, so nothing else is needed and no CSP question arises. The browser follows the refresh from `file:` to `http://127.0.0.1:<port>/?chat=<link>`, exactly the request the owner's browser made before. The argument is a plain absolute path, not a `file://` URL, so there is nothing to percent-encode and no scheme to differ between openers: `xdg-open`, `wslview` and macOS `open` take a path and open it with the default HTML handler, and `BROWSER=<program>` gets the path as its one argument as before.

### Where it lives
Under `$XDG_RUNTIME_DIR` when set to an absolute path (a per-user tmpfs, mode 0700, cleared at logout), else the temp directory (`$TMPDIR`, else `/tmp`). The directory is `team-watch-<64 hex digits from the operating system's random source>`, made with `mkdir` mode 0700 (it fails if the name exists, and does not follow a symlink at that name), then the file is made with `create_new` and mode 0600. Neither is chmod-ed afterwards, so there is no window where another user could read or open it. The path is made absolute before it is passed.

### Removal
Both are removed from an `atexit` handler. `std::process::exit` and a normal return from `main` both run it, which covers the signal path in `turns.rs` (which ends with `std::process::exit`) without changing it. The order closes the window in which a signal could leave the directory behind: `main` installs the signal handler first, then `chat_link` registers the directory's path for removal, and only then makes the directory. A removal that finds no directory is silent; one that fails for another reason is one stderr line naming the directory. SIGKILL and a power loss leave the directory; it holds only a spent link once the owner has used it. One window is left open: a signal that arrives while the directory is being made can run the removal between the `mkdir` and the file's creation, which leaves the directory and reports it.

### Failure
If the directory or file cannot be made, or the removal cannot be registered, the opener is dropped from the plan, the reason goes to stderr and the server keeps running, like a failing opener. The link is never passed as an argument as a fallback. The printed link line is unchanged, so the owner can paste it. A directory whose file could not be made is not removed on the spot: it is already registered, so it goes at exit with no second removal path to get wrong.

### Known limit: confined browsers and openers that leave the file system
A snap-confined browser (Ubuntu's default Firefox and Chromium) has a private `/tmp` and may read only `/run/user/<uid>/snap.<name>/` under `$XDG_RUNTIME_DIR`, so it can be refused the page. `wslview` starts a Windows browser, which may not be able to read a path in the Linux file system. The owner then pastes the printed link. This is the same limit Jupyter's redirect file has; a location every snap can read would be under the home directory, which this change does not use because the page holds a live link. Not measured on a snap host or with `wslview` here.

### Not verified here
Linux with a fake `BROWSER` and a fake `xdg-open` is measured. A real browser following the refresh, `wslview` and macOS `open` with a path were not run: they are documented to take a file path and open it with the default HTML handler, and the redirect is the pattern Jupyter uses.
