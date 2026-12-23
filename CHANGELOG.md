# Changelog

## Unreleased

- feat-1: sources 4/4 (group 2, tasks 2.1 and 2.2 done): per-owner GitHub board collector, one `gh api graphql` call with three aliased searches; a full search is flagged truncated, GraphQL errors, non-zero exits and timeouts carry their reason.
- feat-1: sources 3/4 (group 2): `Dirs` (TEAM_*_DIR, XDG, HOME fallbacks), read-only `config.json` (owners, concurrency, dispatch_every_minutes) and newest librarian or miner report by file name.
- feat-1: sources 2/4 (group 2): collectors for run records (a partial record is skipped and reported with its reason), topic scope (truncation flagged) and next tick (a null time keeps its reason); design and spec record the companion command output.
- feat-1: command runner (group 2, task 2.2): runs a command under one deadline covering exit and output; on timeout the process group gets SIGTERM, a 2 s grace, then SIGKILL, so traps run and no child outlives it; every failure (spawn, exit, timeout, unreadable output, failed cleanup) is an error carrying the reason. Tests first (2.1).
- docs-2: architecture diagram of the planned v1 (collectors, Sources, pure model::build, tiny_http GET-only server with Host/CSP guard, embedded flow-line page, --once/--snapshot), light/dark SVG pair embedded in the README with its editable HTML sources.
- feat-1: scaffold (Cargo project with the design's crates, toolchain, repo docs) and CI (test, clippy, fmt on ubuntu and macOS; windows build and full tests; gitleaks; page-test job; public-safety scan of every tracked file outside src and all snapshot dirs; page-test job fails if page tests exist without a lockfile).
- docs-1: OpenSpec change feat-1-factory-view (flow-line live view of the do-no-work team) and the direction B design reference.
