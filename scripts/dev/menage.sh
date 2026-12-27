#!/usr/bin/env bash
# Ménage des copies de travail et des branches locales : retire ce qui est fini, dit pourquoi le reste est gardé.
# Règle unique : jamais un travail non commité ou non réuni n'est perdu.
# Usage : bash scripts/dev/menage.sh            liste, ne supprime rien
#         bash scripts/dev/menage.sh --faire    supprime les copies finies et les branches réunies
#         bash scripts/dev/menage.sh --auto     comme --faire, une fois toutes les 6 h au plus, journal dans .studio/menage.log
# Une copie est « finie » quand ces quatre points sont vrais :
#   1. son commit est réuni : il est dans la branche du jour (la dernière jour/AAAA-MM-JJ) ou dans origin/main ;
#   2. elle n'a rien de non commité (fichiers ignorés à part : target/, caches de Godot) ;
#   3. rien n'y a été commité depuis MENAGE_AGE_H heures (6 par défaut) ;
#   4. elle n'est pas verrouillée. Pour garder une copie : git worktree lock <chemin>.
# La suppression passe par `git worktree remove`, sans --force : git refuse lui-même une copie qui a du travail en cours.
# Une copie pas finie mais au repos depuis MENAGE_TARGET_H heures (48) perd seulement son dossier target, que Cargo refabrique.
# Une branche locale sans copie se supprime si son commit est réuni (point 1) ; sinon elle reste, et le script dit
# si elle est en ligne (sauvegardée sur origin) ou seulement sur ce PC.
# Les dossiers de compilation des copies sont sur le SSD (C:\\stick-ssd\\targets, renvoi posé par .studio/cible-ssd.sh) :
# celui d'une copie disparue est supprimé, celui d'une copie au repos depuis 48 h est vidé.
# Jamais touchés : l'arbre principal, les copies posées sur une branche jour/*, les branches main et jour/*.
set -u
MODE="${1:-}"
case "$MODE" in ""|--faire|--auto) ;; *) echo "MÉNAGE: FAIL option inconnue : $MODE"; exit 2 ;; esac
AGE_H="${MENAGE_AGE_H:-6}"
TARGET_H="${MENAGE_TARGET_H:-48}"
DISK_MIN="${MENAGE_DISK_MIN:-100}"
SSD="${MENAGE_SSD:-/c/stick-ssd/targets}" # dossiers de compilation des copies, posés là par .studio/cible-ssd.sh

list="$(git -C "$(dirname "${BASH_SOURCE[0]}")" worktree list --porcelain)"
main="$(printf '%s\n' "$list" | awk '/^worktree /{print substr($0,10); exit}')"
studio="$main/.studio"; mkdir -p "$studio"
now="$(date +%s)"
DAY="$(git -C "$main" for-each-ref --sort=-refname --count=1 --format='%(refname:short)' 'refs/heads/jour/')"
[ -n "$DAY" ] || { echo "MÉNAGE: FAIL aucune branche du jour (jour/AAAA-MM-JJ)"; exit 2; }

if [ "$MODE" = "--auto" ]; then
  stamp="$studio/menage.stamp"
  if [ -e "$stamp" ] && [ $(( now - $(stat -c %Y "$stamp") )) -lt $(( AGE_H * 3600 )) ]; then exit 0; fi
  touch "$stamp"; MODE="--faire"
  exec >>"$studio/menage.log" 2>&1
  echo "=== $(date '+%d/%m %H:%M') ménage automatique"
fi

lock="$studio/menage.lock"
if ! mkdir "$lock" 2>/dev/null; then
  if [ $(( now - $(stat -c %Y "$lock") )) -gt 3600 ]; then rmdir "$lock" 2>/dev/null; fi
  mkdir "$lock" 2>/dev/null || { echo "MÉNAGE: un autre ménage tourne déjà"; exit 0; }
fi
trap 'rmdir "$lock" 2>/dev/null' EXIT

# Réuni : dans la branche du jour ou dans origin/main.
merged() { git -C "$main" merge-base --is-ancestor "$1" "$DAY" 2>/dev/null || git -C "$main" merge-base --is-ancestor "$1" origin/main 2>/dev/null; }

