## Why
- Engineer PRs to this repo are opened by the unattended team. Their bodies are not checked against the fleet PR template, so a missing Proof or Risk section is found by a human reviewer instead of a red check.
- The other fleet repos run the reusable `pr-template` check from the org `.github` repo; this one does not.

## What Changes
- New `.github/workflows/pr-template.yml` calls the reusable `pr-template-check.yml` pinned to a full commit SHA, with `ref` set to the same SHA.
- It runs on `ubuntu-latest`: the repo is public, and a self-hosted runner would run fork PR code on the owner's machine.
- `tests/workflows.rs` fails if the file is missing, unpinned, points at another workflow, or names a self-hosted runner. The timeout-minutes test skips jobs that call a workflow, because GitHub rejects `timeout-minutes` there.

## Non-goals
- No `claude-review` workflow.
- No change to `ci.yml`.

## Impact
- `.github/workflows/pr-template.yml`, `tests/workflows.rs`, CHANGELOG.
- From the next PR, a body that breaks the template or a title that breaks the commit format fails the check.
