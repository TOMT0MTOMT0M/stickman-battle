#!/usr/bin/env bash
# Tableau des relevés d'une partie de groupe (ADR 0016, grandeurs G1 à G6), un par machine.
#
# Usage : bash scripts/dev/playtest-reports.sh <relevé>...
#   <relevé> : fichier écrit par F5, par la fin de la partie ou par --report-file.
#
# Lit seulement les fichiers donnés et n'écrit rien. Il ne juge pas : les seuils sont dans
# docs/playtests/soiree-8-last-stand.md.
#   attente%   (blocked_calls + skipped_steps + dropped_steps) sur ce total plus new_steps.
#              « * » : relevé d'avant ces deux dernières lignes, attente sous-estimée
#   sautés%    la part de skipped_steps seule (pas sautés sur conseil de GGRS), même total
#   pause_ms   la plus longue attente ; pauses : interruptions, somme sur les pairs
#   rejoués/s  pas rejoués par seconde de jeu (60 pas nouveaux)
#   ping_fin   médiane, sur les pairs mesurés, du dernier ping de la partie : le ping habituel
#   ping_max   le plus grand ping vu vers un pair, à un instant : un pic suffit
#   mesurés    pairs dont le dernier ping est au-dessus de 0, sur tous les pairs
#              « ? » : aucune mesure ; « 0? » : seulement des 0, sans pouvoir dire si c'est un ping
#              nul (instances sur un seul PC) ou une mesure jamais faite
#   Kio/s      octets envoyés à tous les pairs par seconde de jeu, sans en-têtes
set -euo pipefail

if [ "$#" -eq 0 ]; then
  sed -n '2,21p' "$0" >&2
  exit 2
fi

for file in "$@"; do
  if [ ! -r "$file" ]; then
    echo "relevé illisible : $file" >&2
    exit 1
  fi
done

printf '%-5s %-11s %-13s %7s %9s %9s %8s %6s %9s %5s %8s %8s %7s %7s  %s\n' \
  place jeu état pas 'attente%' 'sautés%' pause_ms pauses 'rejoués/s' prof. ping_fin ping_max \
  mesurés Kio/s fichier
LC_ALL=C awk '
  # Median of last[1..n], sorted in place; the higher of the two middle ones.
  function median(n,    i, j, x) {
    for (i = 2; i <= n; i++) {
      x = last[i]
      for (j = i - 1; j >= 1 && last[j] > x; j--) last[j + 1] = last[j]
      last[j + 1] = x
    }
    return last[int(n / 2) + 1]
  }
  function shown(value, zeros) { return value > 0 ? value : zeros ? "0?" : "?" }
  function flush(    steps, waited, frames, old) {
    if (file == "") return
    if (!("new_steps" in v) || !("blocked_calls" in v)) {
      printf "%s: pas un relevé de session\n", file > "/dev/stderr"; bad = 1; return
    }
    old = !("skipped_steps" in v) || !("dropped_steps" in v)
    if (old) marked = 1
    steps = v["new_steps"]
    waited = v["blocked_calls"] + v["skipped_steps"] + v["dropped_steps"]
    frames = steps + waited
    printf "J%-4s %-11s %-12s %7d %8.2f%s %8s %8d %6d %9.1f %5d %8s %8s %7s %7.1f  %s\n", \
      v["local_slot"] + 1, v["game"], v["state"], steps, \
      frames ? 100 * waited / frames : 0, old ? "*" : " ", \
      ("skipped_steps" in v) && !old ? sprintf("%.2f", frames ? 100 * v["skipped_steps"] / frames : 0) : "?", \
      v["longest_wait_ms"], pauses, steps ? v["replayed_steps"] * 60 / steps : 0, \
      v["deepest_rollback"], shown(measured ? median(measured) : 0, zeros), \
      shown(highest, max_zeros), measured "/" peers, \
      steps ? bytes * 60 / steps / 1024 : 0, file
  }
  FNR == 1 {
    flush(); split("", v); split("", last); file = FILENAME
    pauses = bytes = peers = measured = zeros = highest = max_zeros = 0
  }
  { sub(/\r$/, "") }
  $1 ~ /^peer[0-9]+\.interruptions$/ { pauses += $2 }
  $1 ~ /^peer[0-9]+\.sent_bytes$/ { bytes += $2 }
  $1 ~ /^peer[0-9]+\.last_ping_ms$/ {
    peers++
    if ($2 != "none") { if ($2 + 0 > 0) last[++measured] = $2 + 0; else zeros++ }
  }
  $1 ~ /^peer[0-9]+\.max_ping_ms$/ && $2 != "none" {
    if ($2 + 0 == 0) max_zeros++
    if ($2 + 0 > highest) highest = $2 + 0
  }
  { v[$1] = $2 }
  END {
    flush()
    if (marked) print "* relevé sans skipped_steps ou dropped_steps : attente sous-estimée"
    exit bad
  }
' "$@"
