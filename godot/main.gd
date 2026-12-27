extends Node2D
## Affiche l'arène, le squelette des joueurs et leur trait de recharge (boîte avec F1), et fait
## tourner la partie à 60 pas par seconde avec les entrées réelles de l'InputReader. Godot ne
## décide rien : tout vient du pont (SimDisplay), en px de simulation. Si la simulation panique,
## la boucle s'arrête et le message d'erreur reste à l'écran. La caméra applique le zoom et suit le joueur 0 à l'horizontale (calcul dans
## le pont, `camera_center_px`). Les bandes autour de la zone de jeu sont dessinées par bands.gd
## (étirement `canvas_items` + `expand`, project.godot) : voir ce fichier pour la raison.

## Fond de l'arène ET des bandes (critère 30). `default_clear_color` de project.godot (fenêtre
## avant le premier dessin) doit rester égal ; display_smoke.gd le vérifie.
const BACKGROUND := Color("#1E2230")
const SOLID := Color("#F2F2F2")
## Boîte de debug : gris d'interface, ni danger, ni objectif, ni couleur de joueur.
const BODY_BOX := Color("#8A90A0")
## Clignotement du trait de recharge quand le dash est refusé ou pressé trop tôt : gris d'interface
## (ni rouge-orangé, qui est le danger, ni jaune, qui est l'objectif). Durée et rythme : view.rs
## (DASH_FLASH_STEPS, DASH_FLASH_PERIOD). La partie vide est plus sombre pour rester lisible.
const FLASH_GRAY := Color("#8A90A0")
const FLASH_GRAY_EMPTY := Color("#505668")
## Sabre (critère 43). Lame : acier clair, la même pour les deux joueurs (la couleur du joueur
## reste celle du corps). Flash de touche : blanc pur. Segment de touche perdu : gris sombre.
## Aucun n'est rouge-orangé (danger) ni jaune (objectif).
const BLADE := Color("#D9DEE8")
const HIT_FLASH := Color("#FFFFFF")
const TOUCH_LOST := Color("#505668")
## Repères du fond, tous les GRID_STEP_PX px de simulation : sans eux, sur la piste plate, la
## caméra suit le stickman et rien ne montre qu'il avance. Gris sombre d'interface, sans sens de jeu.
const GRID := Color("#394058")
const GRID_STEP_PX := 200.0
const StickmanDraw := preload("res://stickman_draw.gd")
const RefusalSound := preload("res://refusal_sound.gd")
const SabreSounds := preload("res://sabre_sounds.gd")
const GameSounds := preload("res://game_sounds.gd")
## Sons provisoires générés avec ElevenLabs (art/elevenlabs/README.md) ; sans le fichier, le son
## produit par le code reste en place.
const HIT_SOUND := "res://sons/touche.wav"
const PARRY_SOUND := "res://sons/parade.wav"
const DASH_REFUSED_SOUND := "res://sons/dash_refuse.wav"
const DING_SOUND := "res://sons/elimination_ding.wav"
const ELIMINATION_SOUND := "res://sons/elimination.wav"
const ROUND_END_SOUND := "res://sons/fin_de_manche.wav"
const ROUND_START_SOUND := "res://sons/depart.wav"
## Sons de mouvement, fréquents : plusieurs variantes tirées au hasard, hauteur variée de +-5 %
## (art/elevenlabs/README.md, règle 4). Les sons de combat n'ont ni variante ni variation.
const JUMP_SOUNDS := ["res://sons/saut_1.wav", "res://sons/saut_2.wav", "res://sons/saut_3.wav"]
const LANDING_SOUNDS := ["res://sons/atterrissage_1.wav", "res://sons/atterrissage_2.wav",
		"res://sons/atterrissage_3.wav"]
const DASH_SOUNDS := ["res://sons/dash_1.wav", "res://sons/dash_2.wav"]
const MOVEMENT_PITCH := 1.05
## Bus des sons de partie (default_bus_layout.tres) : effets sous Master, annonceur à part.
const BUS_EFFECTS := &"Effets"
## Polyphonie (spec 012, critère 4) : une touche n'en coupe pas une autre. Combat : au moins 4 ;
## mouvement : 8.
const COMBAT_POLYPHONY := 4
const MOVEMENT_POLYPHONY := 8
const SabreHud := preload("res://sabre_hud.gd")
const Build := preload("res://build.gd")
const LastStandHud := preload("res://last_stand_hud.gd")
const OnlineHud := preload("res://online_hud.gd")
const HopDraw := preload("res://hop_draw.gd")
const HopHud := preload("res://hop_hud.gd")
const PaintLayer := preload("res://paint_layer.gd")
const Launch := preload("res://launch.gd")

