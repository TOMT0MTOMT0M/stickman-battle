extends Node2D
## Flow (parkour chrono) en solo : dessine le parcours, le stickman et le HUD, et transmet les
## entrées à FlowDisplay. Aucune règle ici : le compte à rebours, la mort, la relance et le temps
## viennent de la simulation. Lancé par `--flow`, par F9 ou par le menu (SOLO).

## Posé par MenuRoot quand la partie vient du menu : F9 rend alors la main au menu.
signal closed

const Main := preload("res://main.gd")
const StickmanDraw := preload("res://stickman_draw.gd")
const GameSounds := preload("res://game_sounds.gd")
const RefusalSound := preload("res://refusal_sound.gd")
const ParkourHud := preload("res://parkour_hud.gd")
const SplitsHud := preload("res://parkour_splits_hud.gd")
const FlowGhost := preload("res://flow_ghost.gd")
const FlowColors := preload("res://flow_colors.gd")
const Touches := preload("res://touches.gd")
const NomTouche := preload("res://nom_touche.gd")
const Build := preload("res://build.gd")
const InputSource := preload("res://menus/input_source.gd")
const FINISH_WIDTH := 8.0
## Le fond déborde du parcours d'autant (px de simulation) : jamais celui des menus autour.
const BACKGROUND_MARGIN := 4000.0

## Dossier du record local. Un test y met un dossier à part AVANT d'instancier la scène : aucun
## test n'écrit dans celui du joueur.
static var records_dir := ProjectSettings.globalize_path("user://records")

var sim := FlowDisplay.new()
## Vrai quand MenuRoot a instancié la scène.
var adopted := false
## Le parcours choisi à l'écran Solo ; 0 : celui des tests (`--flow`, F9).
var course := 0
## Le dernier appareil utilisé est le clavier ou la souris : le rappel de Recommencer ne nomme
## que sa touche. MenuRoot la pose avec ce qu'il a vu dans les menus.
var keys_last := true
## Faux tant qu'un écran de menu est ouvert par-dessus (MenuRoot).
var keys_enabled := true
var _zoom: float = SimDisplay.display_zoom()
var _frame := Rect2()
var _solids: Array[Rect2] = []
var _teeth: Array[PackedVector2Array] = []
var _finish := PackedVector2Array()
var _crashed := false
var _sounds := GameSounds.new()
## Lecteurs des sons de mouvement de main.gd, par nom ; les autres sont dans game_sounds.gd.
var _players := {}
## Sons demandés depuis le début, par nom (lu par les tests).
var launches := {}
var _hud: Node2D
var _splits_hud: Node2D
## Entre le décor, dessiné par ce nœud, et le joueur.
var _ghost := FlowGhost.new()
var _runner := Node2D.new()
## Option « afficher les FPS », comme dans main.gd.
var _stats_label := Label.new()
var _stats_at_ms := -1000
var _pushed_bindings: Array = []
var _trigger_down := {}
## Même règle qu'InputReader : hors focus, Recommencer n'est pas lu (Godot lit encore la manette).
var _focused := true
## La manette utilisée en dernier : son nom dit Xbox ou PlayStation, comme à la page Touches.
var _pad := 0
## Le nom d'une manette (un test met le sien).
var joy_name: Callable = func(device: int) -> String: return Input.get_joy_name(device)

@onready var _camera: Camera2D = $Camera
@onready var _bands: Node2D = $BandsLayer/Bands
@onready var _reader: Node = $InputReader
@onready var _error_label: Label = $ErrorLayer/ErrorLabel


func _ready() -> void:
	if not sim.start(course if course != 0 else FlowDisplay.test_course(), records_dir):
		push_error("FlowDisplay.start refused the course")
	_frame = sim.frame_px()
	_solids = sim.solids_px()
	_teeth = sim.spike_teeth_px()
	_finish = sim.finish_line_px()
	_camera.zoom = Vector2(_zoom, _zoom)
	_bands.color = FlowColors.BACKGROUND
	_ghost.setup(FlowDisplay.ghost_opacity(), SimDisplay.slot_color(0), SimDisplay.slot_far_color(0))
	add_child(_ghost)
	_runner.name = &"Runner"
	_runner.draw.connect(_draw_runner)
	add_child(_runner)
	_add_player(&"saut", Main.JUMP_SOUNDS, null)
	_add_player(&"atterrissage", Main.LANDING_SOUNDS, null)
	_add_player(&"dash", Main.DASH_SOUNDS, null)
	_add_player(&"refus", [Main.DASH_REFUSED_SOUND], RefusalSound.make())
	add_child(_sounds)
	var layer := CanvasLayer.new()
	layer.layer = 15
	add_child(layer)
	_hud = ParkourHud.new()
	_hud.sim = sim
	layer.add_child(_hud)
	_splits_hud = SplitsHud.new()
	layer.add_child(_splits_hud)
	_stats_label.visible = false
	_stats_label.position = Vector2(32, 1022)
	_stats_label.custom_minimum_size = Vector2(1856, 0)
	_stats_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_stats_label.add_theme_font_size_override("font_size", 26)
	_stats_label.add_theme_color_override("font_color", Main.BODY_BOX)
	layer.add_child(_stats_label)
	# Lancé en arrière-plan, le jeu ne reçoit pas de perte de focus : on lit l'état réel.
	_focused = get_window().has_focus()
	var pads := Input.get_connected_joypads()
	if not pads.is_empty():
		_pad = pads[0]
	_push_controls()
	var settings := get_node_or_null(^"/root/Reglages")
	if settings != null:
		settings.changed.connect(func(_key): _push_controls())
	var music := get_node_or_null(^"/root/Musique")
	if music != null and not adopted:
		music.play_track(&"combat")
	_update_camera()


