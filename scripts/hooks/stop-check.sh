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

# Clippy et les tests prennent une place du verrou lourd du studio, une seule pour les deux. Le nombre
# de places change souvent : c'est le script de .studio qui le connaît. Sans lui (autre PC, CI), pas de
# verrou. Le dossier git commun est celui de l'arbre principal, même depuis un arbre à part.
common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)
base=$(dirname "${common:-/none/none}")/.studio
lock=$base/controles/avec-verrou.sh

# Claude Code annule un hook après 600 s, et le tour finirait sans contrôle : 200 s d'attente au plus,
# puis 340 s pour compiler. Tout ce qui n'est pas allé au bout bloque ; le marqueur final le prouve.
heavy() {
  cargo clippy --workspace --all-targets -q -- -D warnings || return 10
  [ ! -d crates/sb_sim ] || cargo test -q -p sb_sim || return 11
  echo stop-check-ok
}
export -f heavy
run=(timeout -k 10 "${STOP_CHECK_RUN:-340}" bash -c heavy)
if [ -f "$lock" ]; then
  export VERROU_BASE=$base ATTENTE_MAX=${STOP_CHECK_WAIT:-200} PAUSE=10
  run=(bash "$lock" "stop-check, $(git branch --show-current)" "${run[@]}")
fi
out=$("${run[@]}" 2>&1)
code=$?
tail=$(printf '%s\n' "$out" | tail -n 60)
case $code in
  0) grep -qx stop-check-ok <<< "$out" || fail "Le contrôle de fin de tour n'est pas allé au bout :
$tail" ;;
  10) fail "cargo clippy échoue :
$tail" ;;
  11) fail "Les tests de sb_sim échouent :
$tail" ;;
  3) fail "Contrôle pas fait : le PC est occupé par d'autres compilations. Attends quelques minutes avant de finir ton tour.
$tail" ;;
  124 | 137) fail "Contrôle pas fini : la compilation est trop longue. Lance clippy et les tests de sb_sim toi-même, sous le verrou, puis finis ton tour.
$tail" ;;
  *) fail "Le contrôle de fin de tour s'est arrêté (code $code) :
$tail" ;;
esac

exit 0
