## ADDED Requirements

### Requirement: A long claim title is cut with an ellipsis
In the Up next panel, a claim row whose issue title does not fit SHALL show the title on one line, cut with a visible ellipsis. The rank of the row SHALL stay fully visible.

#### Scenario: Long title at a phone width
- **WHEN** a claim has a title longer than the row at 390px wide
- **THEN** the title is on one line and ends in an ellipsis
- **AND** the rank is fully visible

#### Scenario: Long title at a desktop width
- **WHEN** a claim has a title longer than the row at 1280px wide
- **THEN** the title is on one line and ends in an ellipsis
- **AND** the rank is fully visible