## Un lecteur sur le bus des effets : une variante au hasard, ou le son de secours.
func _add_player(name: StringName, paths: Array, fallback: AudioStream) -> void:
	var stream := AudioStreamRandomizer.new()
	stream.random_pitch = Main.MOVEMENT_PITCH
	for path in paths:
		if ResourceLoader.exists(path):
			stream.add_stream(-1, load(path))
	var player := AudioStreamPlayer.new()
	player.stream = stream if stream.streams_count > 0 else fallback
	player.bus = Main.BUS_EFFECTS
	player.max_polyphony = Main.MOVEMENT_POLYPHONY
	add_child(player)
	_players[name] = player


## Les touches des réglages pour le lecteur, et le nom de Recommencer pour le HUD.
func _push_controls() -> void:
	var keyboard := _bindings("keyboard")
	var gamepad := _bindings("gamepad")
	var settings := get_node_or_null(^"/root/Reglages")
	_write_reminder()
	if settings == null:
		return
	gamepad["move"] = settings.move()
	if [keyboard, gamepad] != _pushed_bindings and _reader.set_bindings(keyboard, gamepad):
		_pushed_bindings = [keyboard, gamepad]
	_reader.set_dead_zone(settings.dead_zone())


## Les touches de l'aide, du dernier appareil utilisé : on ne mélange pas clavier et manette (guide
## de style). Sans MenuRoot (`--flow`), il n'y a pas de menu à ouvrir.
func _write_reminder() -> void:
	var playstation := NomTouche.is_playstation(joy_name.call(_pad))
	var bindings := _bindings("keyboard" if keys_last else "gamepad")
	_hud.gamepad = not keys_last
	_hud.restart_key = NomTouche.name_of(bindings[&"restart"], playstation)
	_hud.menu_key = NomTouche.name_of(bindings[&"pause"], playstation) if adopted else ""


## Retient l'appareil d'un vrai geste, selon la règle des menus (un stick qui bruite et une gâchette
## au repos à -1 ne comptent pas).
func _follow_device(event: InputEvent) -> void:
	var keys := keys_last
	var pad := _pad
	match InputSource.device_of(event):
		InputSource.KEYBOARD_MOUSE:
			keys = true
		InputSource.GAMEPAD:
			keys = false
			pad = event.device
	if keys != keys_last or pad != _pad:
		keys_last = keys
		_pad = pad
		_write_reminder()


func _notification(what: int) -> void:
	match what:
		NOTIFICATION_APPLICATION_FOCUS_OUT, NOTIFICATION_WM_WINDOW_FOCUS_OUT:
			_focused = false
		NOTIFICATION_APPLICATION_FOCUS_IN, NOTIFICATION_WM_WINDOW_FOCUS_IN:
			_focused = true


func _bindings(device: String) -> Dictionary:
	var settings := get_node_or_null(^"/root/Reglages")
	return Touches.defaults(device) if settings == null else settings.bindings(device)


func _restart_binding(device: String) -> String:
	return _bindings(device)[&"restart"]


func _input(event: InputEvent) -> void:
	_follow_device(event)
	if event is InputEventKey and event.pressed and not event.echo:
		if event.physical_keycode == KEY_F11:
			var settings := get_node_or_null(^"/root/Reglages")
			if settings != null:
				settings.toggle_fullscreen()
			return
		# Après une panique, plus aucune partie dans ce processus (spec 008, critère 32).
		# F9 est une touche de développement : rien dans le jeu exporté.
		if event.physical_keycode == KEY_F9 and not Build.blocks(event) and keys_enabled \
				and not _crashed:
			if adopted:
				closed.emit()
			else:
				get_tree().change_scene_to_file.call_deferred("res://main.tscn")
			return
	# Lu même menu ouvert : il suit les gâchettes.
	# La pression est toujours évaluée d'abord : elle suit l'état des gâchettes.
	if _is_restart_press(event) and keys_enabled and _focused and not _crashed:
		sim.request_restart()


