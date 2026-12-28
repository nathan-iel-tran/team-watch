## Why
- On 28 Dec, all 13 `uses:` in `ci.yml` were on mutable tags, third-party ones included (`dtolnay/rust-toolchain@stable`, `Swatinem/rust-cache@v2`, `taiki-e/install-action@v2`). A moved tag runs new code in a public repo's CI with no review.
- There was no `.github/dependabot.yml`, so pins would go stale.

## What Changes
- Every action in `ci.yml` is pinned to a full commit SHA with a version comment, same majors, no behaviour change. `dtolnay/rust-toolchain` gets `toolchain: stable` explicitly, because the `stable` branch no longer supplies the default.
- `.github/dependabot.yml` updates the `github-actions` ecosystem monthly, all actions in one group.

## Non-goals
- No cargo or npm Dependabot ecosystems. No test: the pins are checked by review and by the acceptance grep. `comment-check.yml` and `pr-template.yml` caller pins are handled elsewhere.

## Impact
- `.github/workflows/ci.yml`, `.github/dependabot.yml`, `changelog.d/chore-6.md`, and the toolchain-step assertion in `tests/workflows.rs`, which now expects the pinned `dtolnay/rust-toolchain` line.