removed=0; kept=0; todo=0
while IFS=$'\t' read -r h locked b w; do
  [ -z "$w" ] && continue
  [ "$w" = "$main" ] && continue
  [ "$b" = "-" ] && b="" # copie détachée : pas de branche
  short="${w##*/}"
  case "$b" in jour/*) echo "gardée      $short : tient la branche $b"; kept=$((kept+1)); continue ;; esac
  if [ ! -d "$w" ]; then echo "disparue    $short (git worktree prune la retire)"; continue; fi
  if [ "$locked" = 1 ]; then echo "gardée      $short : verrouillée"; kept=$((kept+1)); continue; fi

  why=""
  merged "$h" || why="son commit n'est ni dans $DAY ni dans origin/main"
  dirty="$(git -C "$w" status --porcelain 2>/dev/null | grep -c .)"
  [ "$dirty" -gt 0 ] && why="${why:+$why ; }$dirty fichier(s) non commité(s)"
  adm="$(git -C "$w" rev-parse --absolute-git-dir 2>/dev/null)"
  newest="$(stat -c %Y "$adm/HEAD" 2>/dev/null || echo "$now")"
  age=$(( (now - newest) / 3600 ))
  [ "$age" -lt "$AGE_H" ] && why="${why:+$why ; }commit ou changement de branche il y a moins de $AGE_H h"

  if [ -z "$why" ]; then
    if [ "$MODE" = "--faire" ]; then
      if git -C "$main" worktree remove "$w" 2>/dev/null && [ ! -d "$w" ]; then
        echo "supprimée   $short (${b:-détachée}, au repos depuis $age h)"; removed=$((removed+1))
      elif [ ! -e "$w/.git" ] && [ "$(ls -A "$w" 2>/dev/null)" = "target" ]; then
        # Git a retiré la copie, mais Windows a gardé des fichiers de target (noms trop longs) : ce reste se refabrique.
        rm -rf "$w/target"; rmdir "$w" 2>/dev/null
        echo "supprimée   $short (${b:-détachée} ; reste de target retiré à part)"; removed=$((removed+1))
      else echo "ÉCHEC       $short : git refuse la suppression (fichier ouvert, ou travail en cours)"; kept=$((kept+1)); fi
    else echo "à supprimer $short (${b:-détachée}, au repos depuis $age h)"; todo=$((todo+1)); fi
  else
    kept=$((kept+1))
    if [ "$age" -ge "$TARGET_H" ] && [ -d "$w/target" ]; then
      if [ "$MODE" = "--faire" ]; then
        # target est un renvoi vers le SSD (cible-ssd.sh) : on vide le dossier du SSD et on garde le renvoi.
        if [ -d "$SSD/$short" ]; then find "$SSD/$short" -mindepth 1 -delete 2>/dev/null; else rm -rf "$w/target"; fi
        echo "gardée      $short : $why. Dossier target vidé (au repos depuis $age h)"
      else echo "gardée      $short : $why. Son dossier target partirait (au repos depuis $age h)"; fi
    else echo "gardée      $short : $why"; fi
  fi
done < <(printf '%s\n\n' "$list" | awk '/^worktree /{w=substr($0,10)} /^HEAD /{h=$2} /^branch /{b=substr($0,19)} /^locked/{l=1} /^$/{if(w!=""){print h"\t"l+0"\t"(b==""?"-":b)"\t"w}; w=""; l=0; b=""}')

git -C "$main" worktree prune

# Branches locales sans copie de travail.
held="$(git -C "$main" worktree list --porcelain | awk '/^branch /{print substr($0,19)}')"
bdel=0; btodo=0; bonline=0; blocal=0
while IFS=$'\t' read -r b h; do
  case "$b" in main|jour/*) continue ;; esac
  printf '%s\n' "$held" | grep -q -x -F "$b" && continue
  if merged "$h"; then
    if [ "$MODE" = "--faire" ]; then
      # Suppression gardée par le commit lu plus haut : si la branche a bougé entre-temps, git refuse.
      git -C "$main" update-ref -d "refs/heads/$b" "$h" 2>/dev/null && bdel=$((bdel+1))
    else btodo=$((btodo+1)); fi
  elif [ -n "$(git -C "$main" branch -r --contains "$h" 2>/dev/null | head -n 1)" ]; then bonline=$((bonline+1))
  else blocal=$((blocal+1)); echo "pas en ligne $b (${h:0:7}) : à pousser en sauvegarde"; fi
done < <(git -C "$main" for-each-ref --format='%(refname:short)%09%(objectname)' refs/heads)

# Dossiers de compilation sur le SSD : celui d'une copie qui n'existe plus se supprime (il se refabrique).
orphans=0
if [ -d "$SSD" ]; then
  for d in "$SSD"/*/; do
    [ -d "$d" ] || continue
    n="$(basename "$d")"
    [ -e "$main/.claude/worktrees/$n/.git" ] && continue
    orphans=$((orphans+1))
    [ "$MODE" = "--faire" ] && rm -rf "$d"
  done
fi
[ "$orphans" -gt 0 ] && echo "compilation $orphans dossier(s) du SSD sans copie de travail : $([ "$MODE" = "--faire" ] && echo supprimés || echo "à supprimer")"

free="$(df -BG "$SSD" 2>/dev/null | awk 'NR==2{print $4}' | tr -dc 0-9)"
[ -n "$free" ] && [ "$free" -lt "$DISK_MIN" ] && echo "PLACE: NON (${free} Go libres sur le SSD, plancher $DISK_MIN Go : le dire au producteur)"
if [ "$MODE" = "--faire" ]; then
  echo "MÉNAGE: $removed copie(s) supprimée(s), $kept gardée(s) ; $bdel branche(s) réunie(s) supprimée(s), $bonline gardée(s) en ligne, $blocal seulement sur ce PC ; ${free:-?} Go libres sur le SSD"
else
  echo "MÉNAGE: $todo copie(s) à supprimer, $kept gardée(s) ; $btodo branche(s) réunie(s) à supprimer, $bonline gardée(s) en ligne, $blocal seulement sur ce PC ; ${free:-?} Go libres sur le SSD (bash scripts/dev/menage.sh --faire)"
fi
