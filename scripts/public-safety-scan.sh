#!/bin/bash
set -u
allowed='example-owner|example-org'
status=0
files=()
for root in "$@"; do
  [ -e "$root" ] || continue
  while IFS= read -r f; do files+=("$f"); done < <(find "$root" -type f | sort)
done
check() {
  local file=$1 pattern=$2 label=$3 hits
  hits=$(grep -nEo "$pattern" "$file" | grep -vE "($allowed)" || true)
  if [ -n "$hits" ]; then
    while IFS= read -r line; do
      echo "public-safety: $file:$line ($label)"
    done <<<"$hits"
    status=1
  fi
}
for f in "${files[@]}"; do
  check "$f" 'github\.com/[A-Za-z0-9_.-]+' 'github url owner'
  check "$f" '[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+#[0-9]+' 'owner/repo#n ref'
  check "$f" '"(nameWithOwner|repo|owner|login)" *: *"[^"]*"' 'owner or repo field'
  check "$f" '(user|org|repo):[A-Za-z0-9_.-]+' 'search qualifier'
done
exit $status