var _sim := SimDisplay.new()
var _zoom: float = SimDisplay.display_zoom()
var _show_box := false
## 0 = arène de test, 1 = piste de test (SimDisplay.start). F2 passe de l'une à l'autre.
var _arena := 0
## Lus une seule fois au lancement (ADR 0006, section 4), puis seulement dessinés. Le zoom est
## celui du jeu affiché (SimDisplay.game_zoom) : 110/96 au Last Stand, relu avec le cadre.
var _frame := Rect2()
var _solids: Array[Rect2] = []
## Pose lue (SimDisplay.player_pose) pour chaque stickman au dernier dessin : skeleton_test.gd
## vérifie que le dessin lit bien la pose exposée.
var _drawn_pose: Array[int] = []
## Vrai après une panique de la simulation : plus rien n'avance, plus rien ne repart.
var _crashed := false
## Vrai après le refus d'une partie en ligne (`_show_refusal`) : il ne reste que le message.
var _refused := false
## Calque de tout l'affichage de partie (HUD, textes, identifiant Steam).
var _hud: CanvasLayer
## Nombre de sons de refus de dash lancés (lu par les tests).
var _refusal_sounds_played := 0
var _sound_player := AudioStreamPlayer.new()
var _hit_player := AudioStreamPlayer.new()
var _parry_player := AudioStreamPlayer.new()
var _jump_player := AudioStreamPlayer.new()
var _landing_player := AudioStreamPlayer.new()
var _dash_player := AudioStreamPlayer.new()
var _ding_player := AudioStreamPlayer.new()
var _elimination_player := AudioStreamPlayer.new()
var _round_end_player := AudioStreamPlayer.new()
var _round_start_player := AudioStreamPlayer.new()
## Sons du sabre, du mouvement et annonceur de la spec 012 (game_sounds.gd) : coup, parade ratée,
## choc, étourdi, double saut, glissade, saut mural, pas, victoire et voix.
var _sounds := GameSounds.new()
## Les lecteurs de ce script, par nom de son (`_route_players`), et ce que `_fire` en a fait :
## nombre de lancements réels et dernière montée de niveau en dB, par son (lus par les tests).
var _owned := {}
var launches := {}
var last_boost_db := {}
## Nombre de sons de mouvement, d'élimination, de fin de manche et de départ lancés (lus par les
## tests). Un ding et un son d'élimination partent ensemble : un seul compte.
var _jump_sounds_played := 0
var _landing_sounds_played := 0
var _dash_sounds_played := 0
var _elimination_sounds_played := 0
var _round_end_sounds_played := 0
var _round_start_sounds_played := 0
## Nombre de sons de touche et de parade lancés (lu par les tests).
var _hit_sounds_played := 0
var _parry_sounds_played := 0
## Scores, chrono et textes du Sabre, sur le calque d'interface (sabre_hud.gd).
var _sabre_hud: Node2D
## Temps, joueurs en jeu et classement du Last Stand, sur le calque d'interface
## (last_stand_hud.gd).
var _last_stand_hud: Node2D
## Hop (spec 017) : la piste et les lasers de cette image (SimDisplay.hop_scene), vide hors de Hop,
## et ses textes, sur le calque d'interface (hop_hud.gd).
var _hop := {}
## Le disque de son sol (hop_draw.gd), lu une fois par partie.
var _hop_disc := {}
var _hop_hud: Node2D
## Les autres joueurs de Hop, semi-transparents : dessinés pleins dans un groupe, qui s'efface d'un
## bloc. Joueur par joueur, les traits superposés d'un corps laisseraient voir leurs jointures.
var _hop_others: CanvasGroup
var _hop_others_layer: Node2D
## Par-dessus : le joueur de cet écran, puis la moitié avant des lasers.
var _hop_front: Node2D
## Ping et textes d'état du duel en ligne (online_hud.gd), vides hors d'un duel.
var _online_hud: Node2D
## Vitesse horizontale du joueur 0 en px/s, en haut à gauche (F3). Outil de mise au point.
var _speed_label := Label.new()
## FPS affichés en bas à droite si l'option du même nom est active (reglages.gd). Gris
## d'interface, comme F3 : ni danger, ni objectif.
var _stats_label := Label.new()
## Instant (ms) de la dernière mise à jour du texte : quatre fois par seconde, pour qu'il se lise.
var _stats_at_ms := 0
## Message de F5 (chemin du fichier, ou pourquoi rien n'est écrit), en bas à gauche. Gris
## d'interface, comme F3 : ni danger, ni objectif.
var _notice_label := Label.new()
## Instant (ms, Time.get_ticks_msec) où le message disparaît. Affichage seulement.
var _notice_until_ms := 0
## Nom du kit d'animation (F7), à part : il n'écrase pas le message de F5 ou F6 encore affiché.
var _kit_label := Label.new()
var _kit_until_ms := 0
const NOTICE_MS := 8000
## La place basse, comptée en 16:9 : sous le cadre du Sabre, qui finit vers y = 968. Un message trop
## long pour l'écran remonte : son bas s'arrête à NOTICE_BOTTOM. Dans une fenêtre plus haute (16:10),
## le terrain reste au milieu, donc descend : cette place descend d'autant (`notice_shift`).
const NOTICE_Y := 980
const NOTICE_BOTTOM := 1064
## Sous un écran de menu qui occupe le bas (barre d'aide, carte de résultat).
const NOTICE_OVER_SCREEN_Y := 860
## Sous un tel écran, un message de plus de trois lignes finit ici, au-dessus de la carte de
## l'écran de résultat (haut à 994).
const NOTICE_OVER_SCREEN_END := 984
const NOTICE_X := 32.0
const NOTICE_WIDTH := 1856.0
## Écart avec le classement, quand la phrase est à sa gauche.
const NOTICE_GAP := 18.0
## Le nom du kit d'animation (F7) ne reste qu'un instant.
const KIT_NOTICE_MS := 2000
## Dossier des replays (critère 22), et résultat du dernier F5 (dictionnaire de
## SimDisplay.save_recording, lu par les tests).
const REPLAY_DIR := "user://replays"
## Dossier réel des replays (F5 y écrit, F6 y lit). Les tests le changent pour ne rien laisser
## dans le dossier de l'utilisateur.
var replay_dir := ProjectSettings.globalize_path(REPLAY_DIR)
var _last_save := {}
## Arrêt automatique pour les essais (`--quit-after=<pas>`) : nombre de pas confirmés à atteindre,
## 0 = aucun. Sans effet hors d'une partie en ligne.
var _quit_after := 0
## Résultat du dernier F6 (dictionnaire de SimDisplay.toggle_playback, lu par les tests).
var _last_playback := {}
## Texte de la relecture, en haut sous la vitesse : permanent tant qu'elle dure (fabriqué par le
## pont). Gris d'interface, comme F3 et F5 : ni danger, ni objectif.
var _banner_label := Label.new()
## Dernier SimDisplay.view_epoch() vu : quand il change, la partie affichée a changé (début ou
## fin d'une relecture) et le cadre et les solides sont relus.
var _view_epoch := -1
## Identifiant Steam du joueur local, en haut à droite, permanent en mode Steam (critère 55). Gris
## d'interface : ni danger, ni objectif.
var _steam_label := Label.new()

@onready var _camera: Camera2D = $Camera
@onready var _bands: Node2D = $BandsLayer/Bands
@onready var _reader: Node = $InputReader
@onready var _error_label: Label = $ErrorLayer/ErrorLabel


## Vrai si le menu a posé son propre SimDisplay dans cette scène (tâche 6 de la spec 008) :
## alors cette scène ne rouvre pas le menu. Faux tant que le menu ne lance pas de partie.
var _adopted := false
## Ce que le lancement du menu a rendu (dictionnaire de `Launch`), posé par `adopt_display`.
var _launch := {}
## Faux tant qu'un écran de menu est ouvert par-dessus la partie : les touches de développement
## (F1 à F7) sont alors ignorées. F11 reste à cette scène. Posé par MenuRoot (ADR 0018, point 4).
var keys_enabled := true
## Vrai quand l'écran de menu ouvert ne montre rien en bas (écran de fin en ligne) : la phrase
## d'information garde alors sa place basse. MenuRoot l'écrit avec `keys_enabled`.
var low_place_free := false
## Table des touches donnée au lecteur la dernière fois : il n'est rappelé que si elle change,
## car `set_bindings` relâche toutes les touches à chaque appel accepté (F11 ou un volume changé
## en partie ne doivent rien relâcher).
var _pushed_bindings: Array = []


## `--menu` ouvre le menu à la place de la partie directe. Le jeu exporté (`exported`, spec 015)
## l'ouvre sans `--menu` : le double-clic arrive sur les menus. Les arguments de lancement
## (`--duel`, `--room`, `--track`, `--box`, `--arena`, `--hop`) gagnent dans les deux cas. ADR 0018,
## point 2.
static func _wants_menu(args: PackedStringArray, exported := false) -> bool:
	var asked := "--menu" in args
	if not asked and not exported:
		return false
	for arg in args:
		for launch_argument in ["--duel", "--room", "--track", "--box", "--arena", "--hop"]:
			if arg == launch_argument or arg.begins_with(launch_argument + "="):
				if asked:
					print("--menu ignored: %s starts the game directly" % arg)
				return false
	return true


## Le menu a lancé la partie sur `display` (un SimDisplay déjà démarré par `Launch`) et le donne
## à cette scène, AVANT `add_child` (ADR 0018, point 3). `launch` est le dictionnaire rendu par
## `Launch`. Cette scène ne relance alors rien : ni partie locale, ni `--track`, ni `--duel`,
## ni `--room`.
func adopt_display(display: SimDisplay, launch: Dictionary) -> void:
	_sim = display
	_adopted = true
	_launch = launch


