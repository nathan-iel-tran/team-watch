## ADDED Requirements

### Requirement: Filter box falls back to the panel's anchor
When the control that had focus as the filter box opened no longer exists as the box is left with `Esc` or `Enter`, keyboard focus SHALL go to the control the open panel is anchored to (the selected job's pill or its `+<n>` button, the `+<n>` button of an open list, or the `Keys` button while the keys view is open), else to the board, and never to the document body.

#### Scenario: Esc after the opener disappeared
- **WHEN** a job is selected, focus was on another job when `/` opened the box, a live update removes that job, and `Esc` is pressed in the box
- **THEN** the filter is cleared, the box is hidden and focus is on the selected job
