#!/usr/bin/env bash
# Ouvre le projet Godot sans affichage et vérifie que le pont Rust répond.
# Demande GODOT4_BIN et une bibliothèque compilée (`cargo build`).
cd "$(dirname "$0")/../.." || exit 1
: "${GODOT4_BIN:?GODOT4_BIN is not set}"

# `user://` est commun à tous les arbres git : deux lancements en même temps se marchent dessus
# (playback_test, 25 décembre 2026). Chaque lancement a donc son dossier, vide au départ et supprimé
# à la fin, comme sur un runner neuf. GODOT_SMOKE_DATA_DIR en impose un, qui est alors gardé.
if [ -n "${GODOT_SMOKE_DATA_DIR:-}" ]; then
  data_dir=$GODOT_SMOKE_DATA_DIR
  mkdir -p "$data_dir" || exit 1
else
  data_dir=$(mktemp -d) || exit 1
  trap 'rm -rf "$data_dir"' EXIT
fi
data_dir=$(cd "$data_dir" && pwd) || exit 1
# Godot est un programme Windows : il lui faut un chemin avec une lettre de lecteur.
if command -v cygpath > /dev/null; then data_dir=$(cygpath -m "$data_dir") || exit 1; fi
# Windows lit APPDATA, Linux XDG_DATA_HOME.
export APPDATA=$data_dir XDG_DATA_HOME=$data_dir

# Godot ne découvre les extensions qu'à l'import.
import_project() { "$GODOT4_BIN" --headless --path godot --import; }

# Godot 4.7.2 peut planter à la fermeture du tout premier import d'un projet avec extension ;
# l'import est alors terminé et le suivant passe (godotengine/godot#111048). D'où un seul réessai.
if ! import_project; then
  echo "First import failed, retrying once (godotengine/godot#111048)" >&2
  import_project || exit 1
fi

# Godot sort avec le code 0 même après une erreur : on lit aussi sa sortie.
run() {
  local out status
  out=$("$GODOT4_BIN" --headless --path godot "$@" 2>&1)
  status=$?
  printf '%s\n' "$out"
  [ "$status" -eq 0 ] && ! grep -qE 'ERROR|WARNING' <<< "$out"
}

