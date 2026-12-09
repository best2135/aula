#!/usr/bin/env bash
# Checks the folder-shape rule from AGENTS.md on .rs files:
#   x.rs beside two or more x_*.rs siblings: error, "move them into x/"
# Test files (*_tests.rs, *_test.rs, tests.rs) are not counted.
# Usage: scripts/folder-shape.sh [-h|--help]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

for a in "$@"; do
  case "$a" in
    -h|--help) echo "Usage: scripts/folder-shape.sh"; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

declare -A has_stem=() fam=()

while IFS= read -r -d '' f; do
  case "$f" in
    *.rs) ;;
    *) continue ;;
  esac
  case "$f" in
    */*) dir=${f%/*} ;;
    *) dir=. ;;
  esac
  base=${f##*/}
  stem=${base%.rs}
  case "$stem" in
    *_tests|*_test|tests) continue ;;
  esac
  has_stem["$dir/$stem"]=1
  case "$stem" in
    *_*)
      prefix=${stem%%_*}
      fam["$dir/$prefix"]=$(( ${fam["$dir/$prefix"]:-0} + 1 ))
      ;;
  esac
done < <(git ls-files --cached --others --exclude-standard -z -- '*.rs')

errors=0
if [ "${#fam[@]}" -gt 0 ]; then
  while IFS= read -r key; do
    [ -n "$key" ] || continue
    dir=${key%/*}
    prefix=${key##*/}
    count=${fam["$key"]}
    if [ -n "${has_stem["$dir/$prefix"]:-}" ] && [ "$count" -ge 2 ]; then
      errors=$((errors + 1))
      printf '%6d  %-6s %s (move into %s/)\n' "$count" "ERROR" "$key" "$prefix"
      if [ "${GITHUB_ACTIONS:-}" = true ]; then
        printf '::error file=%s::%d files in the %s_ prefix family; move them into %s/\n' \
          "$key" "$count" "$prefix" "$prefix"
      fi
    fi
  done < <(printf '%s\n' "${!fam[@]}" | LC_ALL=C sort)
fi

echo "folder shape: errors: $errors"
[ "$errors" -eq 0 ]
