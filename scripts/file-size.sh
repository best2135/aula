#!/usr/bin/env bash
# Checks Rust file sizes for tracked (and untracked, non-ignored) .rs files.
#   warn   > 800 non-test lines
#   error  > 1500 non-test lines
#   error  > 1000 lines in a test file (*_tests.rs, tests.rs, or under tests/)
# Non-test lines exclude inline #[cfg(test)] blocks, counted with the same
# brace-tracking awk as Rune's scripts/file-size.sh. An inline test module
# over 1000 lines warns. Usage: scripts/file-size.sh [-h|--help]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

SOFT=800 HARD=1500 TESTCAP=1000
for a in "$@"; do
  case "$a" in
    -h|--help) echo "Usage: scripts/file-size.sh"; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

measure() {
  git ls-files --cached --others --exclude-standard -z -- '*.rs' \
    | xargs -0 -r awk '
    function reset() { prod = 0; test = 0; st = 0; depth = 0; maxtest = 0; cur = 0 }
    function braces(s,   t, o, c) {
      gsub(/\\./, "", s); gsub(/"[^"]*"/, "", s); gsub(/\047.\047/, "", s)
      sub(/\/\/.*/, "", s)
      t = s; o = gsub(/\{/, "", t); t = s; c = gsub(/\}/, "", t)
      return o - c
    }
    function flush() {
      if (name != "") {
        if (cur > maxtest) maxtest = cur
        printf "%s %d %d %d\n", name, prod, test, maxtest
      }
    }
    FNR == 1 { flush(); reset(); name = FILENAME
      testfile = (FILENAME ~ /(^|\/)tests?\.rs$/ || FILENAME ~ /_tests\.rs$/ || FILENAME ~ /(^|\/)tests\//) }
    {
      if (testfile) { test++; cur++; next }
      if (st == 0) {
        if ($0 ~ /^[ \t]*#\[cfg\(test\)\]/) { st = 1; cur = 1; test++; next }
        prod++; next
      }
      test++; cur++
      if (st == 1) {
        if ($0 ~ /^[ \t]*#\[/) next
        d = braces($0)
        if (d > 0 || $0 ~ /\{/) { depth = d; st = (depth > 0) ? 2 : 0 }
        else if ($0 ~ /;[ \t]*$/) st = 0
        if (st == 0) { if (cur > maxtest) maxtest = cur; cur = 0 }
        next
      }
      depth += braces($0)
      if (depth <= 0) { st = 0; if (cur > maxtest) maxtest = cur; cur = 0 }
    }
    END { flush() }'
}

rows=$(measure)
errors=0 warns=0 oversoft=0 overhard=0
out=$(mktemp); trap 'rm -f "$out"' EXIT
ann() { [ "${GITHUB_ACTIONS:-}" = true ] && echo "::$1 file=$2::$3" || true; }

if [ -n "$rows" ]; then
  while read -r p prod test maxtest; do
    [ -n "$p" ] || continue
    case "$p" in
      *_tests.rs|*/tests.rs|tests.rs|*/tests/*)
        if [ "$test" -gt "$TESTCAP" ]; then
          errors=$((errors + 1))
          printf '%6d  %-6s %s (limit %d)\n' "$test" "ERROR" "$p" "$TESTCAP" >> "$out"
          ann error "$p" "test file has $test lines, limit $TESTCAP"
        fi
        continue
        ;;
    esac
    if [ "$maxtest" -gt "$TESTCAP" ]; then
      warns=$((warns + 1))
      printf '%6d  %-6s %s\n' "$maxtest" "tests" "$p" >> "$out"
      ann warning "$p" "inline test module has $maxtest lines (limit $TESTCAP)"
    fi
    [ "$prod" -gt "$SOFT" ] || continue
    oversoft=$((oversoft + 1))
    if [ "$prod" -gt "$HARD" ]; then
      overhard=$((overhard + 1))
      errors=$((errors + 1))
      printf '%6d  %-6s %s (limit %d)\n' "$prod" "ERROR" "$p" "$HARD" >> "$out"
      ann error "$p" "$prod non-test lines, limit $HARD; split a module out before adding more"
    else
      warns=$((warns + 1))
      printf '%6d  %-6s %s\n' "$prod" "warn" "$p" >> "$out"
      ann warning "$p" "$prod non-test lines (soft limit $SOFT)"
    fi
  done <<< "$rows"
fi

if [ -s "$out" ]; then
  sort -rn "$out"
fi
echo "over $SOFT: $oversoft, over $HARD: $overhard, errors: $errors, warnings: $warns"
[ "$errors" -eq 0 ]
