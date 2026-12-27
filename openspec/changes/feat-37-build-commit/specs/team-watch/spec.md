## ADDED Requirements

### Requirement: Build identity
team-watch SHALL record at build time the short git commit hash of the checkout it is built from, with `-dirty` appended when the work tree has uncommitted changes. `--version` SHALL print `team-watch <version> (<build>)`, and the page footer SHALL show the build string. When the build is not from a git checkout the build string SHALL be `unknown (no git checkout)`, and the build SHALL still succeed.

#### Scenario: Version names the commit
- **WHEN** `team-watch --version` runs from a build of a git checkout
- **THEN** the line contains the output of `git rev-parse --short HEAD` for that checkout

#### Scenario: Footer names the commit
- **WHEN** the page is served or written with `--snapshot`
- **THEN** its footer holds the same build string as `--version`

#### Scenario: Dirty inputs
- **WHEN** a file under `src`, `assets`, `Cargo.toml` or `Cargo.lock` differs from HEAD, tracked or untracked
- **THEN** the build string is the hash followed by `-dirty`, and a rebuild after the edit says so

#### Scenario: Git fails
- **WHEN** git is present and the directory is a checkout but a git command fails
- **THEN** the build string is `unknown (git failed)` and the build prints a warning with git's message

#### Scenario: No git checkout
- **WHEN** the crate is built where there is no git checkout
- **THEN** the build succeeds and `--version` and the footer say `unknown (no git checkout)`
