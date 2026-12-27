#!/usr/bin/env bash
# Met le dossier de compilation (target) d'une copie de travail sur le SSD, derrière un renvoi.
# Usage : bash /t/stick/.studio/cible-ssd.sh [chemin de la copie]   (sans chemin : la copie où l'on se trouve)
# Ne fait rien si target existe déjà (dossier ou renvoi), ou si l'on n'est pas dans T:\stick\.claude\worktrees\<nom>.
# Les copies elles-mêmes restent sur T: : l'application refuse un renvoi à la place de .claude\worktrees (27/12).
# Plancher : sous 100 Go libres sur C:, aucun nouveau renvoi (la compilation se fait alors sur T:, plus lente) ; le dire au producteur.
SSD=/c/stick-ssd/targets
w="${1:-$(git rev-parse --show-toplevel 2>/dev/null)}"
[ -n "$w" ] || exit 0
w="$(cd "$w" 2>/dev/null && pwd)" || exit 0
case "$w" in /t/stick/.claude/worktrees/?*) ;; *) exit 0 ;; esac
name="${w##*/}"
[ -e "$w/target" ] && exit 0
free="$(df -BG /c 2>/dev/null | awk 'NR==2{print $4}' | tr -dc 0-9)"
if [ -n "$free" ] && [ "$free" -lt "${CIBLE_DISK_MIN:-100}" ]; then echo "CIBLE: SSD sous le plancher (${free} Go libres) : target reste sur T: pour $name"; exit 0; fi
mkdir -p "$SSD/$name" || exit 0
cmd //c "mklink /J $(cygpath -w "$w/target") $(cygpath -w "$SSD/$name")" >/dev/null 2>&1 && echo "CIBLE: target de $name sur le SSD"
exit 0
