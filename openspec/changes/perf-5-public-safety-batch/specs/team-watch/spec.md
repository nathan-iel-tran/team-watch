## ADDED Requirements

### Requirement: Public-safety scan fails closed
`scripts/public-safety-scan.sh` SHALL report every finding as `public-safety: <file>:<line>:<match> (<check>)`, grouped by file in scan order, and SHALL exit 1 when `grep` itself fails, when `grep` prints a line that names no scanned file, when a scanned file name contains a colon, and when a scanned file is named `-`.

#### Scenario: Several files
- **WHEN** a scan covers several files with findings from different checks and a clean file among them
- **THEN** each finding names its own file, in file order, and the clean file is not named

#### Scenario: Colon in a file name
- **WHEN** a scanned file is named `a:b.md`
- **THEN** the scan exits 1 and says the file name cannot be scanned
