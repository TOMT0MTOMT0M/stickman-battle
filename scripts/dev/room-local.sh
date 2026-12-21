#!/usr/bin/env bash
# Essai d'un groupe de N instances du jeu sur ce PC, en UDP sur 127.0.0.1 (spec 006, tâche 22).
# Le jeu est Last Stand (ROOM_GAME=sandbox pour le bac à sable). Outil de développement : rien ici n'est lancé par la CI.
#
# Usage : scripts/dev/room-local.sh [--headless] <N> <dossier de sortie> [pas]
#   N        2 à 8 instances (une par emplacement, J1 à JN)
#   dossier  créé au besoin ; reçoit releve-slot<i>.txt (le relevé des compteurs de l'emplacement i)
#            et log-slot<i>.txt (la sortie de l'instance i)
#   pas      pas confirmés après lesquels chaque instance écrit son relevé et quitte (3 600 = 1 min)
#   --headless  sans fenêtre ; sans cette option les fenêtres s'ouvrent, pour regarder
#
# Demande GODOT4_BIN (exécutable de Godot) et un projet déjà importé (`cargo build`, puis
# `godot --headless --path godot --import`). Ports : 8 ports consécutifs à partir de
# ROOM_BASE_PORT (47200 par défaut). Garde-fou : une instance qui n'a pas fini après ROOM_TIMEOUT
# secondes (par défaut, 120 + pas / 20) est arrêtée ; le script n'arrête que ses propres processus.
# Code de sortie : 0 si les N relevés existent, 1 sinon.
set -u
cd "$(dirname "$0")/../.." || exit 1

headless=0
if [ "${1:-}" = "--headless" ]; then headless=1; shift; fi
if [ $# -lt 2 ] || [ $# -gt 3 ]; then
  sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//' >&2
  exit 2
fi
players=$1
out=$2
steps=${3:-3600}
: "${GODOT4_BIN:?GODOT4_BIN is not set}"
base=${ROOM_BASE_PORT:-47200}
case "$players" in [2-8]) ;; *) echo "N doit valoir de 2 à 8 (reçu : $players)" >&2; exit 2 ;; esac
case "$steps" in ''|*[!0-9]*|0) echo "pas : un entier positif est attendu (reçu : $steps)" >&2; exit 2 ;; esac
limit=${ROOM_TIMEOUT:-$((120 + steps / 20))}

mkdir -p "$out" || exit 1
rm -f "$out"/releve-slot*.txt "$out"/log-slot*.txt

peers=""
for ((i = 0; i < players; i++)); do
  peers="${peers}${peers:+,}127.0.0.1:$((base + i))"
done

pids=()
cleanup() {
  for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null; done
}
trap cleanup INT TERM

flags=()
if [ "$headless" -eq 1 ]; then flags+=(--headless); fi
for ((i = 0; i < players; i++)); do
  timeout -k 5 "$limit" "$GODOT4_BIN" "${flags[@]}" --path godot -- \
    --room=udp --room-game="${ROOM_GAME:-last-stand}" --slot="$i" --local="127.0.0.1:$((base + i))" --peers="$peers" \
    --report-file="$out/releve-slot$i.txt" --quit-after="$steps" \
    > "$out/log-slot$i.txt" 2>&1 &
  pids+=($!)
done
echo "$players instances lancées (ports $base à $((base + players - 1)), $steps pas, limite ${limit} s)."

failed=0
for pid in "${pids[@]}"; do wait "$pid" || failed=1; done

missing=0
for ((i = 0; i < players; i++)); do
  [ -s "$out/releve-slot$i.txt" ] || { echo "relevé manquant : emplacement $i (voir $out/log-slot$i.txt)" >&2; missing=1; }
done
echo "Fichiers produits dans $out :"
ls -l "$out"
[ "$failed" -eq 0 ] || echo "Au moins une instance a fini avec un code d'erreur (voir les log-slot*.txt)." >&2
exit "$missing"
