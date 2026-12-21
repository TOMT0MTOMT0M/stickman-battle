#!/usr/bin/env bash
# Tableau des relevés d'une partie de groupe (ADR 0016, grandeurs G1 à G6), un par machine.
#
# Usage : bash scripts/dev/playtest-reports.sh <relevé>...
#   <relevé> : fichier écrit par F5, par la fin de la partie ou par --report-file.
#
# Lit seulement les fichiers donnés et n'écrit rien. Il ne juge pas : les seuils sont dans
# docs/playtests/soiree-8-last-stand.md.
#   attente %    blocked_calls / (new_steps + blocked_calls)
#   pause ms     la plus longue attente ; pauses : interruptions, somme sur les pairs
#   rejoués/s    pas rejoués par seconde de jeu (60 pas nouveaux)
#   ping max     le plus grand ping vu vers un pair ; « ? » si aucun pair n'a été mesuré
#   Kio/s        octets envoyés à tous les pairs par seconde de jeu, sans en-têtes
set -euo pipefail

if [ "$#" -eq 0 ]; then
  sed -n '2,14p' "$0" >&2
  exit 2
fi

for file in "$@"; do
  if [ ! -r "$file" ]; then
    echo "relevé illisible : $file" >&2
    exit 1
  fi
done

printf '%-4s %-11s %-13s %7s %9s %8s %6s %9s %5s %8s %7s  %s\n' \
  place jeu état pas 'attente%' pause_ms pauses 'rejoués/s' prof. ping_max Kio/s fichier
LC_ALL=C awk '
  function flush() {
    if (file == "") return
    if (!("new_steps" in v) || !("blocked_calls" in v)) {
      printf "%s: pas un relevé de session\n", file > "/dev/stderr"; bad = 1; return
    }
    steps = v["new_steps"]; calls = steps + v["blocked_calls"]
    printf "J%-4s %-11s %-12s %7d %8.2f %8d %6d %9.1f %5d %8s %7.1f  %s\n", \
      v["local_slot"] + 1, v["game"], v["state"], steps, \
      calls ? 100 * v["blocked_calls"] / calls : 0, v["longest_wait_ms"], pauses, \
      steps ? v["replayed_steps"] * 60 / steps : 0, v["deepest_rollback"], \
      ping < 0 ? "?" : ping, steps ? bytes * 60 / steps / 1024 : 0, file
  }
  FNR == 1 { flush(); split("", v); file = FILENAME; pauses = 0; bytes = 0; ping = -1 }
  { sub(/\r$/, "") }
  $1 ~ /^peer[0-9]+\.interruptions$/ { pauses += $2 }
  $1 ~ /^peer[0-9]+\.sent_bytes$/ { bytes += $2 }
  $1 ~ /^peer[0-9]+\.max_ping_ms$/ && $2 != "none" && $2 + 0 > ping { ping = $2 + 0 }
  { v[$1] = $2 }
  END { flush(); exit bad }
' "$@"
