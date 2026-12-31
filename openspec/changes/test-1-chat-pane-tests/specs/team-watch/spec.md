## ADDED Requirements

### Requirement: Chat pane behaviours are pinned by page tests
Each branch of the chat pane that decides what the reader sees or can press SHALL have a page test that fails when the branch is removed.

#### Scenario: Exit with an error tail
- **WHEN** a turn exits with text on standard error
- **THEN** the exit line shows that text, and an exit with none shows no empty block

#### Scenario: Another pane's turn while a start is pending
- **WHEN** another pane's turn streams while this pane's start request has not been answered
- **THEN** none of that turn is shown in this pane

#### Scenario: Stop while nothing can be stopped
- **WHEN** a start request is pending, or a stop request is in flight
- **THEN** Stop is disabled

#### Scenario: Closing the pane
- **WHEN** the pane is closed with its button or with Escape
- **THEN** focus returns to the Chat button
