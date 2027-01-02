## 1. Opener page
- [x] 1.1 Tests first: the chat opener's arguments hold no link token and name a 0600 file in a 0700 directory whose body redirects to the link; the non-chat plan and the printed link line are unchanged; a failed write drops the opener and keeps the link line; the file is gone after exit and after a signal
- [x] 1.2 `src/launch.rs`, `src/main.rs`: write the page, hand its path to the opener, remove it at exit, report a failure
- [x] 1.3 Re-measure with the `ps` scraper: no link found, the owner's redeem is the first use

- [x] 1.4 Signal handler and exit removal arranged before the directory is made; tests for a file that cannot be made, a return from `main`, a removal that fails and the error texts

## 2. Docs
- [x] 2.1 README chat section and `BROWSER` line, changelog fragment sec-2
- [x] 2.2 `openspec validate sec-2-opener-link --strict`, `openspec validate --all --strict`, `cargo test`, clippy, fmt
