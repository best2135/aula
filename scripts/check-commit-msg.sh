#!/usr/bin/env bash
# Validates a commit message against AGENTS.md: the first non-comment,
# non-blank line must be `type(scope): subject` with an allowed type, the
# subject (and the whole first line) at most 72 characters, and no trailing
# period. Comment lines (starting with #) are ignored, as git leaves them
# in the commit-msg hook's file.
# Usage: scripts/check-commit-msg.sh <message-file|->
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "Usage: scripts/check-commit-msg.sh <message-file|->" >&2
  exit 2
fi

if [ "$1" = "-" ]; then
  msg=$(cat)
elif [ -f "$1" ]; then
  msg=$(cat "$1")
else
  echo "check-commit-msg: no such file: $1" >&2
  exit 2
fi

fail() {
  echo "check-commit-msg: $1" >&2
  exit 1
}

line=$(printf '%s\n' "$msg" | awk '/^[[:space:]]*#/ { next } /^[[:space:]]*$/ { next } { print; exit }')
[ -n "$line" ] || fail "empty commit message"

# Trim trailing carriage return and trailing whitespace.
line=${line%$'\r'}
while [[ "$line" == *[[:space:]] ]]; do
  line=${line%[[:space:]]}
done

# Git writes these itself for merges and reverts.
if [[ "$line" =~ ^(Merge|Revert)\  ]]; then
  exit 0
fi

re='^(feat|fix|perf|refactor|test|docs|build|chore|research)\(([A-Za-z0-9][A-Za-z0-9_-]*)\): (.+)$'
if ! [[ "$line" =~ $re ]]; then
  fail "first line must be 'type(scope): subject' with type one of feat, fix, perf, refactor, test, docs, build, chore, research: $line"
fi

subject=${BASH_REMATCH[3]}
if [ "${#line}" -gt 72 ]; then
  fail "first line is ${#line} characters (limit 72): $line"
fi
if [ "${#subject}" -gt 72 ]; then
  fail "subject is ${#subject} characters (limit 72): $subject"
fi
case "$subject" in
  *.) fail "subject must not end with a period: $line" ;;
esac
