#!/usr/bin/env bash
# Public-repo hygiene scan (see "This repo may become public" in AGENTS.md).
#
# Default: scan staged changes only — content of each staged blob, plus the
# staged file list for OEM-binary extensions and files over 5 MB.
# --all:   scan the whole tree (tracked plus untracked, non-ignored files)
#          the same way. CI runs --all; there is nothing staged there.
#
# Content hits fail: home-folder and temp paths, tailnet hostnames, private
# keys, tokens and session ids. The patterns below are written with bracket
# expressions ([/]home[/] and friends) so this script does not match itself,
# and the one documented example line in AGENTS.md is filtered out before
# scanning, as Rune's hygiene check strips its example host.
# Usage: scripts/check-private.sh [--all] [-h|--help]
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"

mode=staged
for a in "$@"; do
  case "$a" in
    --all) mode=all ;;
    -h|--help) echo "Usage: scripts/check-private.sh [--all]"; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

pattern='[/]home[/][A-Za-z0-9._-]+|[/]Users[/][A-Za-z0-9._-]+|[/]tmp[/]|[/]private[/]tmp[/]|[/]var[/]folders[/]|[.]ts[.]net|BEGIN[ ][A-Z ]*PRIVATE KEY|ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[0-9A-Z]{16}|xox[baprs]-[A-Za-z0-9-]{10,}|(^|[^A-Za-z0-9_-])sk-[A-Za-z0-9_-]{20,}|Bearer[ ][A-Za-z0-9._-]{20,}|ses_[A-Za-z0-9]{20}|(api[_-]?key|client[_-]?secret|aws[_-]?secret|password|passwd|secret|token)[[:space:]]*[:=][[:space:]]*["][^"]{8,}["]|(api[_-]?key|password|passwd|secret|token)=[^[:space:]"]{8,}'
doc_line_re="rg -n '[/]home[/]"
size_limit=$((5 * 1024 * 1024))

fail=0
hits=$(mktemp)
trap 'rm -f "$hits"' EXIT

report() {
  printf '%s\n' "$1" >&2
  fail=1
}

is_banned_ext() {
  case "$1" in
    *.exe|*.dll|*.sys|*.bin) return 0 ;;
    *) return 1 ;;
  esac
}

lower_of() {
  printf '%s' "$1" | tr '[:upper:]' '[:lower:]'
}

# Scan stdin as text under $label; append "label:line: text" hits to $hits.
scan_stream() {
  local label="$1"
  local found
  found=$(grep -v -E -- "$doc_line_re" | grep -n -E -- "$pattern" || true)
  if [ -n "$found" ]; then
    printf '%s\n' "$found" | sed "s|^|$label:|" >> "$hits"
  fi
}

if [ "$mode" = staged ]; then
  while IFS= read -r -d '' f; do
    lower=$(lower_of "$f")
    if is_banned_ext "$lower"; then
      report "staged file looks like an OEM binary (extension): $f"
    fi
    size=$(git cat-file -s ":$f" 2>/dev/null || echo 0)
    if [ "$size" -gt "$size_limit" ]; then
      report "staged file is over 5 MB ($size bytes): $f"
    fi
    if ! is_banned_ext "$lower"; then
      scan_stream "$f" < <(git show ":$f" 2>/dev/null)
    fi
  done < <(git diff --cached --name-only --diff-filter=ACM -z)
else
  while IFS= read -r -d '' f; do
    [ -f "$f" ] || continue
    lower=$(lower_of "$f")
    if is_banned_ext "$lower"; then
      report "file looks like an OEM binary (extension): $f"
    fi
    size=$(stat -c %s -- "$f" 2>/dev/null || echo 0)
    if [ "$size" -gt "$size_limit" ]; then
      report "file is over 5 MB ($size bytes): $f"
    fi
    if ! is_banned_ext "$lower"; then
      scan_stream "$f" < "$f"
    fi
  done < <(git ls-files --cached --others --exclude-standard -z)
fi

if [ -s "$hits" ]; then
  echo "check-private found disallowed patterns:" >&2
  cat "$hits" >&2
  fail=1
fi

if [ "$fail" -eq 0 ]; then
  echo "check-private: OK ($mode)"
fi
[ "$fail" -eq 0 ]
