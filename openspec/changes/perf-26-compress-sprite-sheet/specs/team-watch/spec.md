## ADDED Requirements

### Requirement: Compressed default sprite sheet
The generator that writes the built-in sprite sheet SHALL compress its pixel data with deflate, and the checked-in `assets/sprites/sheet.png` SHALL be at most 4,096 bytes and SHALL equal the generator's output byte for byte.

#### Scenario: The checked-in sheet is compressed and exact
- **WHEN** the sheet's zlib stream is inflated by an independent decoder
- **THEN** it yields exactly the drawn scanlines and its Adler-32 matches
- **AND** the file is at most 4,096 bytes
