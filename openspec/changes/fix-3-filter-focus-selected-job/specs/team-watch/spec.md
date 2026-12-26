## ADDED Requirements

### Requirement: Filter box falls back to the selected job
When the control that had focus as the filter box opened no longer exists as the box is left with `Esc` or `Enter`, keyboard focus SHALL go to the selected job (or its `+<n>` button) while the panel is open, else to the board, and never to the document body.

#### Scenario: Esc after the opener disappeared
- **WHEN** a job is selected, focus was on another job when `/` opened the box, a live update removes that job, and `Esc` is pressed in the box
- **THEN** the filter is cleared, the box is hidden and focus is on the selected job
