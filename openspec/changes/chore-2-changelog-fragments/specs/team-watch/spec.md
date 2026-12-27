## ADDED Requirements

### Requirement: Changelog fragments
A change SHALL record its changelog entry as one file `changelog.d/<type-N>.md` holding one non-empty line that is not a bullet and does not start with its ID, and a release folds the fragments into `CHANGELOG.md` and deletes them. Not editing `CHANGELOG.md` outside a release is guidance in `CLAUDE.md`, not enforced by a check.

#### Scenario: Fragment breaks the convention
- **WHEN** a file in `changelog.d/` other than `README.md` is not named `<type>-<N>.md` (lower-case type, N without a leading zero), is empty, has more than one line, is a bullet or starts with its ID
- **THEN** `tests/layout.rs` fails