# La panique provoquée exprès écrit deux lignes ERROR attendues : celle du crochet de gdext
# (« ERROR: [panic fichier:ligne] », qui doit venir de sandbox.rs, le contrôle du nombre d'entrées)
# et le message du pont (« the simulation panicked »). Exactement une de chaque : une seconde
# panique sans rapport échoue. Toute autre ligne ERROR ou WARNING échoue aussi. Pour ce script
# seulement : `run` reste inchangé.
run_expecting_panic() {
  local out status
  out=$("$GODOT4_BIN" --headless --path godot "$@" 2>&1)
  status=$?
  printf '%s\n' "$out"
  [ "$status" -eq 0 ] || return 1
  local where=${PANIC_FILE:-sandbox}'\.rs'
  [ "$(grep -cE "^ERROR: \[panic .*$where" <<< "$out")" -eq 1 ] || return 1
  [ "$(grep -c 'the simulation panicked' <<< "$out")" -eq 1 ] || return 1
  ! grep -E 'ERROR|WARNING' <<< "$out" | grep -qvE "the simulation panicked|^ERROR: \[panic .*$where"
}

# Comme `run_expecting_panic`, pour un test qui en provoque PANICS, dans plusieurs jeux, et qui
# demande REMATCHES revanches que le menu doit refuser (un avertissement chacune). Exactement ces
# nombres, et aucune autre ligne ERROR ou WARNING.
run_expecting_panics() {
  local out status panic='^ERROR: \[panic .*(sandbox|sabre|last_stand|online_loop|replaying|host)\.rs'
  local stopped='^ERROR: sb_godot: the simulation panicked' rematch='^WARNING: MenuRoot\.rematch: refused: [{] *[}][[:space:]]*$'
  out=$("$GODOT4_BIN" --headless --path godot "$@" 2>&1)
  status=$?
  printf '%s\n' "$out"
  [ "$status" -eq 0 ] || return 1
  [ "$(grep -cE "$panic" <<< "$out")" -eq "$PANICS" ] || return 1
  [ "$(grep -c "$stopped" <<< "$out")" -eq "$PANICS" ] || return 1
  [ "$(grep -cE "$rematch" <<< "$out")" -eq "$REMATCHES" ] || return 1
  ! grep -E 'ERROR|WARNING' <<< "$out" | grep -vE "$panic" | grep -v "$stopped" | grep -qvE "$rematch"
}

# Deux hôtes qui lancent deux jeux différents : chacun écrit une ligne ERROR attendue, le refus de
# la poignée de main. Exactement deux, et aucune autre ligne ERROR ou WARNING.
run_expecting_two_refusals() {
  local out status refusal='^ERROR: sb_godot: the online game stopped: .*le même jeu'
  out=$("$GODOT4_BIN" --headless --path godot "$@" 2>&1)
  status=$?
  printf '%s\n' "$out"
  [ "$status" -eq 0 ] || return 1
  [ "$(grep -c "$refusal" <<< "$out")" -eq 2 ] || return 1
  ! grep -E 'ERROR|WARNING' <<< "$out" | grep -qv "$refusal"
}

# Refus à la synchronisation (critère 59) : le test provoque deux paniques de la boucle en ligne
# (pendant la synchronisation, puis en cours de partie) et le refus de deux hôtes à deux jeux
# différents. Exactement ces six lignes ERROR, et aucune autre ligne ERROR ou WARNING.
run_expecting_refusals_and_panics() {
  local out status panic='^ERROR: \[panic .*online_loop\.rs' stopped='^ERROR: sb_godot: the simulation panicked'
  local refusal='^ERROR: sb_godot: the online game stopped: .*le même jeu'
  out=$("$GODOT4_BIN" --headless --path godot "$@" 2>&1)
  status=$?
  printf '%s\n' "$out"
  [ "$status" -eq 0 ] || return 1
  [ "$(grep -cE "$panic" <<< "$out")" -eq 2 ] || return 1
  [ "$(grep -c "$stopped" <<< "$out")" -eq 2 ] || return 1
  [ "$(grep -c "$refusal" <<< "$out")" -eq 2 ] || return 1
  ! grep -E 'ERROR|WARNING' <<< "$out" | grep -vE "$panic" | grep -v "$stopped" | grep -qv "$refusal"
}

run --script res://tests/bridge_smoke.gd || exit 1
run --script res://tests/display_smoke.gd || exit 1
run --quit-after 10 || exit 1
run --script res://tests/input_reader_test.gd || exit 1
# Règles des touches en fonctions pures (ADR 0020, spec 008, tâche 23).
run --script res://tests/touches_test.gd || exit 1
run --script res://tests/nom_touche_test.gd || exit 1
# Capture d'une touche (spec 008, tâche 27).
run --script res://tests/key_capture_test.gd || exit 1
# Page TOUCHES (spec 008, tâches 28 et 29).
run --script res://tests/controls_screen_test.gd || exit 1
# Touches et Pause dans une partie (spec 008, tâche 26).
run --script res://tests/controls_game_test.gd || exit 1
run --script res://tests/skeleton_test.gd || exit 1
run --script res://tests/anim_kit_test.gd || exit 1
run --script res://tests/game_loop_test.gd || exit 1
run_expecting_panic --script res://tests/panic_test.gd || exit 1
run_expecting_panic --script res://tests/recording_test.gd || exit 1
run --script res://tests/playback_test.gd || exit 1
run --script res://tests/sabre_local_test.gd || exit 1
# La phrase d'information : sous le cadre du Sabre, entière dans l'écran.
run --script res://tests/notice_test.gd || exit 1
# Score, chrono et grand texte du Sabre : hors du cadre, des solides et des joueurs (spec 016).
run --script res://tests/sabre_texts_test.gd || exit 1
# Last Stand local à 8 joueurs (spec 006, tâche 17) : F8, cadre fixe, plateforme, HUD, replay F5/F6.
run --script res://tests/last_stand_local_test.gd || exit 1
# Flow en solo (spec 007, tâches 15 et 16) : compte à rebours, mort, relance, arrivée, Recommencer.
run --script res://tests/flow_solo_test.gd || exit 1
run --script res://tests/flow_splits_test.gd || exit 1
run --script res://tests/flow_argument_test.gd -- --flow || exit 1
PANIC_FILE=parkour_host run_expecting_panic --script res://tests/flow_panic_test.gd || exit 1
# `--arena=<nom>` (spec 016) : Les Corniches, Le Toit suspendu, les refus.
run --script res://tests/arena_launch_test.gd || exit 1
# Le vrai lancement : `_ready` lit la ligne de commande, seul puis avec un duel (refusé).
run --script res://tests/arena_command_line_test.gd -- --arena=ledges || exit 1
run --script res://tests/arena_command_line_test.gd -- --arena=ledges --duel=udp || exit 1
# Sons de la spec 012 : bus, routage, déclencheurs, annonceur, musique (une quarantaine de secondes).
run --script res://tests/sounds_test.gd || exit 1
# `--duel=steam` refusé sans jamais initialiser Steam (critère 55) : sans la feature, le message
# dit comment compiler ; avec elle, seuls des identifiants invalides sont essayés.
run --script res://tests/duel_steam_test.gd || exit 1
# Nom d'une arène vers le numéro que le pont attend en ligne (spec 016, critère 18).
run --script res://tests/arena_number_test.gd || exit 1
# Refus au lancement par la ligne de commande (critère 59) : le message seul, ni arène ni panique.
run --script res://tests/refusal_screen_test.gd -- --duel=carrier-pigeon --provoke-panic || exit 1
# Duel en UDP entre deux hôtes d'un même processus (critères 45 et 46). Le test se borne lui-même
# (images et temps réel) ; `timeout` est la ceinture : le script ne reste jamais bloqué. Les ports
# sont réservés par `udp_ports.gd` (plusieurs suites à la fois), rien n'est lié hors de 127.0.0.1.
export -f run
timeout -k 10 60 bash -c 'run "$@"' _ --script res://tests/udp_ports_test.gd || {
  echo "udp_ports_test.gd failed or timed out" >&2
  exit 1
}
timeout -k 10 180 bash -c 'run "$@"' _ --script res://tests/duel_udp_test.gd || {
  echo "duel_udp_test.gd failed or timed out" >&2
  exit 1
}
# Son de la parade sous rollback (spec 012, critère 6) : retard compté en pas, borné en tours.
timeout -k 10 180 bash -c 'run "$@"' _ --script res://tests/parry_sound_rollback_test.gd || {
  echo "parry_sound_rollback_test.gd failed or timed out" >&2
  exit 1
}
# Groupes en UDP dans un seul processus (spec 006, tâches 20 et 22), quelques secondes chacun :
# 3 hôtes, avec les refus d'arguments et d'une autre partie, puis 8 hôtes à Last Stand, avec
# relevés et replays.
export -f run_expecting_two_refusals
timeout -k 10 180 bash -c 'run_expecting_two_refusals "$@"' _ --script res://tests/room_udp_test.gd || {
  echo "room_udp_test.gd failed or timed out" >&2
  exit 1
}
export -f run_expecting_refusals_and_panics
timeout -k 10 180 bash -c 'run_expecting_refusals_and_panics "$@"' _ --script res://tests/refusal_sync_test.gd || {
  echo "refusal_sync_test.gd failed or timed out" >&2
  exit 1
}
timeout -k 10 180 bash -c 'run "$@"' _ --script res://tests/room_udp_8_test.gd || {
  echo "room_udp_8_test.gd failed or timed out" >&2
  exit 1
}
# Fin d'un match en ligne : repère « c'est toi » et taille du classement (spec 008, critère 31).
timeout -k 10 180 bash -c 'run "$@"' _ --script res://tests/match_end_you_test.gd || {
  echo "match_end_you_test.gd failed or timed out" >&2
  exit 1
}
# Menus (spec 008, réponse de Tom à la question T2). Sans affichage. Aucune clé de texte ne
# contient ERROR ni WARNING : `menu_text_test.gd` imprime les clés provisoires, et `run` les lirait
# comme une erreur. Les tests qui jouent l'UDP (groupe de 3 hôtes) sont sous `timeout` comme le duel. Le test du retour au menu provoque une
# panique exprès : il passe par le même contrôle que panic_test.gd.
for test in menu_screens_test menu_navigation_test menu_theme_test menu_text_test menu_title_test menu_input_test menu_traversal_test menu_sounds_test menu_options_test menu_keys_test menu_transitions_test menu_language_test menu_details_test menu_background_test menu_rematch_screen_test settings_two_windows_test dev_keys_test; do
  run --script "res://tests/$test.gd" || exit 1
