## Why
- team-watch #89 went 4+ review rounds on new branches that had no test, and no mechanical check caught them. Most of the blocking instances were in the page script, which runs in a browser, so a Rust-only report would have seen about 1 of 17.
- The fleet has a reusable diff-coverage workflow (from the fleet `.github` repository, pinned at f4447c9) that fails a PR when under 90% of its changed executable lines are covered.

## What Changes
- `ci.yml` `coverage` job (ubuntu, parallel to `test`, so wall time does not grow): `cargo llvm-cov nextest` emits Rust lcov, uploaded as the `coverage-rust` artifact.
- `page-tests` job: with `TEAM_WATCH_JS_COVERAGE` set, `tests/page/browser.mjs` collects Chromium V8 coverage for every page it opens (Playwright `page.coverage`), `tests/page/jscoverage.mjs` maps the page's copy of `assets/app.js` (inline in a snapshot or served) onto the file, and `tests/page/jslcov.mjs` turns the runs into `assets/app.js` line lcov (a line counts when some run's innermost V8 range over it has a count above zero), uploaded as `coverage-js`. No extra browser run and no new dependency: `c8` was tried, but its lockfile entries carry funding URLs that `public-safety-scan.sh` rejects.
- `merge-coverage` job: concatenates the two lcov files into the one `coverage-report` artifact the fleet workflow takes.
- `diff-coverage` job: calls the fleet workflow on pull requests with `mode: enforce`, `threshold: 90`, excluding `tests/**` and fixtures, on `ubuntu-latest` (public repo).
- `tests/workflows.rs` pins the wiring; `tests/page/jscoverage.test.mjs` tests the mapping.

## Non-goals
- No branch protection or required-check change: the job is new and not required; the owner decides.
- Gating is on lines. diff-cover 12.1.1 reads lcov `BRDA` records only to fill lines that have no `DA` record, and its `--branch-coverage` flag needs Cobertura, so a half-taken branch on a covered line is not counted. The reusable workflow passes no such flag either.
- `cargo nextest` stays as is in `test`; coverage is a separate instrumented run.

## Impact
- `.github/workflows/ci.yml`, `tests/workflows.rs`, `tests/page/browser.mjs`, `tests/page/jscoverage.mjs`, `tests/page/jscoverage.test.mjs`, `tests/page/jslcov.mjs`, `.gitignore`, README, the chore-8 changelog fragment.
