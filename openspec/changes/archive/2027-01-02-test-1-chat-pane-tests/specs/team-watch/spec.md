## ADDED Requirements

### Requirement: Chat pane behaviours are pinned by page tests
The chat pane's exit error tail, its filter on other panes' turns, the disabled states of Stop, focus on close, the reset of tool names between turns and the Content-Type rule SHALL each have a page test that fails when that behaviour is removed.

#### Scenario: Tool names between turns
- **WHEN** a tool result names a tool call from an earlier, finished turn
- **THEN** the result is shown as `tool result`, not under the earlier tool's name

#### Scenario: Content-Type
- **WHEN** the pane sends a request with no body
- **THEN** it sends no Content-Type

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
