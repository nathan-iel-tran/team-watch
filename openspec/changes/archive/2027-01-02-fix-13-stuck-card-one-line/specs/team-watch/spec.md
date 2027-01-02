## ADDED Requirements

### Requirement: A Stuck card stays on one line
A Stuck card in the Engineers column SHALL show its text on one line, cut with a visible ellipsis when it does not fit, and SHALL have the same height as a plain card. The full text SHALL be available in the `title` of the card's text.

#### Scenario: Long text at a phone width
- **WHEN** a Stuck job has text longer than the card at 390px wide
- **THEN** the card is as tall as a plain card and the text ends in an ellipsis
- **AND** the full text is in the title

#### Scenario: Long text at a desktop width
- **WHEN** a Stuck job has text longer than the card at 1280px wide
- **THEN** the card is as tall as a plain card and the text ends in an ellipsis
- **AND** the full text is in the title