func _ready() -> void:
	if not _adopted and _wants_menu(OS.get_cmdline_user_args(), Build.exported):
		set_process(false)
		set_process_input(false)
		# Les nœuds créés par les valeurs initiales des champs n'entrent jamais dans l'arbre
		# ici : sans ce `free`, Godot signale des objets perdus à la sortie.
		for orphan in [_sound_player, _hit_player, _parry_player, _jump_player, _landing_player,
				_dash_player, _ding_player, _elimination_player, _round_end_player,
				_round_start_player, _sounds, _speed_label, _stats_label, _notice_label,
				_kit_label, _banner_label, _steam_label]:
			orphan.free()
		get_tree().change_scene_to_file.call_deferred("res://menus/menu_root.tscn")
		return
	_sound_player.stream = _sound_or(DASH_REFUSED_SOUND, RefusalSound.make())
	add_child(_sound_player)
	_hit_player.stream = _sound_or(HIT_SOUND, SabreSounds.make_hit())
	add_child(_hit_player)
	_parry_player.stream = _sound_or(PARRY_SOUND, SabreSounds.make_parry())
	add_child(_parry_player)
	_jump_player.stream = _randomized(JUMP_SOUNDS)
	_landing_player.stream = _randomized(LANDING_SOUNDS)
	_dash_player.stream = _randomized(DASH_SOUNDS)
	_ding_player.stream = _sound_or(DING_SOUND, null)
	_elimination_player.stream = _sound_or(ELIMINATION_SOUND, null)
	_round_end_player.stream = _sound_or(ROUND_END_SOUND, null)
	_round_start_player.stream = _sound_or(ROUND_START_SOUND, null)
	for player in [_jump_player, _landing_player, _dash_player, _ding_player, _elimination_player,
			_round_end_player, _round_start_player]:
		add_child(player)
	_route_players()
	add_child(_sounds)
	var hud := CanvasLayer.new()
	_hud = hud
	hud.layer = 15
	add_child(hud)
	_speed_label.visible = not Build.exported
	_speed_label.position = Vector2(32, 24)
	_speed_label.add_theme_font_size_override("font_size", 36)
	_speed_label.add_theme_color_override("font_color", BODY_BOX)
	hud.add_child(_speed_label)
	_stats_label.visible = false
	_stats_label.position = Vector2(32, 1022)
	_stats_label.custom_minimum_size = Vector2(1856, 0)
	_stats_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_stats_label.add_theme_font_size_override("font_size", 26)
	_stats_label.add_theme_color_override("font_color", BODY_BOX)
	hud.add_child(_stats_label)
	_notice_label.visible = false
	_notice_label.position = Vector2(NOTICE_X, NOTICE_Y)
	_notice_label.custom_minimum_size = Vector2(NOTICE_WIDTH, 0)
	_notice_label.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY
	_notice_label.add_theme_font_size_override("font_size", 28)
	_notice_label.add_theme_color_override("font_color", BODY_BOX)
	hud.add_child(_notice_label)
	_kit_label.visible = false
	_kit_label.position = Vector2(32, 890)
	_kit_label.add_theme_font_size_override("font_size", 28)
	_kit_label.add_theme_color_override("font_color", BODY_BOX)
	hud.add_child(_kit_label)
	_banner_label.visible = false
	_banner_label.position = Vector2(32, 72)
	_banner_label.custom_minimum_size = Vector2(1856, 0)
	_banner_label.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY
	_banner_label.add_theme_font_size_override("font_size", 28)
	_banner_label.add_theme_color_override("font_color", BODY_BOX)
	hud.add_child(_banner_label)
	_steam_label.visible = false
	# En haut à droite, sous le ping et son avertissement (online_hud.gd).
	_steam_label.position = Vector2(32, 104)
	_steam_label.custom_minimum_size = Vector2(1856, 0)
	_steam_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_steam_label.add_theme_font_size_override("font_size", 28)
	_steam_label.add_theme_color_override("font_color", BODY_BOX)
	hud.add_child(_steam_label)
	_sabre_hud = SabreHud.new()
	_sabre_hud.sim = _sim
	hud.add_child(_sabre_hud)
	_last_stand_hud = LastStandHud.new()
	_last_stand_hud.sim = _sim
	hud.add_child(_last_stand_hud)
	_hop_hud = HopHud.new()
	hud.add_child(_hop_hud)
	_hop_others = CanvasGroup.new()
	_hop_others_layer = PaintLayer.new()
	_hop_others_layer.paint = _draw_hop_others
	_hop_others.add_child(_hop_others_layer)
	add_child(_hop_others)
	_hop_front = PaintLayer.new()
	_hop_front.paint = _draw_hop_front
	add_child(_hop_front)
	_online_hud = OnlineHud.new()
	_online_hud.sim = _sim
	hud.add_child(_online_hud)
	_camera.zoom = Vector2(_zoom, _zoom)
	_bands.color = BACKGROUND
	_push_controls()
	var settings := get_node_or_null(^"/root/Reglages")
	if settings != null:
		settings.changed.connect(_on_setting_changed)
	_show_box = "--box" in OS.get_cmdline_user_args()
	if _adopted:
		_after_new_game()
		_show_adopted_launch()
	else:
		_start_game(0)
		if "--track" in OS.get_cmdline_user_args():
			_start_game(1)
		# `--arena` et `--hop` prennent la main : avec `--duel` ou `--room`, le pont refuse et rien d'autre
		# ne démarre.
		if not _start_arena_from_arguments(OS.get_cmdline_user_args()) \
				and not _start_hop_from_arguments(OS.get_cmdline_user_args()):
			_start_duel_from_arguments(OS.get_cmdline_user_args())
			# Un duel refusé n'ouvre rien d'autre derrière son écran.
			if not _refused:
				_start_room_from_arguments(OS.get_cmdline_user_args())
	_choose_anim_kit_from_arguments(OS.get_cmdline_user_args())
	_configure_report_from_arguments(OS.get_cmdline_user_args())
	# Lancée sans le menu : la musique de combat démarre ici. Lancée par le menu, c'est le menu qui
	# la demande (MenuRoot.start_game).
	if not _adopted and not _refused:
		var music := _music()
		if music != null:
			music.play_track(&"combat")
	# Pour voir l'écran d'erreur : la simulation panique exprès au premier pas.
	if "--provoke-panic" in OS.get_cmdline_user_args():
		_sim.debug_provoke_panic()


## Les touches et la zone morte des réglages (ADR 0020), données au lecteur d'entrées.
func _push_controls() -> void:
	var settings := get_node_or_null(^"/root/Reglages")
	if settings == null:
		return
	var keyboard: Dictionary = settings.bindings("keyboard")
	var gamepad: Dictionary = settings.bindings("gamepad")
	gamepad["move"] = settings.move()
	if [keyboard, gamepad] != _pushed_bindings:
		if _reader.set_bindings(keyboard, gamepad):
			_pushed_bindings = [keyboard, gamepad]
		else:
			push_error("the input reader refused the key bindings: %s %s" % [keyboard, gamepad])
	# Sans effet si la valeur ne change pas.
	_reader.set_dead_zone(settings.dead_zone())


func _on_setting_changed(key: StringName) -> void:
	if key in [&"bindings", &"move", &"dead_zone"]:
		_push_controls()


