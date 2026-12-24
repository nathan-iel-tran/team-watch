#!/bin/bash
set -eu

if ! command -v cargo >/dev/null 2>&1; then
  echo "team-watch install: cargo not found. Install Rust from https://rustup.rs, open a new terminal, then run this installer again." >&2
  exit 1
fi

source=${BASH_SOURCE[0]}
case $source in
  */*) root=${source%/*} ;;
  *) root=. ;;
esac
cd -- "$root"

cargo install --locked --path .

bin=${CARGO_INSTALL_ROOT:+$CARGO_INSTALL_ROOT/bin}
bin=${bin:-${CARGO_HOME:-${HOME:-}/.cargo}/bin}
echo "team-watch installed in $bin (cargo's default; an install.root in your cargo config moves it)."
if ! command -v team-watch >/dev/null 2>&1; then
  echo "team-watch is not on your PATH. Add $bin to it."
fi
echo "Run team-watch to start it, or team-watch --help for the flags."
