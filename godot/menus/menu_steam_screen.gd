extends "res://menus/menu_dev_screen.gd"
## Base of the two PROVISIONAL Steam screens (duel and group). Nodes the scene must have, under
## Form: Launch, ShowId (Button), OwnId (Label), Back (Button).
##
## The own Steam identifier comes from the bridge only (`steam_id` of a launch result: asking for
## it initialises Steam), so only a press on ShowId or on Launch with the list empty can show it;
## nothing here calls Steam when the screen opens. Once the bridge has given it, ShowId copies it
## to the clipboard. Without the `steam` feature the bridge refuses with its own text and no
## identifier is ever shown: it is never invented.

## The own identifier the bridge gave, "" until it did.
var steam_id := ""

@onready var _launch_button: Button = $Form/Launch
@onready var _show_id: Button = $Form/ShowId
@onready var _own_id: Label = $Form/OwnId
@onready var _back_button: Button = $Form/Back


func _ready() -> void:
	super()
	for button in [_launch_button, _show_id]:
		button.add_to_group(Launch.GROUP)
	_launch_button.pressed.connect(func(): _try_launch(_launch_attempt, _launch_button))
	_show_id.pressed.connect(_on_show_id)
	_back_button.pressed.connect(func(): menu.pop())
	_own_id.add_theme_font_size_override("font_size", SIZE_CAPTION)


## The launch function of the mode, with the fields as they are (set by the screen).
func _launch_attempt(_sim: SimDisplay) -> Dictionary:
	return {}


## The same function with every field empty: the bridge then gives the own identifier only.
func _id_attempt(_sim: SimDisplay) -> Dictionary:
	return {}


func _on_show_id() -> void:
	if not steam_id.is_empty():
		_show_message(tr(&"STEAM_COPIED") if copy_to_clipboard(steam_id) else "")
		return
	# Not a launch: the result is the identifier alone (or a refusal), and no game starts.
	_try_launch(_id_attempt, _show_id)


func _after_attempt(result: Dictionary) -> void:
	var id := str(result.get("steam_id", ""))
	if id.is_empty():
		return
	steam_id = id
	_write_id()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_write_id()


## The two texts written by code once the bridge gave the identifier.
func _write_id() -> void:
	if steam_id.is_empty():
		return
	MenuText.show_raw(_own_id, tr(&"STEAM_OWN_ID") % steam_id)
	_show_id.text = tr(&"STEAM_COPY_ID")