done
timeout -k 10 180 bash -c 'run "$@"' _ --script res://tests/menu_launch_test.gd || {
  echo "menu_launch_test.gd failed or timed out" >&2
  exit 1
}
# Menu de partie (spec 008, tâche 19) : pause hors ligne, duel en UDP qui continue, confirmation
# avant de quitter.
timeout -k 10 180 bash -c 'run "$@"' _ --script res://tests/menu_pause_test.gd || {
  echo "menu_pause_test.gd failed or timed out" >&2
  exit 1
}
export -f run_expecting_panic
# Résultat d'un match local : joue de vrais matchs, et provoque une panique exprès.
PANIC_FILE=last_stand timeout -k 10 180 bash -c 'run_expecting_panic "$@"' _ --script res://tests/menu_result_test.gd || {
  echo "menu_result_test.gd failed or timed out" >&2
  exit 1
}
# Après une panique, rien ne repart (spec 008, critère 32) : parties locales, relecture, partie en
# ligne, revanche qui s'ouvre ; et l'exception de la synchronisation.
export -f run_expecting_panics
PANICS=9 REMATCHES=8 timeout -k 10 180 bash -c 'run_expecting_panics "$@"' _ --script res://tests/menu_panic_test.gd || {
  echo "menu_panic_test.gd failed or timed out" >&2
  exit 1
}
# Revanche en ligne : deux hôtes en UDP, plusieurs matchs joués en temps réel.
timeout -k 10 180 bash -c 'run "$@"' _ --script res://tests/menu_rematch_online_test.gd || {
  echo "menu_rematch_online_test.gd failed or timed out" >&2
  exit 1
}
# La même revanche avec les arènes : perdant d'un Sabre, puis 8 hôtes sur Le Toit suspendu.
timeout -k 10 180 bash -c 'run "$@"' _ --script res://tests/menu_rematch_arena_test.gd || {
  echo "menu_rematch_arena_test.gd failed or timed out" >&2
  exit 1
}
timeout -k 10 180 bash -c 'run_expecting_panic "$@"' _ --script res://tests/menu_return_test.gd || {
  echo "menu_return_test.gd failed or timed out" >&2
  exit 1
}