## Duel en ligne (critères 45 et 55), après `--` : `--duel=udp --slot=<0|1> --local=<ip:port>
## --peer=<ip:port>` sur un PC, ou `--duel=steam --peer=<identifiant Steam 64 bits de l'autre>`
## entre deux PC (`--duel=steam` seul donne l'identifiant Steam du joueur). Ce script ne fait que
## lire les arguments et les passer au pont, qui vérifie tout et décide. Sans `--duel`, rien ne
## change. Un refus ne laisse que son message, à l'écran et dans la sortie. Rend vrai
## si le duel est lancé.
func _start_duel_from_arguments(args: PackedStringArray) -> bool:
	var mode := _argument(args, "duel")
	if mode.is_empty():
		# `--duel` sans valeur : un oubli, pas l'absence de duel.
		for arg in args:
			if arg == "--duel" or arg == "--duel=":
				_bad_mode(_duel_refused, "--duel has no value (udp or steam)")
				return false
		return false
	if mode == "steam":
		return _start_steam_duel(_argument(args, "peer"))
	if mode != "udp":
		_bad_mode(_duel_refused, "--duel=%s (udp or steam expected)" % mode)
		return false
	var result := Launch.duel_udp(_sim, _argument(args, "slot"), _argument(args, "local"),
			_argument(args, "peer"))
	if not result["ok"]:
		_duel_refused(result["message"])
		return false
	_show_notice(result["message"])
	_print_without_ids(result["message"])
	_after_new_game()
	return true


## Duel par Steam (critère 55). L'identifiant Steam du joueur local reste affiché en haut à droite
## (`_steam_label`) : c'est lui que l'autre joueur doit taper. Il n'est pas écrit dans la sortie.
func _start_steam_duel(peer: String) -> bool:
	var result := Launch.duel_steam(_sim, peer)
	if not result["ok"]:
		_duel_refused(result["message"])
		return false
	_show_steam_id(result["steam_id"])
	_print_without_ids(result["message"])
	if not result["duel"]:
		# Pas de duel : le message reste affiché tant que le jeu tourne.
		_show_notice(result["message"])
		_notice_until_ms = 1 << 62
		return false
	_show_notice(result["message"])
	_after_new_game()
	return true


## Groupe de 2 à 8 joueurs en ligne à Last Stand (spec 006, critère 37), après
## `--` : `--room=udp --slot=<n> --local=<ip:port> --peers=<ip:port>,<ip:port>,...` sur un PC
## (`--peers` : les adresses de tous les joueurs, la vôtre comprise, dans l'ordre des
## emplacements, la même liste sur chaque instance), ou `--room=steam --ids=<id>,<id>,...` /
## `--ids-file=<fichier>` entre plusieurs PC (`--room=steam` seul donne l'identifiant Steam du
## joueur). `--room-game=sandbox` joue au bac à sable à la place (essais et mesures). Comme pour le duel : ce script lit les arguments et les passe au pont, qui vérifie
## tout et décide ; un refus ne laisse que son message. Rend vrai si la partie est lancée.
func _start_room_from_arguments(args: PackedStringArray) -> bool:
	var mode := _argument(args, "room")
	if mode.is_empty():
		for arg in args:
			if arg == "--room" or arg == "--room=":
				_bad_mode(_room_refused, "--room has no value (udp or steam)")
				return false
		return false
	var game := _argument(args, "room-game")
	if mode == "steam":
		return _start_steam_room(_argument(args, "ids"), _argument(args, "ids-file"), game)
	if mode != "udp":
		_bad_mode(_room_refused, "--room=%s (udp or steam expected)" % mode)
		return false
	var result := Launch.room_udp(_sim, _argument(args, "slot"), _argument(args, "local"),
			_argument(args, "peers"), game)
	if not result["ok"]:
		_room_refused(result["message"])
		return false
	_show_notice(result["message"])
	_print_without_ids(result["message"])
	_after_new_game()
	return true


## Groupe par Steam (même présentation que le duel : l'identifiant du joueur local reste affiché).
func _start_steam_room(ids: String, ids_file: String, game: String) -> bool:
	var result := Launch.room_steam(_sim, ids, ids_file, game)
	if not result["ok"]:
		_room_refused(result["message"])
		return false
	_show_steam_id(result["steam_id"])
	_print_without_ids(result["message"])
	_show_notice(result["message"])
	if not result["duel"]:
		_notice_until_ms = 1 << 62
		return false
	_after_new_game()
	return true


## `text` dans la sortie, sans identifiant Steam (le journal peut être envoyé à quelqu'un).
static func _print_without_ids(text: String) -> void:
	print(_without_ids(text))


static func _without_ids(text: String) -> String:
	return RegEx.create_from_string("\\d{15,}").sub(text, "<identifiant>", true)


## L'identifiant Steam du joueur local, en haut à droite. Jamais dans la sortie, qui va au journal.
func _show_steam_id(steam_id: String) -> void:
	_steam_label.text = "Ton identifiant Steam : %s" % steam_id
	_steam_label.visible = true


## Partie lancée par le menu : son message (comme après un lancement par argument) en avis et
## dans la sortie, et l'identifiant Steam s'il y en a un.
func _show_adopted_launch() -> void:
	if not str(_launch.get("steam_id", "")).is_empty():
		_show_steam_id(_launch["steam_id"])
	var message := str(_launch.get("message", ""))
	if not message.is_empty():
		_print_without_ids(message)
		_show_notice(message)


## Mode de partie en ligne illisible sur la ligne de commande : le détail va à la console, l'écran
## dit au joueur quoi faire.
func _bad_mode(refused: Callable, detail: String) -> void:
	printerr(detail)
	refused.call("ce mode de jeu n'existe pas. Ferme le jeu, relance-le et choisis "
			+ "« Jouer en ligne » dans le menu.")


func _room_refused(message: String) -> void:
	_show_refusal("Partie en ligne refusée : %s" % message)


func _duel_refused(message: String) -> void:
	_show_refusal("Duel refusé : %s" % message)


## Écran de refus (spec 003, critère 59) : le message seul, qui reste. La partie ne se dessine
## plus, n'avance plus et les touches de développement sont ignorées. `text` est affiché tel quel.
func _show_refusal(text: String) -> void:
	_refused = true
	_hud.visible = false
	_hop_others.visible = false
	_hop_front.visible = false
	_error_label.text = text
	_error_label.visible = true
	# La musique de combat déjà lancée (refus à la synchronisation) cède à celle des menus (P).
	# Au lancement, aucune piste n'est demandée : rien ne change.
	var music := _music()
	if music != null and music.current != &"":
		music.play_track(&"menu")
	queue_redraw()
	printerr(_without_ids(text))


## `--arena=<nom>` (spec 016, provisoire en attendant les menus) : une arène nouvelle, en local.
## Le pont vérifie tout et décide ; un refus ne laisse que son message (`_show_refusal`). Rend
## vrai si l'argument est là, même refusé.
func _start_arena_from_arguments(args: PackedStringArray) -> bool:
	var name := _argument(args, "arena")
	if name.is_empty() and "--arena" not in args and "--arena=" not in args:
		return false
	var online_asked := false
	for arg in args:
		if arg.get_slice("=", 0) in ["--duel", "--room"]:
			online_asked = true
	var result := Launch.arena_local(_sim, name, online_asked)
	if not result["ok"]:
		_show_refusal(result["message"])
		return true
	_show_notice(result["message"])
	print(result["message"])
	_after_new_game()
	return true


