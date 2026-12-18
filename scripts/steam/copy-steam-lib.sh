#!/usr/bin/env bash
# Copie la bibliothèque Steam à côté du pont Godot, pour un duel par Steam (spec 003, critère 55 ;
# ADR 0012, point 6) : libsteam_api.so sous Linux, steam_api64.dll sous Windows (Git Bash ; sous
# PowerShell, copy-steam-lib.ps1 fait la même chose).
#
# Depuis la racine du dépôt, après « cargo build -p sb_godot --features steam » :
#
#   bash scripts/steam/copy-steam-lib.sh            # target/debug
#   bash scripts/steam/copy-steam-lib.sh release    # target/release
#
# La bibliothèque vient du dossier de build de steamworks-sys (target/<profil>/build/
# steamworks-sys.../out) et va dans target/<profil>/, ignoré par git. Rien n'est téléchargé, rien
# n'est écrit hors du dépôt.
set -euo pipefail
cd "$(dirname "$0")/../.."

profile="${1:-debug}"
case "$profile" in
  debug | release) ;;
  *) echo "profil inconnu : $profile (debug ou release)" >&2; exit 1 ;;
esac
target="target/$profile"

case "$(uname -s)" in
  Linux*) lib=libsteam_api.so; bridge=libsb_godot.so ;;
  MINGW* | MSYS* | CYGWIN*) lib=steam_api64.dll; bridge=sb_godot.dll ;;
  *) echo "système non pris en charge : $(uname -s)" >&2; exit 1 ;;
esac

# La plus récente, s'il y a plusieurs dossiers de build de steamworks-sys. Deux dispositions selon
# la version de Cargo : build/steamworks-sys-<empreinte>/out ou build/steamworks-sys/<empreinte>/out.
source=$(find "$target"/build -path '*steamworks-sys*/out/'"$lib" -type f -printf '%T@ %p\n' 2>/dev/null \
  | sort -rn | head -n 1 | cut -d' ' -f2- || true)
if [ -z "$source" ]; then
  echo "$lib introuvable dans $target/build/steamworks-sys*." >&2
  echo "Compilez d'abord le pont avec Steam : cargo build -p sb_godot --features steam" >&2
  exit 1
fi
if [ ! -f "$target/$bridge" ]; then
  echo "$target/$bridge introuvable : cargo build -p sb_godot --features steam d'abord." >&2
  exit 1
fi
cp -f "$source" "$target/"
echo "Copié : $source"
echo "    vers $target/$lib (à côté de $bridge)"
