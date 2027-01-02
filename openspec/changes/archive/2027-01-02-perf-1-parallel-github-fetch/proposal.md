## Why
- Speed pass of 26 Dec: `team-watch --once` against a real two-owner team takes a median 5.2 s, and 99% of it is waiting on commands run one after another: `team-status --scope-json` (1.3 s, itself two `gh search repos` calls), then one `gh api graphql` per owner (2.3 s and 1.1 s), then `team-schedule next`. team-watch's own work is about 30 ms.
- The same sequential GitHub refresh runs every 60 s in the live server, so each owner added to `config.json` adds its full query time to how stale the board is when it lands.

## What Changes
- The GitHub collector runs `team-status --scope-json` and every owner's `gh api graphql` at the same time, one thread each, and waits for all of them. Each result is still recorded on its own: one failed owner or a failed scope fails only that source, as before.
- `--once` (and `--snapshot`) run the local, GitHub and schedule collectors at the same time instead of one after another, then build the model from all three as before.
- A panic in any of these threads is re-raised in the caller, as it was when the work ran on the caller's thread.

## Non-goals
- No change to what is read, how often, the timeouts, the model or the page. Still one `gh api graphql` per owner per refresh.
- team-watch still writes nothing, runs no `claude` and reads no logs.
- No cap on the number of owners queried at once: owners come from the owner's own `config.json` and are a handful.
- `team-status --scope-json` calls `gh search repos` twice in a row; that is do-no-work's code, not this repo's.

## Impact
- `src/collect.rs` only. A refresh with N owners takes about as long as its slowest command instead of the sum of all of them.
- `--once` median on the two-owner team: 5.2 s before, measured after in the PR proof.
