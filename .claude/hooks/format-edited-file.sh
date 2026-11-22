#!/usr/bin/env bash
# PostToolUse hook: format and autofix a file the moment it is written.
#
# `just check` reports mechanical problems only once the whole task is done, by
# which point the fix is a diff across many files and competes for attention
# with real findings. Fixing formatting and autofixable lint here keeps the
# gate's output about things that need judgement.
#
# Calls the toolchain binaries directly, never `just`. `just` may decide the
# tree is stale and try to install/update first — from a hook that fires on
# every edit, with no one watching, and possibly mid-change while a config file
# is being edited. If the toolchain is missing, the hook does nothing.
#
# Exit 0 always. This hook tidies; it is not a gate. `just check` is the gate.
set -uo pipefail

file_path=$(jq -r '.tool_input.file_path // empty' 2>/dev/null || true)
[ -z "${file_path:-}" ] && exit 0
[ -f "$file_path" ] || exit 0

cd "${CLAUDE_PROJECT_DIR:?}" 2>/dev/null || exit 0

case "$file_path" in
  *.rs)
    rustfmt --edition 2024 "$file_path" >/dev/null 2>&1 || true
    cargo clippy --fix --allow-dirty --allow-staged --all-targets >/dev/null 2>&1 || true
    ;;
  *.toml | *.json | *.md | *.yml | *.yaml)
    # No formatter is wired for these; Prettier's JSON/Markdown coverage is
    # deliberately not reintroduced to keep the toolchain Rust-only.
    ;;
  *) exit 0 ;;
esac

exit 0
