## ADDED Requirements

### Requirement: Captain sprites animate on the compositor
Every running animation in the captains strip SHALL animate only `transform` or `opacity`, so an idle page does not recalculate style on every frame. A sprite SHALL keep stepping through its state's frames at the same timing: idle 2.4 s, working 0.6 s, blocked 0.5 s, done 1.2 s per loop, and SHALL stay paused while the connection is disconnected.

#### Scenario: Sprite animation properties
- **WHEN** the captains strip is shown
- **THEN** every running animation under it has keyframes of `transform` or `opacity` only

#### Scenario: Frame timing per state
- **WHEN** a sprite is in a state with N frames
- **THEN** it shows each of its N frames in order, one per Nth of the state's loop time, and loops back to the first
