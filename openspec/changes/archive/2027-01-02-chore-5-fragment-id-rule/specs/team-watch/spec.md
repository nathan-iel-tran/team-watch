## ADDED Requirements

### Requirement: Change ID numbering
A change ID's N SHALL be the highest existing N for that type across `CHANGELOG.md`, `changelog.d/` and open branches, plus 1, and a gap SHALL NOT be reused.

#### Scenario: Fragment line is a list item or leads with an ID label
- **WHEN** a fragment line starts with `- `, `* `, `+ `, a numbered marker, its own ID, or another ID followed by punctuation or nothing
- **THEN** `tests/layout.rs` fails
