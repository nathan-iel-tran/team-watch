## Why
- team-watch #89 went 4+ review rounds on new branches that had no test, and no mechanical check caught them.
- The fleet has a reusable diff-coverage workflow (`nathan-iel-tran/.github`, pinned at f4447c9) that fails a PR when under 90% of its changed executable lines are covered.

## What Changes
- `ci.yml` gets a `coverage` job (ubuntu, parallel to `test`, so wall time does not grow): `cargo llvm-cov nextest` emits one lcov file, uploaded as the `coverage-report` artifact.
- `ci.yml` gets a `diff-coverage` job that calls the fleet workflow on pull requests with `mode: enforce`, `threshold: 90`, excluding `tests/**` and fixtures, on `ubuntu-latest` (public repo).
- `tests/workflows.rs` pins the wiring: the llvm-cov tool version, the artifact name, the SHA pin matching `ref`, enforce mode, the threshold and the hosted runner.

## Non-goals
- No branch protection or required-check change: the job is new and not required; the owner decides.
- `assets/app.js` runs in a headless browser, which `node --test` cannot measure, so JS lines are not in the report and are not counted. Browser coverage is a follow-up.
- `cargo nextest` stays as is in `test`; coverage is a separate instrumented run.

## Impact
- `.github/workflows/ci.yml`, `tests/workflows.rs`, `changelog.d/chore-8.md`.
