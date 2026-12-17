#!/usr/bin/env bash
# Hook Stop : empêche Claude de finir son tour si le code Rust modifié
# ne passe pas fmt, clippy et les tests de sb_sim. Code de sortie 2 = on bloque.
# Ne fait rien tant que le workspace Cargo n'existe pas, ni si aucun fichier Rust n'a changé.

cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
[ -f Cargo.toml ] || exit 0

if ! git status --porcelain -- '*.rs' '*Cargo.toml' 'clippy.toml' 2>/dev/null | grep -q .; then
  exit 0
fi

fail() {
  printf '%s\n' "$1" >&2
  exit 2
}

out=$(cargo fmt --all -- --check 2>&1) \
  || fail "cargo fmt : du code n'est pas formaté. Lance 'cargo fmt --all'."

out=$(cargo clippy --workspace --all-targets -q -- -D warnings 2>&1) \
  || fail "cargo clippy échoue :
$(printf '%s\n' "$out" | tail -n 60)"

if [ -d crates/sb_sim ]; then
  out=$(cargo test -q -p sb_sim 2>&1) \
    || fail "Les tests de sb_sim échouent :
$(printf '%s\n' "$out" | tail -n 60)"
fi

exit 0
