## ADDED Requirements

### Requirement: The sprite writer tests run cheaply in a debug build
The sprite writer's round-trip and window tests SHALL use an inflate helper that decodes from prebuilt tables, and the generator's match search SHALL compare candidates in blocks, so that the `sprites::` tests together use under two seconds of user CPU in a debug build, with the generator's output unchanged.

#### Scenario: Generator output
- **WHEN** the generator writes the default sheet
- **THEN** the bytes equal those the byte-at-a-time search wrote
