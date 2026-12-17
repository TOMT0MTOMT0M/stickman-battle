#!/usr/bin/env bash
# Ouvre le projet Godot sans affichage et vérifie que le pont Rust répond.
# Demande GODOT4_BIN et une bibliothèque compilée (`cargo build`).
cd "$(dirname "$0")/../.." || exit 1
: "${GODOT4_BIN:?GODOT4_BIN is not set}"

# Godot ne découvre les extensions qu'à l'import.
"$GODOT4_BIN" --headless --path godot --import || exit 1

# Godot sort avec le code 0 même après une erreur : on lit aussi sa sortie.
run() {
  local out status
  out=$("$GODOT4_BIN" --headless --path godot "$@" 2>&1)
  status=$?
  printf '%s\n' "$out"
  [ "$status" -eq 0 ] && ! grep -qE 'ERROR|WARNING' <<< "$out"
}

run --script res://tests/bridge_smoke.gd || exit 1
run --quit-after 10 || exit 1
