#!/usr/bin/env bash
# Hook PostToolUse : formate le Rust après chaque modification d'un fichier .rs.
input=$(cat)
printf '%s' "$input" | grep -q '\.rs"' || exit 0
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
[ -f Cargo.toml ] && cargo fmt --all >/dev/null 2>&1
exit 0
