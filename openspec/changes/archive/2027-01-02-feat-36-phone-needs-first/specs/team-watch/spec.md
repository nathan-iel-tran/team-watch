## ADDED Requirements

### Requirement: Needs you first on a phone
On a viewport under 600 px wide, when the Needs you count is above 0 or its source is unknown (the state that draws it hot), the page SHALL draw Needs you above the captains strip and the stations. When it is neither it SHALL stay in its place in the flow line. The captains strip SHALL be one horizontally scrollable row. Layout at 600 px and wider SHALL not change.

#### Scenario: Needs you waits
- **WHEN** the page is 390 px wide and Needs you holds a job
- **THEN** the top of Needs you is above the top of the captains strip and above every station

#### Scenario: Keyboard order follows
- **WHEN** Needs you is drawn first on a phone
- **THEN** it is also first in the page order, so Tab reaches its jobs before the strip and the stations, and it returns to the flow line when the page widens

#### Scenario: Focus survives the move
- **WHEN** a Needs you job has focus and the page crosses 600 px in either direction
- **THEN** that job still has focus after Needs you moves

#### Scenario: Nothing waits
- **WHEN** the page is 390 px wide and Needs you holds no job
- **THEN** Needs you keeps its place in the flow line, below the captains strip

#### Scenario: One row
- **WHEN** the page is 390 px wide
- **THEN** all eight captain cards share one row and the strip scrolls sideways

### Requirement: Needs you reason in full
The reason or question of a Needs you row SHALL be shown whole at every width, never clamped to a number of lines.

#### Scenario: A long instruction
- **WHEN** a Needs you row has a reason longer than two lines at 390 px
- **THEN** every line of it is visible
