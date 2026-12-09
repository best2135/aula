#!/usr/bin/env bash
# Full local gate for Aula, modeled on Rune's scripts/check-local.sh but
# smaller: fmt, clippy, tests, file-size, folder-shape and the public-repo
# hygiene scan, in that order, stopping at the first failure.
# Usage: scripts/check-local.sh [--fast] [--all] [-h|--help]
#   --fast  skip the test suite
#   --all   hygiene-scan the whole tree (check-private --all) instead of
#           only staged changes
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

usage() {
  cat <<'EOF'
Usage: scripts/check-local.sh [options]

Runs, in order, stopping at the first failure:
  1. cargo fmt --all --check
  2. cargo clippy --workspace --all-targets -- -D warnings
  3. cargo test --workspace          (skipped with --fast)
  4. scripts/file-size.sh
  5. scripts/folder-shape.sh
  6. scripts/check-private.sh        (--all scans the whole tree)

Options:
  --fast      Skip the test suite
  --all       Pass --all to check-private.sh
  -h, --help  Show this help and exit
EOF
}

fast=0 all=0
for arg in "$@"; do
  case "$arg" in
    --fast) fast=1 ;;
    --all) all=1 ;;
    -h|--help) usage; exit 0 ;;
    *)
      printf 'unknown option: %s\n\n' "$arg" >&2
      usage >&2
      exit 2
      ;;
  esac
done

private_args=()
[ "$all" -eq 1 ] && private_args+=(--all)

printf '\n==> cargo fmt --all --check\n'
cargo fmt --all --check

printf '\n==> cargo clippy --workspace --all-targets -- -D warnings\n'
cargo clippy --workspace --all-targets -- -D warnings

if [ "$fast" -eq 1 ]; then
  printf '\n==> cargo test --workspace (skipped, --fast)\n'
else
  printf '\n==> cargo test --workspace\n'
  cargo test --workspace
fi

printf '\n==> scripts/file-size.sh\n'
bash scripts/file-size.sh

printf '\n==> scripts/folder-shape.sh\n'
bash scripts/folder-shape.sh

printf '\n==> scripts/check-private.sh'
if [ "$all" -eq 1 ]; then printf ' --all'; fi
printf '\n'
bash scripts/check-private.sh ${private_args[@]+"${private_args[@]}"}

printf '\ncheck-local: PASS\n'