## `--hop=<n>` (spec 017, P) : Hop en local à `n` joueurs, 1 sans nombre. Comme `--arena` : le pont
## vérifie tout et décide, un refus ne laisse que son message. Rend vrai si l'argument est là, même
## refusé.
func _start_hop_from_arguments(args: PackedStringArray) -> bool:
	var asked := false
	var online_asked := false
	for arg in args:
		var name := arg.get_slice("=", 0)
		asked = asked or name == "--hop"
		online_asked = online_asked or name in ["--duel", "--room"]
	if not asked:
		return false
	var result := Launch.hop_local(_sim, Launch.hop_players(args), online_asked)
	if not result["ok"]:
		_show_refusal(result["message"])
		return true
	_show_notice(result["message"])
	print(result["message"])
	_after_new_game()
	return true


## Kit d'animation (spec 004) : `--anim-kit=souple|sec|lourd` après `--`, pour les tests et les
## captures. Sans l'argument, le kit souple. Un nom inconnu est refusé avec un message : le kit
## reste le souple. Réglage local, jamais enregistré.
func _choose_anim_kit_from_arguments(args: PackedStringArray) -> void:
	var name := _argument(args, "anim-kit")
	if name.is_empty():
		for arg in args:
			if arg == "--anim-kit" or arg == "--anim-kit=":
				name = "?"
		if name.is_empty():
			return
	if not _sim.set_anim_kit(name):
		var text := "--anim-kit=%s : kit inconnu (souple, sec ou lourd), kit %s gardé" \
				% [name, _sim.anim_kit_name()]
		_show_notice(text)
		printerr(text)


## F7 : kit d'animation suivant (souple, sec, lourd, souple), son nom en gris d'interface un instant.
## Affichage seulement : la simulation ne le sait pas.
func _next_anim_kit() -> void:
	_show_kit("Kit d'animation : %s" % _sim.next_anim_kit())


## Relevé des compteurs d'un groupe en ligne (spec 006, critères 27 et 38) : le pont l'écrit, ce
## script ne fait que lui dire où (`--report-file=<chemin>`, sinon le dossier des replays) et lire
## `--quit-after=<pas>` (outil d'essai : quitter une fois ce nombre de pas confirmés).
func _configure_report_from_arguments(args: PackedStringArray) -> void:
	_sim.configure_report(replay_dir, _argument(args, "report-file"))
	for arg in args:
		if arg == "--quit-after" or arg.begins_with("--quit-after="):
			var text := _argument(args, "quit-after")
			if text.is_valid_int() and int(text) > 0:
				_quit_after = int(text)
			else:
				var message := "--quit-after=%s refusé : un entier positif est attendu" % text
				_show_notice(message)
				printerr(message)


## Arrêt d'essai : rend vrai quand la partie en ligne a confirmé `_quit_after` pas, ou qu'elle est
## finie (état final : le relevé est déjà écrit, rien ne bougera plus). Le relevé est écrit avant
## de quitter (une seule fois : s'il est déjà écrit à la fin de la partie, rien de plus).
func _quit_after_reached() -> bool:
	if _quit_after <= 0:
		return false
	var status := _sim.online_status()
	if status == "offline":
		return false
	if _sim.online_confirmed_steps() >= _quit_after or status in ["disconnected", "desynchronized", "failed"] \
			or _crashed:
		_write_report_on_exit()
		return true
	return false


## Fermeture de la fenêtre ou arrêt demandé : le relevé d'une partie en ligne en cours s'écrit.
func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST:
		_write_report_on_exit()


func _write_report_on_exit() -> void:
	var result := _sim.write_report_on_exit()
	if not result["message"].is_empty():
		print(result["message"])


## Valeur de `--nom=valeur` dans `args`, chaîne vide si l'argument manque.
func _argument(args: PackedStringArray, name: String) -> String:
	var prefix := "--%s=" % name
	for arg in args:
		if arg.begins_with(prefix):
			return arg.substr(prefix.length())
	return ""


## Nouvelle partie sur `arena`. Cadre et solides ne sont relus qu'ici (ADR 0006, section 4).
func _start_game(arena: int) -> void:
	var result := Launch.sandbox(_sim, arena)
	if not result["ok"]:
		push_error(result["message"])
		return
	_arena = arena
	_read_arena()
	_update_camera()


## Après une partie neuve décidée par le pont (F2, F4) : arène du bac à sable, cadre, solides,
## caméra. `_arena` ne suit que le bac à sable (0 arène de test, 1 piste).
func _after_new_game() -> void:
	_sounds.reset_announcer()
	_arena = _sim.sandbox_arena()
	_read_arena()
	_update_camera()


## Cadre et solides de la partie affichée (celle du joueur, ou la relecture), relus quand elle
## change (ADR 0006, section 4). Les solides sont aussi relus à chaque image, pour les murs du
## Sabre qui bougent (spec 009, critère 5).
func _read_arena() -> void:
	_zoom = _sim.game_zoom()
	_camera.zoom = Vector2(_zoom, _zoom)
	_frame = _sim.frame_px()
	_solids = _sim.solids_px()
	_view_epoch = _sim.view_epoch()
	_hop_disc = HopDraw.make_disc(_sim.hop_disc())
	_read_hop()


## Hop, relu dans l'état à chaque image, sans rien garder : une correction en ligne peut faire
## revenir un éliminé (spec 017). Hors de Hop, tout est vide et rien ne se dessine.
func _read_hop() -> void:
	_hop = _sim.hop_scene()
	_hop_hud.hud = _sim.hop_hud()
	# Les calques de Hop peuvent se dessiner avant `_draw`.
	if not _hop.is_empty():
		_drawn_pose.resize(_sim.player_count())
	var others := 1.0
	for slot in _sim.player_count():
		others = minf(others, _sim.player_alpha(slot))
	_hop_others.self_modulate.a = others
	_hop_others.visible = not _hop.is_empty() and others < 1.0
	_hop_front.visible = not _hop.is_empty()
	_hop_others_layer.queue_redraw()
	_hop_front.queue_redraw()
	_hop_hud.queue_redraw()


## Pour les tests qui ne parlent pas de son : retire tous les flux. Un son encore en cours à la
## sortie garde son flux en vie, et Godot signale alors des ressources perdues (en mode sans
## affichage, le mixeur ne les libère qu'après une trentaine d'images).
func silence() -> void:
	for player in get_children().filter(func(n): return n is AudioStreamPlayer):
		player.stream = null
	_sounds.silence()


