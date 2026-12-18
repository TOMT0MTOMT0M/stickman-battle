#!/usr/bin/env bash
# Ouvre le projet Godot sans affichage et vérifie que le pont Rust répond.
# Demande GODOT4_BIN et une bibliothèque compilée (`cargo build`).
cd "$(dirname "$0")/../.." || exit 1
: "${GODOT4_BIN:?GODOT4_BIN is not set}"

# Godot ne découvre les extensions qu'à l'import.
import_project() { "$GODOT4_BIN" --headless --path godot --import; }

# Godot 4.7.2 peut planter à la fermeture du tout premier import d'un projet avec extension ;
# l'import est alors terminé et le suivant passe (godotengine/godot#111048). D'où un seul réessai.
if ! import_project; then
  echo "First import failed, retrying once (godotengine/godot#111048)" >&2
  import_project || exit 1
fi

# Godot sort avec le code 0 même après une erreur : on lit aussi sa sortie.
run() {
  local out status
  out=$("$GODOT4_BIN" --headless --path godot "$@" 2>&1)
  status=$?
  printf '%s\n' "$out"
  [ "$status" -eq 0 ] && ! grep -qE 'ERROR|WARNING' <<< "$out"
}

run --script res://tests/bridge_smoke.gd || exit 1
run --script res://tests/display_smoke.gd || exit 1
run --quit-after 10 || exit 1
run --script res://tests/input_reader_test.gd || exit 1
run --script res://tests/skeleton_test.gd || exit 1
