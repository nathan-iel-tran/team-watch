## ADDED Requirements

### Requirement: Changelog fragments
A change SHALL record its changelog entry as one file `changelog.d/<type-N>.md` holding one non-empty line that does not start with its ID, and SHALL NOT edit `CHANGELOG.md`, except that a release folds the fragments into it and deletes them.

#### Scenario: Fragment breaks the convention
- **WHEN** a file in `changelog.d/` other than `README.md` is not named `<type>-<N>.md`, is empty, has more than one line or starts with its ID
- **THEN** `tests/layout.rs` fails
