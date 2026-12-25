extends "res://menus/menu_dev_screen.gd"
## The options screen (spec 008, task 18): the list of the rubriques. Sound, Image and Controls
## open their page, Reset puts the sound and image settings back to their default value (not the
## keys: ADR 0020). Opened from the main menu and from
## the in-game menu (spec 008, answer 57).

@onready var _sound: Button = $List/Sound
@onready var _image: Button = $List/Image
@onready var _controls: Button = $List/Controls
@onready var _reset: Button = $List/Reset


func _ready() -> void:
	super()
	_veil_over_game(MenuTheme.VEIL_DENSE)
	_sound.pressed.connect(func(): menu.push(&"options_sound"))
	_image.pressed.connect(func(): menu.push(&"options_image"))
	_controls.pressed.connect(func(): menu.push(&"options_controls"))
	_reset.pressed.connect(_reset_all)


## A message of the previous language goes away when the language changes.
func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_show_message("")


func initial_focus() -> Control:
	return _sound


func help_actions() -> Array:
	return [&"choose", &"confirm", &"back"]


func _reset_all() -> void:
	var settings := get_node_or_null(^"/root/Reglages")
	if settings != null:
		settings.reset_all()
	# Same sound as a confirmed change; the message line says what happened.
	_show_message(tr(&"OPT_RESET_DONE"))
