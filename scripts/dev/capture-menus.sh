#!/usr/bin/env bash
# Captures des écrans de menus (spec 008, critère 34) : un PNG (1920x1080 par défaut) par écran de
# MenuScreens.LIST et par état, dans docs/menus/ (ou le dossier donné). Outil de développement,
# hors CI. Ouvre une fenêtre sur l'écran Acer, sans focus (scripts/dev/CAPTURES.md) : ne marche
# pas sans affichage.
#
# Usage : scripts/dev/capture-menus.sh [dossier de sortie] [--size=LxH]
# --size : taille de la fenêtre (défaut 1920x1080). Une autre taille écrit dans <dossier>/LxH/.
# Demande GODOT4_BIN (exécutable de Godot) et un projet déjà importé (`cargo build`, puis
# `godot --headless --path godot --import`).
# Code de sortie : 0 si toutes les captures sont écrites, non nul sinon.
set -u
cd "$(dirname "$0")/../.." || exit 1
: "${GODOT4_BIN:?GODOT4_BIN is not set}"
out=docs/menus
size=1920x1080
for a in "$@"; do
  case "$a" in
    --size=*) size=${a#--size=} ;;
    *) out=$a ;;
  esac
done
mkdir -p "$out" || exit 1
out=$(cd "$out" && pwd -W 2>/dev/null || pwd)
bash scripts/dev/capture-fenetre.sh --arbre . --taille "$size" --duree 120 -- \
  res://tools/capture_menus.tscn -- "--out=$out" "--size=$size"
code=$?
[ "$code" -eq 0 ] || echo "capture-menus: échec (code $code)" >&2
exit "$code"
