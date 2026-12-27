#!/bin/bash
set -eu

if ! command -v cargo >/dev/null 2>&1; then
  echo "team-watch install: cargo not found. Install Rust from https://rustup.rs, open a new terminal, then run this installer again." >&2
  exit 1
fi

source=${BASH_SOURCE[0]}
while [ -L "$source" ]; do
  target=$(readlink "$source")
  case $target in
    /*) source=$target ;;
    *)
      case $source in
        */*) source=${source%/*}/$target ;;
        *) source=$target ;;
      esac
      ;;
  esac
done
case $source in
  */*) root=${source%/*} ;;
  *) root=. ;;
esac
CDPATH='' cd -P -- "$root"

cargo install --locked --path .

bin=${CARGO_INSTALL_ROOT:+$CARGO_INSTALL_ROOT/bin}
bin=${bin:-${CARGO_HOME:+$CARGO_HOME/bin}}
bin=${bin:-${HOME:+$HOME/.cargo/bin}}
if [ -z "$bin" ]; then
  echo "team-watch installed. CARGO_INSTALL_ROOT, CARGO_HOME and HOME are all unset, so where cargo put it is unknown here."
else
  if [ -n "${CARGO_INSTALL_ROOT:-}" ]; then
    echo "team-watch installed in $bin (from CARGO_INSTALL_ROOT)."
  else
    echo "team-watch installed in $bin (cargo's default; an install.root in your cargo config moves it)."
  fi
  found=$(command -v team-watch || true)
  if [ -z "$found" ]; then
    echo "team-watch is not on your PATH. Add $bin to it."
  elif [ -e "$bin/team-watch" ] && ! [ "$found" -ef "$bin/team-watch" ]; then
    echo "team-watch on your PATH is $found, not the one just installed in $bin. Put $bin before it on your PATH."
  fi
fi
echo "Run team-watch to start it, or team-watch --help for the flags."
