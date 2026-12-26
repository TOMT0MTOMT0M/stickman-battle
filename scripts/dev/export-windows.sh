#!/usr/bin/env bash
# Exporte le jeu pour Windows 64 bits en un dossier autonome (spec 015, ADR 0024) :
# StickmanBattle.exe, sb_godot.dll, steam_api64.dll, version.txt.
#
#   bash scripts/dev/export-windows.sh [--refaire] [--sortie <dossier .studio/export>]
#
# Demande GODOT4_BIN (Godot 4.7.2), un arbre git propre et dumpbin (Visual Studio ; SB_DUMPBIN pour
# le désigner). Le modèle d'export est cherché à côté de GODOT4_BIN, ou dans SB_EXPORT_TEMPLATE.
# Rien n'est téléchargé, rien n'est écrit dans %APPDATA%. Le projet exporté est une copie du
# commit : aucun fichier suivi ne change. Le dossier n'est posé qu'après les contrôles. Aucune
# fenêtre et aucun son : Godot et le jeu ne sont lancés qu'avec --headless.
set -euo pipefail

fail() {
  echo "Export refusé : $*" >&2
  exit 1
}

root=$(cd "$(dirname "$0")/../.." && pwd)
redo=0
out_root=$root/.studio/export
while [ $# -gt 0 ]; do
  case "$1" in
    --refaire) redo=1 ;;
    --sortie)
      [ $# -ge 2 ] && [ -n "$2" ] || fail "--sortie demande un dossier non vide."
      # Résolu tout de suite : un chemin relatif part du dossier de l'appelant, pas de la racine.
      out_root=$(realpath -m "$(cygpath -u "$2")")
      shift
      ;;
    *) fail "argument inconnu : $1 (--refaire, --sortie <dossier>)." ;;
  esac
  shift
done
cd "$root"

out_root=$(realpath -m "$out_root")
case "$out_root/" in
  */.studio/export/*) ;;
  *) fail "le dossier de sortie doit être un .studio/export/ (reçu : $out_root)." ;;
esac

[ -n "${GODOT4_BIN:-}" ] || fail "GODOT4_BIN n'est pas défini."
godot=$(cygpath -u "$GODOT4_BIN")
[ -f "$godot" ] || fail "Godot introuvable : $GODOT4_BIN"
godot_version=$("$godot" --headless --version | tr -d '\r') || fail "Godot ne donne pas sa version."
case "$godot_version" in
  4.7.2.stable*) ;;
  *) fail "Godot 4.7.2.stable est attendu (reçu : $godot_version)." ;;
esac
template=${SB_EXPORT_TEMPLATE:-$(dirname "$godot")/export_templates_4.7.2/4.7.2.stable/windows_release_x86_64.exe}
template=$(cygpath -u "$template")
[ -f "$template" ] || fail "modèle d'export introuvable : $(cygpath -w "$template")"

# dumpbin sert au critère 3 : sans lui, le dossier ne serait pas vérifié.
dumpbin=${SB_DUMPBIN:-}
if [ -z "$dumpbin" ]; then
  dumpbin=$(command -v dumpbin.exe || true)
fi
vswhere="/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe"
if [ -z "$dumpbin" ] && [ -x "$vswhere" ]; then
  dumpbin=$("$vswhere" -latest -products '*' -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' \
    | tr -d '\r' | tail -n 1)
fi
[ -n "$dumpbin" ] && [ -f "$(cygpath -u "$dumpbin")" ] \
  || fail "dumpbin introuvable : les dépendances ne peuvent pas être contrôlées (SB_DUMPBIN)."
dumpbin=$(cygpath -u "$dumpbin")

# Un « git status » en échec ne doit pas passer pour un arbre propre.
require_clean_tree() {
  local status
  status=$(git status --porcelain --untracked-files=all) || fail "git status a échoué."
  [ -z "$status" ] || fail "$1"
}
require_clean_tree "l'arbre a des changements non commités."
commit=$(git rev-parse HEAD)
name=stickman-battle-$(git rev-parse --short=7 HEAD)
out=$out_root/$name
files="StickmanBattle.exe sb_godot.dll steam_api64.dll version.txt"

# Un dossier n'est remplacé que s'il est bien un export de ce commit fait par ce script.
is_our_export() {
  [ "$(ls -A "$1" | LC_ALL=C sort | tr '\n' ' ')" = "$files " ] && grep -qx "commit=$commit" "$1/version.txt"
}
if [ -e "$out" ]; then
  [ "$redo" -eq 1 ] || fail "le dossier existe déjà : $out (--refaire pour le remplacer)."
  is_our_export "$out" || fail "$out ne ressemble pas à un export de ce commit : à ranger à la main."
fi

game_version=$(sed -n '/^\[workspace.package\]/,/^\[workspace.dependencies\]/s/^version = "\([0-9.]*\)".*/\1/p' Cargo.toml)
sim_version=$(sed -n 's/^pub const SIM_VERSION: u32 = \([0-9]*\);.*/\1/p' crates/sb_sim/src/lib.rs)
protocol=$(sed -n 's/^pub const PROTOCOL: u8 = \([0-9]*\);.*/\1/p' crates/sb_net/src/transport/card.rs)
[ -n "$game_version" ] && [ -n "$sim_version" ] && [ -n "$protocol" ] || fail "version illisible dans les sources."

