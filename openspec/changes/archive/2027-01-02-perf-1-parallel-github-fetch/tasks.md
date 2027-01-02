## 1. Concurrent fetches
- [x] 1.1 Tests first (`tests/collectors.rs`): fakes that only answer once every other command of the refresh has started; red while the commands run one after another
- [x] 1.2 `src/collect.rs`: `fetch_github` runs the scope and each owner's board on its own scoped thread; `collect_once` runs the three collectors at once; panics are re-raised

## 2. Docs and gates
- [x] 2.1 CHANGELOG perf-1
- [x] 2.2 Before and after `--once` timings (n >= 5, same machine) in the PR proof
- [x] 2.3 `openspec validate perf-1-parallel-github-fetch --strict` clean; `cargo test`, clippy, fmt
