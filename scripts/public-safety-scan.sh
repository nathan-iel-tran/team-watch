#!/bin/bash
set -u
allowed='example-owner|example-org|\{[a-z_]+\}'
upstream='gitleaks|rust-lang|rsms'
slug='[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+'
not_slugs='text/(html|javascript|css|event-stream)|application/(json|octet-stream)|font/woff2|image/svg\+xml|\.\.?/[a-z.]+|\./[a-z.]+|Australia/Sydney|librarian/[0-9-]+\.json|HTTP/[0-9.]+|(\.github|assets|design|docs|openspec|scripts|src|tests)/[A-Za-z0-9_.-]+'
q="[\"'\`]"
str="\"[^\"]*\"|'[^']*'|\`[^\`]*\`"
status=0
files=()

if [ "$#" -gt 0 ]; then
  for root in "$@"; do
    if [ ! -d "$root" ]; then
      echo "public-safety: scan root $root does not exist"
      exit 1
    fi
    while IFS= read -r f; do files+=("$f"); done < <(find "$root" -type f | sort)
  done
else
  top=$(git rev-parse --show-toplevel) || exit 1
  cd "$top" || exit 1
  listing=$(mktemp) || exit 1
  trap 'rm -f "$listing"' EXIT
  git ls-files -z >"$listing"
  rc=$?
  if [ "$rc" -ne 0 ]; then
    echo "public-safety: git ls-files exited $rc"
    exit 1
  fi
  while IFS= read -r -d '' f; do
    case "$f" in
      *.png | *.woff2) continue ;;
      src/*/snapshots/* | src/snapshots/* | */snapshots/* | snapshots/*) ;;
      src/*) continue ;;
    esac
    if [ -L "$f" ] || [ ! -f "$f" ]; then
      echo "public-safety: $f (tracked but not a regular file: a symlink, a directory or missing, so it cannot be scanned)"
      exit 1
    fi
    files+=("$f")
  done <"$listing"
fi

[ "${#files[@]}" -gt 0 ] || exit 0
for f in "${files[@]}"; do
  case "$f" in
    *:*)
      echo "public-safety: $f (a file name with a colon cannot be scanned)"
      exit 1
      ;;
    -)
      echo "public-safety: - (grep reads a file named - as standard input, so it cannot be scanned)"
      exit 1
      ;;
  esac
done

out=()
at=0
HITS=""

print_findings() {
  for i in "${!files[@]}"; do printf '%s' "${out[i]-}"; done
}

grep_all() {
  local rc=0
  HITS=$(grep -HnEo -- "$@") || rc=$?
  if [ "$rc" -gt 1 ]; then
    print_findings
    echo "public-safety: grep exited $rc on pattern $1"
    exit 1
  fi
  at=0
}

locate() {
  local file=${1%%:*}
  while [ "$at" -lt "${#files[@]}" ]; do
    [ "${files[at]}" = "$file" ] && return 0
    at=$((at + 1))
  done
  echo "public-safety: unexpected grep output: $1"
  status=1
  return 1
}

report() {
  out[at]="${out[at]-}public-safety: $1:$2 ($3)"$'\n'
  status=1
}

check() {
  local pattern=$1 label=$2 ok="(${3:-$allowed})" line hit
  grep_all "$pattern" "${files[@]}"
  while IFS= read -r line; do
    [ -z "$line" ] && continue
    locate "$line" || continue
    hit=${line#*:}
    [[ $hit =~ $ok ]] && continue
    report "${files[at]}" "$hit" "$label"
  done <<<"$HITS"
}

check_keyed() {
  local keys=$1 mode=$2 label=$3 line file hit n body val
  grep_all "(^|[^A-Za-z0-9_.-])$q?($keys)$q? *: *(\[[^]]*\]|$str)" "${files[@]}"
  while IFS= read -r line; do
    [ -z "$line" ] && continue
    locate "$line" || continue
    file=${files[at]}
    hit=${line#*:}
    n=${hit%%:*}
    body=${hit#*:}
    while IFS= read -r val; do
      val=${val:1:${#val}-2}
      case "$mode" in
        owner) [[ "$val" =~ ^($allowed)$ ]] || report "$file" "$n:$val" "$label" ;;
        repo) [[ "$val" =~ ^($allowed)(/|$) ]] || report "$file" "$n:$val" "$label" ;;
        slug)
          [[ "$val" =~ ^$slug$ ]] || continue
          [[ "$val" =~ ^($allowed)/ ]] || report "$file" "$n:$val" "$label"
          ;;
      esac
    done < <(printf '%s\n' "${body#*:}" | grep -oE "$str" || true)
  done <<<"$HITS"
}

check_bare_slugs() {
  local line hit f skip="$q($allowed)/|$q($not_slugs)$q" scanned=()
  for f in "${files[@]}"; do
    case "$f" in *.rs | *.sh | *.toml | *.lock | package-lock.json) ;; *) scanned+=("$f") ;; esac
  done
  [ "${#scanned[@]}" -gt 0 ] || return 0
  grep_all "$q$slug$q" "${scanned[@]}"
  while IFS= read -r line; do
    [ -z "$line" ] && continue
    locate "$line" || continue
    hit=${line#*:}
    [[ $hit =~ $skip ]] && continue
    report "${files[at]}" "$hit" 'owner/repo string'
  done <<<"$HITS"
}

check 'github\.com/[A-Za-z0-9_.-]+' 'github url owner' "$allowed|$upstream"
check "$slug#[0-9]+" 'owner/repo#n ref'
check_keyed 'owner|owners|login|org|orgs|truncated_owners|incomplete_owners' owner 'owner field'
check_keyed 'repo|nameWithOwner|full_name' repo 'repo field'
check_keyed 'repos' slug 'repo list'
check_keyed 'name' slug 'owner/repo name'
check_bare_slugs
check '(user|org|repo):[A-Za-z0-9_.-]+' 'search qualifier'
print_findings
exit $status
