## ADDED Requirements

### Requirement: Page tests run in three CI shards
The CI `page-tests` job SHALL be a matrix of shards numbered exactly `1..=N`, where N is the denominator of the `--test-shard` flag in its test command, placed before the file pattern, so every `tests/page/*.test.mjs` file runs in exactly one shard. A failing shard SHALL NOT cancel the others.

#### Scenario: Every file runs once
- **WHEN** the three shards finish
- **THEN** their test counts add up to the count of one unsharded run and each page-test file ran in exactly one shard

#### Scenario: A shard is dropped
- **WHEN** the matrix lists a different set of shards than `1..=N`
- **THEN** `tests/workflows.rs` fails

### Requirement: JS coverage is merged once from every shard's raw files
Each shard SHALL upload its raw V8 coverage under its own artifact name. `merge-coverage` SHALL read every shard's artifact, run `tests/page/jslcov.mjs` once over all of them, and join the result with the Rust lcov. `diff-coverage` SHALL keep running in enforce mode and SHALL fail when `page-tests` or `merge-coverage` failed.

#### Scenario: Coverage matches an unsharded run
- **WHEN** the merged lcov is compared with the lcov of one unsharded run
- **THEN** the files and lines match, and a line is covered in one exactly when it is covered in the other

#### Scenario: A shard fails
- **WHEN** a shard fails
- **THEN** `merge-coverage` does not run and `diff-coverage` fails rather than being skipped
