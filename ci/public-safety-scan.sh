#!/bin/bash
# Fails when a file under the given paths names a GitHub owner other than example-owner / example-org.
# Checks github.com URLs, "nameWithOwner"/"repo"/"owner" style values, and owner/repo#N refs.
set -u

allowed='^(example-owner|example-org)$'
status=0

check_owner() {
  local file=$1 owner=$2
  if [[ ! $owner =~ $allowed ]]; then
    echo "public-safety: $file: owner '$owner' is not example-owner or example-org" >&2
    status=1
  fi
}

scan_file() {
  local file=$1 match owner
  while IFS= read -r match; do
    owner=${match#*github.com/}
    owner=${owner%%/*}
    check_owner "$file" "$owner"
  done < <(grep -Eo 'github\.com/[A-Za-z0-9_.-]+' "$file")

  while IFS= read -r match; do
    owner=${match%%/*}
    check_owner "$file" "$owner"
  done < <(grep -Eo '[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+#[0-9]+' "$file")

  while IFS= read -r match; do
    match=${match#*:}
    match=${match#*\"}
    match=${match%\"}
    owner=${match%%/*}
    check_owner "$file" "$owner"
  done < <(grep -Eo '"(nameWithOwner|repo|full_name)"[[:space:]]*:[[:space:]]*"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+"' "$file")
}

for path in "$@"; do
  [[ -e $path ]] || continue
  while IFS= read -r -d '' file; do
    scan_file "$file"
  done < <(find "$path" -type f ! -name '*.woff2' ! -name '*.png' -print0)
done

exit $status
