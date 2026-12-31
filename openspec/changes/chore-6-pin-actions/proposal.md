## Why
- On 28 Dec, all 13 `uses:` in `ci.yml` were on mutable tags, third-party ones included (`dtolnay/rust-toolchain@stable`, `Swatinem/rust-cache@v2`, `taiki-e/install-action@v2`). A moved tag runs new code in a public repo's CI with no review.
- There was no `.github/dependabot.yml`, so pins would go stale.

## What Changes
- Every action in `ci.yml` is pinned to a full commit SHA with a version comment, same majors, no behaviour change. The rust-toolchain step gets `toolchain: stable` explicitly, so the channel no longer depends on the ref or on a default in the pinned commit.
- `.github/dependabot.yml` updates the `github-actions` ecosystem monthly, all actions in one group.

## Non-goals
- No cargo or npm Dependabot ecosystems. No test: the pins are checked by review and by the acceptance grep. `comment-check.yml` and `pr-template.yml` caller pins are handled elsewhere.

## Impact
- `.github/workflows/ci.yml`, `.github/dependabot.yml`, the chore-6 changelog fragment, and the toolchain-step assertion in `tests/workflows.rs`, which now expects a commit-pinned rust-toolchain step with `toolchain: stable`, so Dependabot bumps keep passing.