## Un nouvel appui sur la touche ou le bouton de Recommencer. Recommencer n'est pas une touche de
## jeu : il ne passe pas par le lecteur d'entrées (ADR 0020).
func _is_restart_press(event: InputEvent) -> bool:
	var keyboard := Touches.parse(_restart_binding("keyboard"))
	var gamepad := Touches.parse(_restart_binding("gamepad"))
	if event is InputEventKey:
		return event.pressed and not event.echo and keyboard.get("type") == "key" \
				and event.physical_keycode == keyboard["code"]
	if event is InputEventMouseButton:
		return event.pressed and keyboard.get("type") == "mouse" and event.button_index == keyboard["code"]
	if event is InputEventJoypadButton:
		return event.pressed and gamepad.get("type") == "button" and event.button_index == gamepad["code"]
	if event is InputEventJoypadMotion and event.axis in Touches.TRIGGER_AXES:
		# Le franchissement de 0,5, une seule fois, comme dans le pont.
		var id := [event.device, event.axis]
		var pulled: bool = event.axis_value > 0.5
		var crossed: bool = pulled and not _trigger_down.has(id)
		if pulled:
			_trigger_down[id] = true
		else:
			_trigger_down.erase(id)
		return crossed and gamepad.get("type") == "axis" and event.axis == gamepad["code"]
	return false


func _process(delta: float) -> void:
	if _crashed:
		return
	if not sim.update(delta, _reader):
		_crashed = true
		_error_label.text = tr(&"FLOW_CRASHED") % sim.failure_message()
		_error_label.visible = true
		return
	_sounds.advance(delta)
	for sound in sim.take_sounds():
		var key := StringName(sound)
		launches[key] = launches.get(key, 0) + 1
		if _players.has(key):
			_players[key].play()
		else:
			_sounds.play(key, 1)
	_update_camera()
	_update_stats()
	_hud.update()
	_splits_hud.values = sim.splits_hud()
	_splits_hud.queue_redraw()
	_ghost.show_skeleton(sim.ghost_skeleton())
	_runner.queue_redraw()
	queue_redraw()


## Les images par seconde, si l'option est active (même règle que main.gd).
func _update_stats() -> void:
	var settings := get_node_or_null(^"/root/Reglages")
	_stats_label.visible = settings != null and settings.get_value(&"show_fps")
	var now := Time.get_ticks_msec()
	if _stats_label.visible and now - _stats_at_ms >= 250:
		_stats_at_ms = now
		_stats_label.text = "%d FPS" % roundi(Engine.get_frames_per_second())


func _update_camera() -> void:
	_camera.position = sim.camera_center_px(_bands.zone_size() / _zoom)
	_camera.force_update_scroll()


## Pour les tests : retire tous les flux (voir main.gd).
func silence() -> void:
	for player: AudioStreamPlayer in _players.values():
		player.stream = null
	_sounds.silence()


func _draw() -> void:
	draw_rect(_frame.grow(BACKGROUND_MARGIN), FlowColors.BACKGROUND)
	# Repères du fond dans les deux sens : la caméra suit aussi en hauteur.
	var x := _frame.position.x + Main.GRID_STEP_PX
	while x < _frame.end.x:
		draw_line(Vector2(x, _frame.position.y), Vector2(x, _frame.end.y), Main.GRID, 2.0 / _zoom)
		x += Main.GRID_STEP_PX
	var y := _frame.position.y + Main.GRID_STEP_PX
	while y < _frame.end.y:
		draw_line(Vector2(_frame.position.x, y), Vector2(_frame.end.x, y), Main.GRID, 2.0 / _zoom)
		y += Main.GRID_STEP_PX
	if _finish.size() == 2:
		# La ligne peut monter au-dessus du cadre (limites de mort) : la caméra la coupe.
		draw_line(_finish[0], _finish[1], FlowDisplay.finish_color(), FINISH_WIDTH)
	for solid in _solids:
		draw_rect(solid, Main.SOLID)
	for tooth in _teeth:
		draw_colored_polygon(tooth, FlowDisplay.spike_color())


## Le joueur, au-dessus de son fantôme.
func _draw_runner() -> void:
	var color := SimDisplay.slot_color(0)
	# Mort dans les piques : il éclate en traits au lieu d'être dessiné.
	if sim.player_spiked():
		StickmanDraw.draw_burst(_runner, sim.player_burst(), color)
		return
	StickmanDraw.draw_skeleton(_runner, sim.player_skeleton(), color, SimDisplay.slot_far_color(0))
	StickmanDraw.draw_wall_dust(_runner, sim.player_wall_dust())
	var flashing := sim.player_dash_flash_gray()
	StickmanDraw.draw_recharge_bar(_runner, sim.player_recharge_bar_px(), sim.player_recharge_fill(),
			SimDisplay.stroke_px(), Main.FLASH_GRAY if flashing else color,
			Main.FLASH_GRAY_EMPTY if flashing else SimDisplay.slot_far_color(0))