func _process(delta: float) -> void:
	if _quit_after_reached():
		get_tree().quit()
		return
	if _refused:
		return
	_update_stats()
	if _notice_label.visible and Time.get_ticks_msec() >= _notice_until_ms:
		_notice_label.visible = false
	elif _notice_label.visible:
		_place_notice()
	if _kit_label.visible and Time.get_ticks_msec() >= _kit_until_ms:
		_kit_label.visible = false
	if _crashed:
		return
	var running := _sim.update(delta, _reader)
	# Refus à la synchronisation (critère 59) : l'arène ouverte se ferme, le texte du pont est
	# affiché tel quel. Ce n'est pas l'écran d'erreur d'une partie commencée.
	if _sim.online_refused():
		_show_refusal(_sim.failure_message())
		return
	if not running:
		_stop_on_crash()
		return
	_sounds.advance(delta)
	# Début ou fin d'une relecture : une autre arène peut être affichée.
	if _sim.view_epoch() != _view_epoch:
		# Revanche en ligne : l'annonceur repart avec le match.
		if _sim.online_status() != "offline":
			_sounds.reset_announcer()
		_read_arena()
	var event := _sim.take_event()
	if not event.is_empty():
		_show_notice(event)
	_banner_label.text = _sim.playback_banner()
	_banner_label.visible = not _banner_label.text.is_empty()
	var eliminated := false
	# Événements de cette image, par son : plusieurs joueurs au même pas ne lancent qu'un son,
	# monté de min(3, 10 log10 n) dB (`_fire_all`).
	var counts := {}
	for slot in _sim.player_count():
		if _sim.take_dash_refused_sound(slot):
			_refusal_sounds_played += 1
			_count(counts, &"refus")
		# Touche et parade : le pont applique la même règle (une fois par événement, ADR 0011).
		if _sim.take_hit_sound(slot):
			_hit_sounds_played += 1
			_count(counts, &"touche")
		if _sim.take_parry_sound(slot):
			_parry_sounds_played += 1
			_count(counts, &"parade")
		# Mouvement : même règle, un son par saut, atterrissage ou dash réel (ADR 0011).
		if _sim.take_jump_sound(slot):
			_jump_sounds_played += 1
			_count(counts, &"saut")
		if _sim.take_landing_sound(slot):
			_landing_sounds_played += 1
			_count(counts, &"atterrissage")
		if _sim.take_dash_sound(slot):
			_dash_sounds_played += 1
			_count(counts, &"dash")
		if _sim.take_double_jump_sound(slot):
			_count(counts, &"double_saut")
		if _sim.take_wall_jump_sound(slot):
			_count(counts, &"saut_mural")
		if _sim.take_slide_sound(slot):
			_count(counts, &"glissade")
		if _sim.take_footstep_sound(slot):
			_count(counts, &"pas")
		# Un son au début du coup (Sabre et Last Stand). Sabre seulement : parade dans le vide,
		# étourdissement et choc. Le choc
		# est vu par les deux combattants : un seul son pour la paire.
		if _sim.take_attack_sound(slot):
			_count(counts, &"plongeant" if _sim.is_plunge_attack(slot) else &"coup")
		if _sim.take_parry_missed_sound(slot):
			_count(counts, &"parade_ratee")
		if _sim.take_stunned_sound(slot):
			_count(counts, &"etourdi")
		if _sim.take_clash_sound(slot):
			counts[&"choc"] = 1
		# Touche qui gagne la manche (Sabre) ou joueur éliminé (Last Stand, Hop) : le ding et
		# l'élimination partent une seule fois même si plusieurs joueurs le sont au même pas.
		if _sim.take_elimination_sound(slot):
			eliminated = true
	if eliminated:
		_elimination_sounds_played += 1
		counts[&"ding"] = 1
		counts[&"elimination"] = 1
	_fire_all(counts)
	# « K.O. ! » finit une manche de Sabre ; jusqu'à 7 fois par manche de Last Stand ou de Hop, ce
	# serait trop (H).
	if eliminated and not _sim.match_view().is_empty():
		_sounds.speak(&"ko")
	var match_sounds := _sim.take_match_sounds()
	# Le match fini a sa victoire : elle remplace le son de fin de manche, qui tombe au même pas.
	if match_sounds.get("round_end", false) and not match_sounds.get("over", false):
		_round_end_sounds_played += 1
		_fire(&"fin_de_manche", 1)
	# « Prêts ? » seulement à la première manche : aux suivantes, le K.O. occupe déjà le temps.
	if match_sounds.get("ready", false) and _sim.match_view().get("round", 1) <= 1:
		_sounds.speak(&"prets")
	if match_sounds.get("round_start", false):
		_round_start_sounds_played += 1
		_fire(&"depart", 1)
		_sounds.speak(&"partez")
	if match_sounds.get("shrink", false):
		_sounds.play(&"retrecissement")
	if match_sounds.get("sudden_death", false):
		_sounds.speak(&"mort_subite")
	if match_sounds.get("over", false):
		_sounds.play(&"victoire")
		_sounds.speak(&"victoire")
	_update_music()
	# Même image, même alpha : la caméra est placée après la mise à jour et avant le dessin, et
	# force_update_scroll() l'applique tout de suite (sinon elle serait dessinée avec une image
	# de retard). Le stickman est lu avec le même alpha dans _draw().
	_update_camera()
	# Murs du Sabre (spec 009, critère 5) : ils bougent, donc les solides sont relus à chaque
	# image, à la place que donne le pont (même alpha que les stickmen).
	_solids = _sim.solids_px()
	_sabre_hud.queue_redraw()
	_last_stand_hud.queue_redraw()
	_read_hop()
	_online_hud.queue_redraw()
	_speed_label.text = "%d px/s" % roundi(absf(_sim.player_velocity_px(0).x))
	# Éliminé à Hop : le classement en direct prend cette place, et sa vitesse ne dit plus rien.
	if not _hop.is_empty() and not _hop_hud.hud["ranking"].is_empty():
		_speed_label.text = ""
	queue_redraw()


## La simulation a paniqué (SimDisplay a déjà écrit l'erreur dans la sortie) : la boucle s'arrête
## pour de bon et le message reste à l'écran. Il n'y a plus de partie à dessiner.
func _stop_on_crash() -> void:
	_crashed = true
	# Si la panique arrive pendant une relecture, son texte ne reste pas à l'écran.
	_banner_label.visible = false
	# Jamais de message vide : sans partie ni panique (départ refusé), on le dit.
	var message := _sim.failure_message()
	if message.is_empty():
		message = "no game is running (SimDisplay.start refused its parameters)"
	_error_label.text = "La simulation s'est arrêtée sur une erreur.\n\n%s\n\nRelance le jeu." \
			% message
	_error_label.visible = true
	_read_hop()
	queue_redraw()


func _update_camera() -> void:
	# Zone de jeu en px de simulation : taille de base du projet (1920x1080) divisée par le zoom,
	# quelle que soit la fenêtre (ce qui dépasse est recouvert par les bandes).
	_camera.position = _sim.camera_center_px(_bands.zone_size() / _zoom)
	_camera.force_update_scroll()


