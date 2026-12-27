## ADDED Requirements

### Requirement: PR body check
Every pull request SHALL run the fleet `pr-template` check from a workflow pinned to a full commit SHA, on a GitHub-hosted runner.

#### Scenario: Body skips a template section
- **WHEN** a pull request body lacks a required template section
- **THEN** the `pr-template` check fails

#### Scenario: Workflow drifts
- **WHEN** `pr-template.yml` is missing, uses a branch or short ref, or names a self-hosted runner
- **THEN** `tests/workflows.rs` fails
