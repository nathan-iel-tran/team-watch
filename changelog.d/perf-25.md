Stop the build script watching `.git/index`, so `git status` and `git add` no longer recompile the crate; the build string still changes on every commit, checkout and reset.
