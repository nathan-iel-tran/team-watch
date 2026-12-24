#!/bin/bash
set -u
allowed='example-owner|example-org|\{[a-z_]+\}'
upstream='gitleaks|rust-lang|rsms'
slug='[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+'
not_slugs='text/(html|javascript|css|event-stream)|application/(json|octet-stream)|font/woff2|image/svg\+xml|\.\.?/[a-z.]+|\./[a-z.]+|Australia/Sydney|librarian/[0-9-]+\.json'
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
  while IFS= read -r f; do
    case "$f" in
      src/*/snapshots/* | src/snapshots/* | */snapshots/* | snapshots/*) ;;
      src/*) continue ;;
    esac
    [ -f "$f" ] && files+=("$f")
  done < <(git ls-files)
fi

report() {
  echo "public-safety: $1:$2 ($3)"
  status=1
}

check() {
  local file=$1 pattern=$2 label=$3 ok=${4:-$allowed} hits line
  hits=$(grep -nEo "$pattern" "$file" | grep -vE "($ok)" || true)
  [ -z "$hits" ] && return
  while IFS= read -r line; do report "$file" "$line" "$label"; done <<<"$hits"
}

# check_keyed FILE KEYS MODE LABEL: every string value (or array element) after KEYS.
# MODE owner: value must be an allowed name. repo: value must start with an allowed name.
# MODE slug: only owner/repo-shaped values are checked, and must start with an allowed name.
check_keyed() {
  local file=$1 keys=$2 mode=$3 label=$4 hit n body val
  while IFS= read -r hit; do
    [ -z "$hit" ] && continue
    n=${hit%%:*}
    body=${hit#*:}
    while IFS= read -r val; do
      val=${val#\"}
      val=${val%\"}
      case "$mode" in
        owner) [[ "$val" =~ ^($allowed)$ ]] || report "$file" "$n:$val" "$label" ;;
        repo) [[ "$val" =~ ^($allowed)(/|$) ]] || report "$file" "$n:$val" "$label" ;;
        slug)
          [[ "$val" =~ ^$slug$ ]] || continue
          [[ "$val" =~ ^($allowed)/ ]] || report "$file" "$n:$val" "$label"
          ;;
      esac
    done < <(printf '%s\n' "${body#*:}" | grep -oE '"[^"]*"' || true)
  done < <(grep -nEo "\"($keys)\" *: *(\[[^]]*\]|\"[^\"]*\")" "$file")
}

check_bare_slugs() {
  local file=$1 hits line
  case "$file" in *.rs | *.sh | *.toml | *.lock | package-lock.json) return ;; esac
  hits=$(grep -nEo "\"$slug\"" "$file" | grep -vE "\"($allowed)/|\"($not_slugs)\"" || true)
  [ -z "$hits" ] && return
  while IFS= read -r line; do report "$file" "$line" 'owner/repo string'; done <<<"$hits"
}

for f in ${files[@]+"${files[@]}"}; do
  check "$f" 'github\.com/[A-Za-z0-9_.-]+' 'github url owner' "$allowed|$upstream"
  check "$f" "$slug#[0-9]+" 'owner/repo#n ref'
  check_keyed "$f" 'owner|owners|login|org|orgs' owner 'owner field'
  check_keyed "$f" 'repo|nameWithOwner|full_name' repo 'repo field'
  check_keyed "$f" 'repos' slug 'repo list'
  check_keyed "$f" 'name' slug 'owner/repo name'
  check_bare_slugs "$f"
  check "$f" '(user|org|repo):[A-Za-z0-9_.-]+' 'search qualifier'
done
exit $status
