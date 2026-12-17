extends Node2D
## Affiche l'arène et la boîte des joueurs. Godot ne décide rien : tout vient du pont (SimDisplay),
## en px de simulation. La caméra applique le zoom ; les bandes viennent du mode d'étirement
## `canvas_items` + `keep` (project.godot), sur le fond noir de la fenêtre.

const BACKGROUND := Color("#1E2230")
const SOLID := Color("#F2F2F2")
## Boîte de debug : gris d'interface, ni danger, ni objectif, ni couleur de joueur.
const BODY_BOX := Color("#8A90A0")
## Repère provisoire des pieds (cyan J1, ADR 0005) en attendant le squelette (tâche 9).
const FEET_MARK := Color("#22D3EE")

var _sim := SimDisplay.new()
var _zoom: float = SimDisplay.display_zoom()
var _show_box := false
## Lus une seule fois au lancement (ADR 0006, section 4), puis seulement dessinés.
var _frame := Rect2()
var _solids: Array[Rect2] = []

@onready var _camera: Camera2D = $Camera


func _ready() -> void:
	# Arène factice aux dimensions maximales, un joueur. Provisoire jusqu'à la tâche 11.
	if not _sim.start(1, 1, 0):
		push_error("SimDisplay.start refused its parameters")
		return
	_frame = _sim.frame_px()
	_solids = _sim.solids_px()
	_camera.zoom = Vector2(_zoom, _zoom)
	_camera.position = _frame.get_center()
	_show_box = "--box" in OS.get_cmdline_user_args()


func _process(delta: float) -> void:
	_sim.update(delta)
	queue_redraw()


func _input(event: InputEvent) -> void:
	# F1 lu directement comme touche : pas d'action d'InputMap (section [input] de la tâche 10).
	if event is InputEventKey and event.pressed and not event.echo \
			and event.physical_keycode == KEY_F1:
		_show_box = not _show_box


func _draw() -> void:
	draw_rect(_frame, BACKGROUND)
	for solid in _solids:
		draw_rect(solid, SOLID)
	for slot in _sim.player_count():
		draw_circle(_sim.player_feet_px(slot), 5.0 / _zoom, FEET_MARK)
		if _show_box:
			draw_rect(_sim.player_box_px(slot), BODY_BOX, false, 2.0 / _zoom)
