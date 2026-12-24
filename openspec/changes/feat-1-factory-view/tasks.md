## How to work this change
Each group below is one issue and one PR, built by the do-no-work team in this order (later groups depend on earlier ones). Test first in every group. Fixtures use `example-owner/app` style names only. `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean before each commit. The look is `design/refs/flow-line.html` (direction B); `mockups.md` describes it in words.

## 1. Scaffold and CI
- [x] 1.1 `Cargo.toml` with the design's crates, `Cargo.lock`, `rust-toolchain.toml` (stable), `.gitignore`, `CLAUDE.md`, `CHANGELOG.md`, `README.md`, `TODO.md`, `PLAN.md`
- [x] 1.2 CI on GitHub-hosted runners: ubuntu and macOS (test, clippy, fmt), windows (build, unit tests), gitleaks, page tests on ubuntu, and a public-safety scan of fixtures, snapshots and `design/refs` (only `example-owner` / `example-org` names)

## 2. Sources
- [x] 2.1 Tests: fake `team-status`, `team-schedule`, `gh` on PATH; parse records, scope, next tick, board JSON; failure and timeout of each become a source error with the reason; truncated search flagged; config and state read-only
- [x] 2.2 Implement the command runner with timeout and the collectors

## 3. Model
- [x] 3.1 Unit tests: every station rule, rule order (fresh `ready` wins over old records), local-midnight merged filter at UTC+11, order inside a station and `needs_you_first`, collector cadence on an injected clock, scope filter, GitHub-missing fallback, engineer slots, colour order, today counts, overflow
- [x] 3.2 Implement `model::build` as a pure function and `--once`; `insta` snapshots of the fixture models

## 4. Server
- [x] 4.1 Tests: routes, 405, 421 on a foreign, missing or repeated Host, no `Access-Control-*` header, two open streams do not block `/model` and a fifth gets 503, CSP and no-store headers, `/model` JSON, `/events` sends on generation change, port in use exits 1, SSH launch prints the `ssh -L` line and opens nothing
- [x] 4.2 Implement the std HTTP/1.1 server, SSE, browser opener and launch messages

## 5. Page
- [x] 5.1 Page tests (`node:test` + headless browser on a snapshot): a job at each station; four engineers in four repos; each return path occupied, and empty with a faint stroke and words at AA contrast; API error shows `?`; overflow `+<n>`; hostile title stays text (live and snapshot); a `javascript:` PR URL is never linked; served page and snapshot load with zero CSP violations; keys and click selection; 390 px vertical layout with no sideways scroll
- [x] 5.2 Implement `index.html`, `app.css`, `app.js` and the embedded fonts to match direction B; light theme from the design language under `prefers-color-scheme: light`
- [x] 5.3 `--snapshot` writes the self-contained file
- [x] 5.4 Character key shortcuts (WCAG 2.1.4, #29): tests that `o`, `/` and `?` do nothing while typing in a field or with the setting off and work with it on; the `Single-key shortcuts` checkbox in the keys view, kept in `localStorage`; the footer `Keys` and `Filter` buttons; 390 px and desktop screenshots in the PR

## 6. Install, docs and proof
- [x] 6.1 Test: both installers hold `cargo install --locked --path .` and a missing-cargo message
- [x] 6.2 `install.sh`, `install.ps1`, README (install, run, SSH tunnel, flags, keys, data sources, GitHub cost, what it never does), CHANGELOG
- [x] 6.3 The PR shows a browser screenshot of a `--snapshot` built from the fixture sources (desktop and 390 px); a live-data snapshot goes in only if the owner reviews it and says so

## 7. do-no-work companion (separate change and PR in that repo, before group 2 can show scope and tick)
- [x] 7.1 OpenSpec change there: `team-status --scope-json` and `team-schedule next`, read-only, with tests; docs/team.md Day to day points at team-watch (do-no-work change `feat-171-team-watch-flags`, merged as do-no-work PR #131)