mkdir -p target/export
work=$(mktemp -d "$root/target/export/work.XXXXXX")
new_dir=""
trap 'rm -rf "$work" ${new_dir:+"$new_dir"}' EXIT

# 1. La dll, avec le runtime C lié dedans, dans un dossier de compilation à part.
echo "Compilation de sb_godot (release, Steam, runtime statique)..."
target=x86_64-pc-windows-msvc
env -u CARGO_ENCODED_RUSTFLAGS -u STEAM_SDK_LOCATION RUSTFLAGS="-C target-feature=+crt-static" \
  cargo build --locked --release -p sb_godot --features steam --target "$target" \
  --target-dir target/export/cargo || fail "la compilation a échoué."
built=target/export/cargo/$target/release
# steam_api64.dll vient de la crate steamworks-sys verrouillée, pas d'une copie restée dans target/.
steam_version=$(tr -d '\r' < Cargo.lock | sed -n '/^name = "steamworks-sys"$/{n;s/^version = "\(.*\)"$/\1/p}')
[ -n "$steam_version" ] || fail "version de steamworks-sys illisible dans Cargo.lock."
steam_lib=""
for candidate in "$(cygpath -u "${CARGO_HOME:-$HOME/.cargo}")"/registry/src/*/"steamworks-sys-$steam_version"/lib/steam/redistributable_bin/win64/steam_api64.dll; do
  [ -f "$candidate" ] || continue
  if [ -n "$steam_lib" ] && ! cmp -s "$steam_lib" "$candidate"; then
    fail "deux copies différentes de steamworks-sys $steam_version dans le registre Cargo."
  fi
  steam_lib=$candidate
done
[ -n "$steam_lib" ] || fail "steam_api64.dll introuvable dans la crate steamworks-sys $steam_version."

# 2. La copie du commit, avec les dll dans bin/.
mkdir -p "$work/tree" "$work/out" "$work/appdata" "$work/localappdata" "$work/empty"
git archive "$commit" godot | tar -x -C "$work/tree"
project=$work/tree/godot
mkdir -p "$project/bin"
cp "$built/sb_godot.dll" "$steam_lib" "$project/bin/"

extension=$project/stickman_battle.gdextension
sed -i 's#^\(windows\.[a-z]*\.x86_64 = \)"[^"]*"#\1"res://bin/sb_godot.dll"#' "$extension"
[ "$(grep -c '"res://bin/sb_godot.dll"' "$extension")" -eq 2 ] || fail ".gdextension inattendu."
printf '\n[dependencies]\nwindows.release.x86_64 = { "res://bin/steam_api64.dll" : "" }\n' >> "$extension"

# Pas de logo Godot au démarrage : le fond des bandes (#1E2230).
sed -i 's#^\[application\].*#&\nboot_splash/show_image=false\nboot_splash/bg_color=Color(0.11764706, 0.13333334, 0.1882353, 1)#' \
  "$project/project.godot"
grep -q '^boot_splash/show_image=false' "$project/project.godot" || fail "project.godot inattendu."

sed -e "s#@TEMPLATE@#$(cygpath -m "$template")#" -e "s#@VERSION@#$game_version#g" \
  scripts/dev/export/export_presets.cfg > "$project/export_presets.cfg"

# 3. L'export. Godot sort au code 0 même après une erreur : on lit aussi ses journaux.
godot_run() {
  APPDATA=$(cygpath -w "$work/appdata") LOCALAPPDATA=$(cygpath -w "$work/localappdata") \
    timeout -k 10 600 "$godot" --headless --audio-driver Dummy "$@"
}
check_log() {
  if grep -qE 'ERROR|WARNING' "$1"; then
    grep -E -A2 'ERROR|WARNING' "$1" | head -n 20 >&2 || true
    fail "$2 signale des erreurs."
  fi
}
echo "Export..."
# Godot 4.7.2 peut planter à la fermeture du premier import (godotengine/godot#111048).
godot_run --path "$(cygpath -m "$project")" --import > "$work/import.log" 2>&1 \
  || godot_run --path "$(cygpath -m "$project")" --import > "$work/import.log" 2>&1 \
  || fail "l'import du projet a échoué."
check_log "$work/import.log" "l'import"
godot_run --path "$(cygpath -m "$project")" --export-release "Windows Desktop" \
  "$(cygpath -m "$work/out")/StickmanBattle.exe" > "$work/export.log" 2>&1 || fail "l'export a échoué."
check_log "$work/export.log" "l'export"

printf 'commit=%s\nsim_version=%s\nprotocol=%s\ndate=%s\ngame_version=%s\n' \
  "$commit" "$sim_version" "$protocol" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$game_version" \
  > "$work/out/version.txt"

# 4. Contrôles du dossier.
echo "Contrôles..."
# Critère 1.
is_our_export "$work/out" || fail "le dossier exporté ne contient pas exactement : $files"

# Critère 3 : aucun des trois fichiers ne demande le runtime Visual C++.
for binary in sb_godot.dll steam_api64.dll StickmanBattle.exe; do
  needs=$(MSYS_NO_PATHCONV=1 "$dumpbin" /nologo /dependents "$(cygpath -w "$work/out/$binary")") \
    || fail "dumpbin a échoué sur $binary."
  grep -qi 'kernel32\.dll' <<< "$needs" || fail "liste des dépendances de $binary illisible."
  if grep -qiE 'vcruntime|msvcp[0-9]|api-ms-win-crt-' <<< "$needs"; then
    fail "$binary demande le runtime Visual C++."
  fi
  if [ "$binary" = sb_godot.dll ]; then
    # La feature steam est bien là : sans elle, l'écran « Duel Steam » ne montrerait qu'un refus.
    grep -qi 'steam_api64\.dll' <<< "$needs" || fail "sb_godot.dll a été compilée sans Steam."
  fi
done

# Critère 5 : le contenu du .exe livré, lu par l'éditeur avec un script qui reste hors du jeu.
# L'extension ne se charge pas dans ce montage : les ERROR de ce lancement sont attendues et seules
# les lignes CONTENT comptent.
git ls-tree -r --name-only "$commit" godot | sed 's#^godot/#res://#' \
  | grep -E '\.(gd|tscn|tres|wav|ogg|po)$' > "$work/all.txt"
cat > "$work/check_content.gd" <<'GD'
extends SceneTree
func _init() -> void:
	var bad := 0
	var count := 0
	for path in FileAccess.get_file_as_string(OS.get_cmdline_user_args()[0]).split("\n", false):
		var dev := path.begins_with("res://tests/") or path.begins_with("res://tools/")
		var found := ResourceLoader.exists(path)
		if not dev and (path.get_extension() in ["wav", "ogg", "po"]):
			found = found and load(path) != null
		if found == dev:
			print("CONTENT ", "unexpected " if dev else "missing ", path)
			bad += 1
		count += 1
	if bad == 0 and count > 0:
		print("CONTENT ok ", count)
	quit()
GD
(cd "$work/empty" && godot_run --main-pack "$(cygpath -m "$work/out/StickmanBattle.exe")" \
  --script "$(cygpath -m "$work/check_content.gd")" -- "$(cygpath -m "$work/all.txt")") \
  > "$work/content.log" 2>&1 || true
if ! grep '^CONTENT ok' "$work/content.log"; then
  grep '^CONTENT' "$work/content.log" | head -n 20 >&2 || true
  fail "il manque des fichiers dans le jeu, ou des fichiers de développement y sont."
fi

# Critère 9.
properties=$(EXE=$(cygpath -w "$work/out/StickmanBattle.exe") powershell.exe -NoProfile -Command \
  '$v = (Get-Item -LiteralPath $env:EXE).VersionInfo; "$($v.ProductName)|$($v.FileVersion)"' | tr -d '\r')
[ "$properties" = "Stickman Battle|$game_version.0" ] || fail "propriétés du .exe inattendues : $properties"

# Critère 4 : démarrage du jeu livré, depuis son dossier puis depuis un autre, sans Godot ni Rust
# dans le PATH, avec APPDATA et LOCALAPPDATA isolés. À la fermeture depuis les menus, Godot 4.7.2
# signale des ressources encore tenues (la musique).
windows=$(cygpath -u "${SYSTEMROOT:-C:\\Windows}")
# Avec le PATH réduit, « timeout » serait celui de Windows : on garde le chemin de celui de Git.
timeout_bin=$(command -v timeout)
before=$(cd "$work/out" && sha256sum $files)
for from in "$work/out" "$work/empty"; do
  (cd "$from" && env -u GODOT4_BIN PATH="$windows/System32:$windows" \
    APPDATA="$(cygpath -w "$work/appdata")" LOCALAPPDATA="$(cygpath -w "$work/localappdata")" \
    "$timeout_bin" -k 10 60 "$work/out/StickmanBattle.exe" --headless --audio-driver Dummy --quit-after 60) \
    > "$work/start.log" 2>&1 || {
    tail -n 20 "$work/start.log" >&2
    fail "le jeu exporté ne démarre pas."
  }
  if grep 'ERROR' "$work/start.log" | grep -qv 'resources still in use at exit'; then
    grep -A2 'ERROR' "$work/start.log" | head -n 20 >&2 || true
    fail "le jeu exporté signale des erreurs au démarrage."
  fi
done
# Parcours par de vrais événements clavier, sur une copie du .exe livré : un override.cfg posé à côté
# de la copie (jamais dans le dossier livré) charge un pilote resté hors du jeu. Du double-clic
# (aucun argument) à l'écran « Duel Steam ». Rien n'est validé sur cet écran : valider ou afficher
# son identifiant initialiserait Steam.
mkdir -p "$work/drive"
cp "$work/out/StickmanBattle.exe" "$work/out/sb_godot.dll" "$work/out/steam_api64.dll" "$work/drive/"
cat > "$work/drive.gd" <<'GD'
extends Node
func _ready() -> void:
	await get_tree().create_timer(2.0).timeout
	print("DRIVE start ", _screen())
	await _press(KEY_ENTER)
	await _press(KEY_ENTER)
	# Down to the button by its name: its place in the list may change with the menus.
	for i in 20:
		var focus := get_viewport().gui_get_focus_owner()
		if focus and focus.name == &"DuelSteam":
			break
		await _press(KEY_DOWN)
	await _press(KEY_ENTER)
	get_tree().quit()

func _press(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.pressed = down
		Input.parse_input_event(event)
	await get_tree().create_timer(1.0).timeout
	print("DRIVE ", OS.get_keycode_string(code), " ", _screen())

func _screen() -> String:
	var shown := []
	for node in get_tree().root.find_children("*Screen", "Control", true, false):
		if node.is_visible_in_tree():
			shown.append(String(node.name))
	var focus := get_viewport().gui_get_focus_owner()
	return "%s focus=%s" % [",".join(shown), focus.name if focus else &"-"]
GD
printf '[autoload]\n\nExportDrive="*%s"\n' "$(cygpath -m "$work/drive.gd")" > "$work/drive/override.cfg"
(cd "$work/drive" && env -u GODOT4_BIN PATH="$windows/System32:$windows" \
  APPDATA="$(cygpath -w "$work/appdata")" LOCALAPPDATA="$(cygpath -w "$work/localappdata")" \
  "$timeout_bin" -k 10 60 ./StickmanBattle.exe --headless --audio-driver Dummy) > "$work/drive.log" 2>&1 \
  || {
    tail -n 20 "$work/drive.log" >&2
    fail "le parcours des menus ne s'est pas terminé."
  }
grep '^DRIVE' "$work/drive.log" | tr -d '\r' | sed 's/^DRIVE /  /' || true
if grep 'ERROR' "$work/drive.log" | grep -qv 'resources still in use at exit'; then
  grep -A2 'ERROR' "$work/drive.log" | head -n 20 >&2 || true
  fail "le parcours des menus signale des erreurs."
fi
grep -q '^DRIVE start TitleScreen ' "$work/drive.log" \
  || fail "le jeu exporté ne s'ouvre pas sur l'écran titre."
[ "$(grep '^DRIVE' "$work/drive.log" | tail -n 1 | tr -d '\r')" = "DRIVE Enter DuelSteamScreen focus=Peer" ] \
  || fail "l'écran « Duel Steam » n'est pas atteint depuis le double-clic."

[ "$before" = "$(cd "$work/out" && sha256sum $files)" ] && is_our_export "$work/out" \
  || fail "le lancement a modifié le dossier du jeu."

# 5. Le dossier est posé d'un bloc, par de seuls renommages dans $out_root : le nouveau y attend,
# l'ancien (--refaire) y est mis de côté et n'est effacé qu'une fois le nouveau en place.
[ "$(git rev-parse HEAD)" = "$commit" ] || fail "le commit a changé pendant l'export."
require_clean_tree "l'arbre a changé pendant l'export."
mkdir -p "$out_root"
new_dir=$(mktemp -d "$out_root/.nouveau.XXXXXX")
mv -T "$work/out" "$new_dir/$name" || fail "impossible de préparer le dossier dans $out_root."
aside=""
if [ -e "$out" ]; then
  aside=$(mktemp -d "$out_root/.ancien.XXXXXX")
  mv -T "$out" "$aside/$name" || {
    rmdir "$aside" || true
    fail "impossible de mettre l'ancien dossier de côté (jeu ouvert ?). Il est resté à $out."
  }
fi
mv -T "$new_dir/$name" "$out" || {
  [ -n "$aside" ] || fail "impossible de poser $out."
  if mv -T "$aside/$name" "$out"; then
    rmdir "$aside" || true
    fail "impossible de poser le nouveau dossier. L'ancien est remis à $out."
  fi
  fail "impossible de poser le nouveau dossier. L'ancien est gardé dans $aside/$name."
}
if [ -n "$aside" ]; then
  rm -rf "$aside" || echo "L'ancien dossier n'a pas pu être effacé : $aside" >&2
fi
echo "Dossier prêt : $(cygpath -w "$out") ($(du -sh "$out" | cut -f1))"
