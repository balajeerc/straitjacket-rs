#!/usr/bin/env bash
# Install the git hooks. Run once per clone: `just hooks:install`.
#
# Every hook is a `local` script that this repository defines — no hook code is
# fetched from anywhere. `.git/hooks/<name>` is a symlink to the script, so
# editing this repository updates the hook.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
hooks=(pre-commit commit-msg pre-push)

for hook in "${hooks[@]}"; do
  chmod +x "$root/scripts/hooks/$hook"
  ln -sf "../../scripts/hooks/$hook" "$root/.git/hooks/$hook"
done

printf 'Installed hooks: %s\n' "${hooks[*]}"
