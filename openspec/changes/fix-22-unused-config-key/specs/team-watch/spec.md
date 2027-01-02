## MODIFIED Requirements
### Requirement: Read-only sources
team-watch SHALL read the run records from `team-status --json`, the scope from `team-status --scope-json`, the next dispatcher tick from `team-schedule next`, the newest librarian and miner records under `$TEAM_STATE_DIR`, `owners` and `concurrency` from `$TEAM_CONFIG_DIR/config.json`, and labels, PR state and checks from one `gh api graphql` query per owner per GitHub refresh. It SHALL ignore every other key of `config.json`, whatever its value. It SHALL NOT write to GitHub, `$TEAM_STATE_DIR` or `$TEAM_CONFIG_DIR`, and SHALL NOT read run logs, transcripts or `HANDOFF.md`. It SHALL NOT run `claude` unless it was started with `--chat`.

#### Scenario: Bounded GitHub calls
- **WHEN** the config has two owners and 30 open team issues
- **THEN** one GitHub refresh makes exactly two `gh api graphql` calls of its own (the scope search inside `team-status --scope-json` is that command's, and the fake `team-status` makes none) and no per-issue call

#### Scenario: Nothing written
- **WHEN** `team-watch --once` runs against fixture sources
- **THEN** the fake `gh` log holds only `api graphql` calls and the config and state directories are unchanged

#### Scenario: A key team-watch does not use
- **WHEN** `config.json` holds `"dispatch_every_minutes": "10"` and every other source is good
- **THEN** `team-watch --once` exits 0 and places the board as usual

#### Scenario: A key team-watch uses, badly set
- **WHEN** `config.json` holds `"concurrency": "2"`
- **THEN** the config source fails with an error that names the file
