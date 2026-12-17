extends Node2D
## Affiche l'arène et la boîte des joueurs. Godot ne décide rien : tout vient du pont (SimDisplay),
## en px de simulation. La caméra applique le zoom et suit le joueur 0 à l'horizontale (calcul dans
## le pont, `camera_center_px`). Les bandes autour de la zone de jeu sont dessinées par bands.gd
## (étirement `canvas_items` + `expand`, project.godot) : voir ce fichier pour la raison.

## Fond de l'arène ET des bandes (critère 30). `default_clear_color` de project.godot (fenêtre
## avant le premier dessin) doit rester égal ; display_smoke.gd le vérifie.
const BACKGROUND := Color("#1E2230")
const SOLID := Color("#F2F2F2")
## Boîte de debug : gris d'interface, ni danger, ni objectif, ni couleur de joueur.
const BODY_BOX := Color("#8A90A0")
## Repère provisoire des pieds (cyan J1, ADR 0005) en attendant le squelette (tâche 9).
const FEET_MARK := Color("#22D3EE")

var _sim := SimDisplay.new()
var _zoom: float = SimDisplay.display_zoom()
var _show_box := false
## 0 = arène de test, 1 = piste de test (SimDisplay.start). F2 passe de l'une à l'autre.
var _arena := 0
## Lus une seule fois au lancement (ADR 0006, section 4), puis seulement dessinés.
var _frame := Rect2()
var _solids: Array[Rect2] = []

@onready var _camera: Camera2D = $Camera
@onready var _bands: Node2D = $BandsLayer/Bands


func _ready() -> void:
	# Arène factice aux dimensions maximales, un joueur. Provisoire jusqu'à la tâche 11.
	_camera.zoom = Vector2(_zoom, _zoom)
	_bands.color = BACKGROUND
	_start_game(0)
	_show_box = "--box" in OS.get_cmdline_user_args()
	if "--track" in OS.get_cmdline_user_args():
		_start_game(1)


## Nouvelle partie sur `arena`. Cadre et solides ne sont relus qu'ici (ADR 0006, section 4).
func _start_game(arena: int) -> void:
	if not _sim.start(1, 1, arena):
		push_error("SimDisplay.start refused its parameters")
		return
	_arena = arena
	_frame = _sim.frame_px()
	_solids = _sim.solids_px()
	_update_camera()


func _process(delta: float) -> void:
	_sim.update(delta)
	# Même image, même alpha : la caméra est placée après la mise à jour et avant le dessin, et
	# force_update_scroll() l'applique tout de suite (sinon elle serait dessinée avec une image
	# de retard). Le stickman est lu avec le même alpha dans _draw().
	_update_camera()
	queue_redraw()


func _update_camera() -> void:
	# Zone de jeu en px de simulation : taille de base du projet (1920x1080) divisée par le zoom,
	# quelle que soit la fenêtre (ce qui dépasse est recouvert par les bandes).
	_camera.position = _sim.camera_center_px(_bands.zone_size() / _zoom)
	_camera.force_update_scroll()


func _input(event: InputEvent) -> void:
	# F1 lu directement comme touche : pas d'action d'InputMap (section [input] de la tâche 10).
	if event is InputEventKey and event.pressed and not event.echo:
		if event.physical_keycode == KEY_F1:
			_show_box = not _show_box
		elif event.physical_keycode == KEY_F2:
			_start_game(1 - _arena)


func _draw() -> void:
	draw_rect(_frame, BACKGROUND)
	for solid in _solids:
		draw_rect(solid, SOLID)
	for slot in _sim.player_count():
		draw_circle(_sim.player_feet_px(slot), 5.0 / _zoom, FEET_MARK)
		if _show_box:
			draw_rect(_sim.player_box_px(slot), BODY_BOX, false, 2.0 / _zoom)