func _input(event: InputEvent) -> void:
	# Jeu exporté : les touches de développement ne font rien (`--dev-keys` les rend).
	if Build.blocks(event):
		return
	# F11 passe toujours ; F5 aussi sous un écran de menu : c'est après un problème, écran de fin
	# ouvert, qu'un joueur écrit son replay.
	if event is InputEventKey and event.physical_keycode != KEY_F11 \
			and (_refused or (not keys_enabled and event.physical_keycode != KEY_F5)):
		return
	# F1 lu directement comme touche : pas d'action d'InputMap (section [input] de la tâche 10).
	if event is InputEventKey and event.pressed and not event.echo:
		if event.physical_keycode == KEY_F1:
			_show_box = not _show_box
		elif event.physical_keycode == KEY_F2 and not _crashed:
			# Le pont décide : F2 est ignoré pendant une relecture et refusé au Sabre (message).
			var result := _sim.switch_arena()
			if result["ok"]:
				_after_new_game()
			else:
				_show_notice(result["message"])
		elif event.physical_keycode == KEY_F4 and not _crashed:
			# Sabre local, ou retour au bac à sable : le pont décide, ici on relit et on affiche.
			var result := Launch.sabre_local(_sim)
			_show_notice(result["message"])
			if result["ok"]:
				_after_new_game()
		elif event.physical_keycode == KEY_F8 and not _crashed:
			# Last Stand local (2 à 8 joueurs, `--last-stand-players=<n>`, 8 par défaut), ou retour
			# au bac à sable : le pont décide, ici on relit et on affiche.
			var result := Launch.last_stand_local(_sim, Launch.last_stand_players())
			_show_notice(result["message"])
			if result["ok"]:
				_after_new_game()
		elif event.physical_keycode == KEY_F10 and not _crashed:
			# Hop local (`--hop=<n>` joueurs, 1 par défaut), toujours une partie neuve (spec 017).
			var result := Launch.hop_local(_sim, Launch.hop_players())
			_show_notice(result["message"])
			if result["ok"]:
				_after_new_game()
		elif event.physical_keycode == KEY_F3:
			_speed_label.visible = not _speed_label.visible
		elif event.physical_keycode == KEY_F5:
			_save_recording()
		elif event.physical_keycode == KEY_F6:
			_toggle_playback()
		elif event.physical_keycode == KEY_F7:
			_next_anim_kit()
		elif event.physical_keycode == KEY_F11:
			# Plein écran fenêtré (réglage de project.godot) ou fenêtre. L'option « plein écran »
			# des réglages suit, et s'enregistre : une seule vérité (spec 008, tâche 18).
			var settings := get_node_or_null(^"/root/Reglages")
			if settings != null:
				settings.toggle_fullscreen()
			else:
				var window := get_window()
				var full := window.mode == Window.MODE_FULLSCREEN
				window.mode = Window.MODE_WINDOWED if full else Window.MODE_FULLSCREEN


## Option « afficher les FPS » (reglages.gd) : le nombre d'images par seconde, en bas à droite.
## Affichage seulement, la simulation ne le lit pas.
func _update_stats() -> void:
	var settings := get_node_or_null(^"/root/Reglages")
	var wanted: bool = settings != null and settings.get_value(&"show_fps")
	_stats_label.visible = wanted
	if not wanted:
		return
	var now := Time.get_ticks_msec()
	if now - _stats_at_ms >= 250:
		_stats_at_ms = now
		_stats_label.text = "%d FPS" % roundi(Engine.get_frames_per_second())


## F5 : le pont écrit la partie en cours, depuis son début, dans le dossier des replays (toute la
## logique est dans sb_godot) ; ici on ne fait qu'afficher son message.
func _save_recording() -> void:
	_last_save = _sim.save_recording(replay_dir)
	var appdata := OS.get_environment("APPDATA")
	var message := without_user(_last_save["message"], _last_save["path"], appdata, "\nFichier : ")
	# Groupe en ligne : le relevé des compteurs s'écrit au même moment, à côté du replay (rien
	# hors groupe). Une erreur d'écriture s'affiche et la partie continue.
	var report := _sim.write_report(_last_save["path"])
	if not report["message"].is_empty():
		message += "\n" + without_user(report["message"], report["path"], appdata, "\\")
	_show_notice(message)
	print(message)


## F6 : le pont rejoue le dernier replay du dossier (choix du fichier, relecture, fin : tout est
## dans sb_godot), ou arrête la relecture en cours. Ici on affiche seulement son message.
func _toggle_playback() -> void:
	if _crashed:
		_show_notice("Rien ne repart : la simulation est arrêtée, relance le jeu.")
		return
	_last_playback = _sim.toggle_playback(replay_dir)
	_show_notice(_last_playback["message"])
	print(_last_playback["message"])
	# Le cadre de l'arène de la relecture (ou de la partie neuve) est relu tout de suite.
	if _sim.view_epoch() != _view_epoch:
		_read_arena()
		_update_camera()
	_banner_label.text = _sim.playback_banner()
	_banner_label.visible = not _banner_label.text.is_empty()


## Hides the passing message at once (the result screen: it lies over the floor).
func hide_notice() -> void:
	_notice_label.visible = false


## Hides the speed measure (F3) at once: it has no place on an end screen.
func hide_dev_measure() -> void:
	_speed_label.visible = false


## `message` sans le nom d'utilisateur Windows : si `path` est sous `appdata`, il y devient son
## dossier écrit avec %APPDATA% (collable dans l'Explorateur), puis `before_name` et son nom.
## Sinon le message reste tel quel, chemin complet compris.
static func without_user(message: String, path: String, appdata: String,
		before_name: String) -> String:
	var file := path.replace("\\", "/")
	var base := appdata.replace("\\", "/").trim_suffix("/")
	if base.is_empty() or not file.to_lower().begins_with(base.to_lower() + "/"):
		return message
	var folder := ("%APPDATA%" + file.get_base_dir().substr(base.length())).replace("/", "\\")
	return message.replace(path, folder + before_name + file.get_file())


func _show_notice(text: String) -> void:
	_notice_label.text = text
	_place_notice()
	_notice_label.visible = true
	_notice_until_ms = Time.get_ticks_msec() + NOTICE_MS


## De combien la place basse descend dans une fenêtre de hauteur logique `view_height` : comme le
## terrain. Rien en 16:9 ni en écran large, dont la hauteur logique est 1080.
static func notice_shift(view_height: float) -> float:
	return (view_height - 1080.0) / 2.0


## La phrase est en bas de l'écran si rien d'autre n'y est, sinon au-dessus de ce que montre l'écran
## de menu. Si elle y couvrirait le classement (sous la plateforme du Toit), elle passe à sa gauche,
## sur plus de lignes. Relu tant qu'elle est affichée : un menu s'ouvre, la manche finit, la fenêtre
## change.
func _place_notice() -> void:
	var view := get_viewport_rect().size
	_set_notice_width(NOTICE_WIDTH)
	var height := _notice_label.get_minimum_size().y
	var top := minf(NOTICE_OVER_SCREEN_Y, NOTICE_OVER_SCREEN_END - height)
	if keys_enabled or low_place_free:
		top = notice_shift(view.y) + minf(NOTICE_Y, NOTICE_BOTTOM - height)
	var ranking := LastStandHud.low_ranking(_sim, view)
	if ranking.intersects(Rect2(NOTICE_X, top, NOTICE_WIDTH, height)):
		_set_notice_width(ranking.position.x - NOTICE_GAP - NOTICE_X)
		top = ranking.position.y - LastStandHud.RANK_UNDER + NOTICE_GAP
	_notice_label.position.y = top


func _set_notice_width(width: float) -> void:
	_notice_label.custom_minimum_size.x = width
	_notice_label.size = Vector2(width, 0.0)


## Le nom du kit d'animation, un instant, au-dessus du texte d'information.
func _show_kit(text: String) -> void:
	_kit_label.text = text
	_kit_label.visible = true
	_kit_until_ms = Time.get_ticks_msec() + KIT_NOTICE_MS


