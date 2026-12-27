#!/usr/bin/env bash
# Seul point d'entrée des captures : ouvre Godot sur l'écran Acer, sans prendre le focus, sans son,
# deux fenêtres au plus à la fois (une par arbre). Détails et essai : scripts/dev/CAPTURES.md.
#
# Usage : bash scripts/dev/capture-fenetre.sh [--taille LxH] [--duree s] [--ips n]
#         [--arbre dossier] [--essai-a-blanc] -- <arguments de Godot>
# Demande GODOT4_BIN et Python 3 (bibliothèque standard seule).
exec python -I "$(dirname "$0")/capture_fenetre.py" "$@"
