CI runs the Linux Rust tests once, under coverage, instead of twice (the `coverage` job is folded into `test (ubuntu-latest)`), and the merged coverage report no longer waits for the macOS leg.