func _draw() -> void:
	if _refused:
		return
	draw_rect(_frame, BACKGROUND)
	# Last Stand : sols et bandes annoncées, relues dans la vue à chaque image. Le cadre est
	# fixe, donc sans repères de défilement.
	var last_stand := _sim.last_stand_platform()
	if last_stand.is_empty() and _hop.is_empty():
		var x := _frame.position.x + GRID_STEP_PX
		while x < _frame.end.x:
			draw_line(Vector2(x, _frame.position.y), Vector2(x, _frame.end.y), GRID, 2.0 / _zoom)
			x += GRID_STEP_PX
	for solid in _solids:
		draw_rect(solid, SOLID)
	if not last_stand.is_empty():
		# La plateforme, puis les sols au-dessus d'elle (spec 016).
		for floor_rect: Rect2 in last_stand["floors"]:
			draw_rect(floor_rect, SOLID)
		# Par-dessus les sols : le rouge-orangé à 30 % ne sert qu'à cette annonce.
		for band: Rect2 in last_stand["bands"]:
			draw_rect(band, last_stand["band_color"])
	_drawn_pose.resize(_sim.player_count())
	if not _hop.is_empty():
		# Hop : le sol et la moitié arrière des lasers ici ; les joueurs et la moitié avant sur les
		# calques au-dessus.
		HopDraw.draw_back(self, _hop, _hop_disc)
		return
	for slot in _sim.player_count():
		_draw_player(self, slot, last_stand.is_empty())


## Les autres joueurs de Hop. L'opacité est celle du groupe (`_read_hop`).
func _draw_hop_others(canvas: CanvasItem) -> void:
	for slot in _sim.player_count():
		if _sim.player_alpha(slot) < 1.0:
			_draw_player(canvas, slot, false)


func _draw_hop_front(canvas: CanvasItem) -> void:
	for slot in _sim.player_count():
		if _sim.player_alpha(slot) >= 1.0:
			_draw_player(canvas, slot, false)
	HopDraw.draw_front(canvas, _hop)


## Un joueur, ou son éclatement s'il est éliminé. `dash_bar` : ce jeu a un dash, donc un trait de
## recharge (ni au Last Stand, ni à Hop).
func _draw_player(canvas: CanvasItem, slot: int, dash_bar: bool) -> void:
	# Un éliminé du Last Stand ou de Hop n'est plus dessiné : il éclate en traits.
	if not _sim.player_drawn(slot):
		StickmanDraw.draw_burst(canvas, _sim.player_burst(slot), _sim.slot_color(slot))
		_drawn_pose[slot] = -1
		return
	# Pose et taille de boîte du dernier pas, position interpolée (critère 38) : tout est lu
	# dans le pont, rien n'est décidé ici.
	_drawn_pose[slot] = _sim.player_pose(slot)
	var skeleton := _sim.player_skeleton(slot)
	# Flash blanc d'une image sur le joueur touché : tout le corps, lame comprise.
	var hit := _sim.player_hit_flash(slot)
	# Invincibilité (critère 17) : seule l'opacité change, jamais la teinte. Le flash blanc
	# du pas de la touche passe avant (pleine opacité).
	var alpha := 1.0 if hit else _sim.player_blink_alpha(slot)
	var body_color: Color = HIT_FLASH if hit else _sim.slot_color(slot)
	var far_color: Color = HIT_FLASH if hit else _sim.slot_far_color(slot)
	var blade_color: Color = HIT_FLASH if hit else BLADE
	body_color.a *= alpha
	far_color.a *= alpha
	blade_color.a *= alpha
	StickmanDraw.draw_skeleton(canvas, skeleton, body_color, far_color)
	StickmanDraw.draw_blade(canvas, skeleton, blade_color)
	StickmanDraw.draw_fist(canvas, skeleton, body_color)
	StickmanDraw.draw_wall_dust(canvas, _sim.player_wall_dust(slot))
	StickmanDraw.draw_touch_bar(canvas, _sim.player_touch_bar(slot), _sim.slot_color(slot),
			TOUCH_LOST)
	var flashing := _sim.player_dash_flash_gray(slot)
	if dash_bar:
		StickmanDraw.draw_recharge_bar(canvas, _sim.player_recharge_bar_px(slot),
				_sim.player_recharge_fill(slot), SimDisplay.stroke_px(), _bar_color(slot, flashing),
				FLASH_GRAY_EMPTY if flashing else _sim.slot_far_color(slot))
	if _show_box:
		canvas.draw_rect(_sim.player_box_px(slot), BODY_BOX, false, 2.0 / _zoom)


## Couleur du trait de recharge du dash (critère 37) : celle du joueur, ou le gris du clignotement
## d'un dash refusé (cas limites « Dash »).
func _bar_color(slot: int, flashing: bool) -> Color:
	return FLASH_GRAY if flashing else _sim.slot_color(slot)


## Le fichier son importé s'il existe, sinon le son de secours produit par le code.
func _sound_or(path: String, fallback: AudioStream) -> AudioStream:
	if ResourceLoader.exists(path):
		return load(path)
	return fallback


## Un seul flux qui tire une des variantes à chaque lecture, avec une hauteur au hasard de +-5 %.
## Les fichiers absents sont laissés de côté ; sans aucun, le flux est vide et rien ne joue.
func _randomized(paths: Array) -> AudioStreamRandomizer:
	var stream := AudioStreamRandomizer.new()
	stream.random_pitch = MOVEMENT_PITCH
	for path in paths:
		if ResourceLoader.exists(path):
			stream.add_stream(-1, load(path))
	return stream


## Bus et polyphonie des lecteurs de ce script (spec 012, critères 4 et 6) : tous sur le bus
## Effets ; au moins 4 sons à la fois sur la touche et la parade, 8 sur le mouvement. Aucun ne
## dépend du temps du moteur : ni pause, ni hauteur changée.
func _route_players() -> void:
	_owned = {&"refus": _sound_player, &"touche": _hit_player, &"parade": _parry_player,
			&"saut": _jump_player, &"atterrissage": _landing_player, &"dash": _dash_player,
			&"ding": _ding_player, &"elimination": _elimination_player,
			&"fin_de_manche": _round_end_player, &"depart": _round_start_player}
	for player: AudioStreamPlayer in [_sound_player, _hit_player, _parry_player, _jump_player,
			_landing_player, _dash_player, _ding_player, _elimination_player, _round_end_player,
			_round_start_player]:
		player.bus = BUS_EFFECTS
		player.process_mode = Node.PROCESS_MODE_ALWAYS
		player.max_polyphony = COMBAT_POLYPHONY
	for player: AudioStreamPlayer in [_sound_player, _jump_player, _landing_player, _dash_player]:
		player.max_polyphony = MOVEMENT_POLYPHONY


## L'autoload Musique, ou null s'il n'existe pas (un script de test qui ne le charge pas).
func _music() -> Node:
	return get_node_or_null(^"/root/Musique")


## Donne la vue du match à la musique : tension dans les 10 dernières secondes ou en mort subite.
## Sans manche (bac à sable), la piste de combat reste.
func _update_music() -> void:
	var music := _music()
	if music == null:
		return
	var m := _sim.match_view()
	if not m.is_empty():
		music.match_update(m["round_steps_left"], m["sudden_death"], m["phase"])


func _count(counts: Dictionary, key: StringName) -> void:
	counts[key] = counts.get(key, 0) + 1


## Lance chaque son de `counts` (nom -> nombre d'événements de l'image) : un seul lancement par
## son, quel que soit le nombre de joueurs (8 sauts au même pas), monté de min(3, 10 log10 n) dB.
func _fire_all(counts: Dictionary) -> void:
	for key in counts:
		_fire(key, counts[key])


func _fire(key: StringName, count: int) -> void:
	if _owned.has(key):
		var player: AudioStreamPlayer = _owned[key]
		var boost := GameSounds.burst_boost_db(count)
		launches[key] = launches.get(key, 0) + 1
		last_boost_db[key] = boost
		player.volume_db = boost
		player.play()
	else:
		_sounds.play(key, count)
