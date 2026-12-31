## ADDED Requirements

### Requirement: Captains strip
The page SHALL show, above the flow line and without changing its layout, one card per role in the order chief, eng, designer, reviewer, security, mechanic, librarian, miner. Each card SHALL show an animated sprite, the role name and a count badge of the jobs in that role's hands. The sprite SHALL be idle, working, blocked or done, animated with CSS `steps()` from the active sprite sheet. Blocked and done SHALL draw a "!" and a tick with a dark outline.

#### Scenario: Idle sprites animate
- **WHEN** no job is in a role's hands
- **THEN** its sprite is idle and a `steps()` animation is running under it

#### Scenario: A stuck or Needs you job blocks its role
- **WHEN** a job in a role's hands is stuck or at Needs you
- **THEN** that role's sprite is blocked and its card shows a "!"

#### Scenario: Unknown station
- **WHEN** a station that feeds a role is unknown
- **THEN** the card's badge reads `?` with the reason

### Requirement: Sprite sheet
The sheet SHALL be a PNG of 16 px cells with eight rows in role order and `frames.json` beside it giving the frame count per state per role. team-watch SHALL ship a default sheet of plain geometric figures, one colour per role, and its `frames.json`. The config key `sprites.path` SHALL name a directory holding `sheet.png` and `frames.json`; when set and valid it SHALL replace the default.

#### Scenario: Default sheet
- **WHEN** `sprites.path` is not set
- **THEN** the default sheet is active and no `?` is shown

#### Scenario: Override
- **WHEN** `sprites.path` names a valid directory
- **THEN** its sheet is active and `sprites.source` is `custom`

#### Scenario: Bad path
- **WHEN** `sprites.path` is missing, unreadable or invalid
- **THEN** the default sheet stays active, the strip shows a `?` with the reason as text, and the strip is never blank

### Requirement: Snapshot sheet
`--snapshot` SHALL inline the active sheet as a `data:image/png` URI, because the snapshot CSP allows `img-src data:` only. The live server SHALL serve the active sheet at `/sprites/<rev>.png` and the built-in sheet at `/sprites/default.png`, and nothing else under `/sprites/`.

#### Scenario: Snapshot
- **WHEN** a snapshot is written
- **THEN** the embedded model's `sprites.sheet` is a `data:image/png;base64,` URI and the page shows no CSP violation
