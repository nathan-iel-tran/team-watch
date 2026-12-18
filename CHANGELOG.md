# Changelog

## Unreleased

- docs-2: architecture diagram of the planned v1 (collectors, Sources, pure model::build, tiny_http GET-only server with Host/CSP guard, embedded flow-line page, --once/--snapshot), light/dark SVG pair embedded in the README with its editable HTML sources.
- feat-1: scaffold (Cargo project with the design's crates, toolchain, repo docs) and CI (test, clippy, fmt on ubuntu and macOS; windows build and full tests; gitleaks; page-test job; public-safety scan of every tracked file outside src and all snapshot dirs; page-test job fails if page tests exist without a lockfile).
- docs-1: OpenSpec change feat-1-factory-view (flow-line live view of the do-no-work team) and the direction B design reference.
