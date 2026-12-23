# Changelog

## Unreleased

- fix-1: the macOS CI leg runs on `macos-26-intel`; `macos-latest` (Apple silicon) jobs were cancelled after 15 minutes without ever getting a runner.
- feat-1: model 1/2 (group 3, task 3.1 tests and `model::build` of 3.2; ticked with part 2): pure `model::build(&Sources, &Clock)` places each `(repo, issue)` by the ten station rules, keeps unknown per owner (a failed owner or scope shows `unknown` with the reason, record-certain jobs still show, counts that cannot be known are null), cuts "today" at host-local midnight (UTC+11, 25-hour and skipped-midnight days tested), fills engineer slots, orders oldest first and names `needs_you_first`. `questions` is the record's own counter, `reviewed` is null when the PR's labels are unknown, the last good GitHub time survives a failed refresh, rules 8 and 9 need record status `pr`, repo names and PR URLs match case-insensitively, a truncated scope owner makes every station `unknown`, and `concurrency` above 64 is a config error.

- feat-1: sources 4/4 (group 2, tasks 2.1 and 2.2 done): per-owner GitHub board collector, one `gh api graphql` call with three aliased searches; a full search is flagged truncated, GraphQL errors, non-zero exits and timeouts carry their reason.
- feat-1: sources 3/4 (group 2): `Dirs` (TEAM_*_DIR, XDG, HOME fallbacks), read-only `config.json` (owners, concurrency, dispatch_every_minutes) and newest librarian or miner report by file name.
- feat-1: sources 2/4 (group 2): collectors for run records (a partial record is skipped and reported with its reason), topic scope (truncation flagged) and next tick (a null time keeps its reason); design and spec record the companion command output.
- feat-1: command runner (group 2, task 2.2): runs a command under one deadline covering exit and output; on timeout the process group gets SIGTERM, a 2 s grace, then SIGKILL, so traps run and no child outlives it; every failure (spawn, exit, timeout, unreadable output, failed cleanup) is an error carrying the reason. Tests first (2.1).
- docs-2: architecture diagram of the planned v1 (collectors, Sources, pure model::build, tiny_http GET-only server with Host/CSP guard, embedded flow-line page, --once/--snapshot), light/dark SVG pair embedded in the README with its editable HTML sources.
- feat-1: scaffold (Cargo project with the design's crates, toolchain, repo docs) and CI (test, clippy, fmt on ubuntu and macOS; windows build and full tests; gitleaks; page-test job; public-safety scan of every tracked file outside src and all snapshot dirs; page-test job fails if page tests exist without a lockfile).
- docs-1: OpenSpec change feat-1-factory-view (flow-line live view of the do-no-work team) and the direction B design reference.
