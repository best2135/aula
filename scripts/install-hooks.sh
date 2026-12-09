#!/usr/bin/env bash
# Installs this repo's git hooks into the current checkout's hooks
# directory (git rev-parse --git-path hooks, so worktrees share the main
# repo's hooks). Idempotent: re-running rewrites both hooks with the same
# content and re-applies the executable bit.
#   pre-commit:  scripts/check-private.sh, then cargo fmt --all --check
#   commit-msg:  scripts/check-commit-msg.sh on the message file
# Usage: scripts/install-hooks.sh
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

hooks_dir=$(git rev-parse --git-path hooks)
mkdir -p "$hooks_dir"

cat > "$hooks_dir/pre-commit" <<'HOOK'
#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
# Worktrees share these hooks; branches cut before scripts/ landed skip them.
[ -f scripts/check-private.sh ] && bash scripts/check-private.sh
cargo fmt --all --check
HOOK

cat > "$hooks_dir/commit-msg" <<'HOOK'
#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
[ -f scripts/check-commit-msg.sh ] || exit 0
exec bash scripts/check-commit-msg.sh "$1"
HOOK

chmod +x "$hooks_dir/pre-commit" "$hooks_dir/commit-msg"
echo "installed $hooks_dir/pre-commit and $hooks_dir/commit-msg"
