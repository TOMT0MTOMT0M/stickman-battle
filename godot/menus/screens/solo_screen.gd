extends "res://menus/menu_dev_screen.gd"
## PROVISIONAL Solo screen (spec 008, criterion 43, without the three record tables of the GDD):
## Flow, the course to run, the two trainings, each with its arena (spec 016, criterion 19), back.
## The course and the arenas are settings of the game above them, not games: menu_setting_row.gd.
## The lists come from the bridge. The choice of an arena is kept by `Reglages`, one per game: it is
## there again after a game, a rematch and the next start of the program.

const MenuSettingRow := preload("res://menus/menu_setting_row.gd")
const ArenaText := preload("res://menus/arena_text.gd")
## Numbers of `SimDisplay.game_id`.
const SABRE := 1
const LAST_STAND := 2

var _courses := FlowDisplay.playable_courses()
## What each game offers, and what is chosen: by number of game.
var _arenas := {SABRE: Launch.local_arenas(SABRE), LAST_STAND: Launch.local_arenas(LAST_STAND)}
var _chosen := {SABRE: Launch.FLAT_ARENA, LAST_STAND: Launch.FLAT_ARENA}

@onready var _flow: Button = $List/Flow
@onready var _course: MenuSettingRow = $List/Course
@onready var _trainings := {SABRE: $List/Sabre, LAST_STAND: $List/LastStand}
@onready var _arena_rows := {SABRE: $List/SabreArena, LAST_STAND: $List/LastStandArena}


## `courses`, `arenas` (by number of game): other lists than the ones of the bridge (tests and
## captures of a longer list).
func setup(params: Dictionary) -> void:
	_courses = params.get("courses", _courses)
	_arenas.merge(params.get("arenas", {}), true)


func _ready() -> void:
	super()
	if menu.flow_course not in _courses:
		menu.flow_course = _courses[0]
	_flow.add_to_group(Launch.GROUP)
	_flow.pressed.connect(func(): menu.launch_flow(menu.flow_course))
	_course.set_choice_count(_courses.size())
	_course.stepped.connect(_step)
	_course.pressed.connect(_step.bind(1))
	for game: int in _arenas:
		_setup_training(game)
	$List/Back.pressed.connect(func(): menu.pop())
	for entry: Control in $List.get_children():
		entry.focus_entered.connect(_refresh_help)
	_show_course()


func _setup_training(game: int) -> void:
	var button: Button = _trainings[game]
	button.add_to_group(Launch.GROUP)
	# The number of players is the one of F8; the bridge reads it for Last Stand only.
	button.pressed.connect(func(): _try_launch(func(sim): return Launch.game_local(
			sim, game, _chosen[game], Launch.last_stand_players()), button))
	var settings := get_node_or_null(^"/root/Reglages")
	if settings != null and settings.solo_arena(game) in _arenas[game]:
		_chosen[game] = settings.solo_arena(game)
	var row: MenuSettingRow = _arena_rows[game]
	row.set_choice_count(_arenas[game].size())
	row.stepped.connect(_step_arena.bind(game))
	row.pressed.connect(_step_arena.bind(1, game))
	_show_arena(game)


## A setting row has its own look, smaller than the games.
func _style_button(button: Button, bold: Font) -> void:
	if not button is MenuSettingRow:
		super(button, bold)


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_show_course()
		for game: int in _arenas:
			_show_arena(game)


func _step(direction: int) -> void:
	var index := posmod(_courses.find(menu.flow_course) + direction, _courses.size())
	menu.flow_course = _courses[index]
	_show_course()


func _step_arena(direction: int, game: int) -> void:
	var arenas: PackedStringArray = _arenas[game]
	if arenas.size() < 2:
		return
	_chosen[game] = arenas[posmod(arenas.find(_chosen[game]) + direction, arenas.size())]
	var settings := get_node_or_null(^"/root/Reglages")
	if settings != null:
		settings.remember_solo_arena(game, _chosen[game])
	# The refusal of the previous choice no longer applies.
	_show_message("")
	_show_arena(game)


func _show_arena(game: int) -> void:
	_arena_rows[game].show_value(ArenaText.label(_chosen[game]))


func _show_course() -> void:
	_course.show_value(_course_name(menu.flow_course))


func _course_name(number: int) -> String:
	match number:
		1:
			return tr(&"SOLO_COURSE_1")
		2:
			return tr(&"SOLO_COURSE_2")
		3:
			return tr(&"SOLO_COURSE_3")
	return tr(&"SOLO_COURSE_TEST")


## What the help bar says depends on the selected row, which it does not follow by itself.
func _refresh_help() -> void:
	var bar: Node = menu.ui_root().get_node_or_null(^"HelpBar") if menu.has_method("ui_root") else null
	if bar != null:
		bar.refresh()


## "Change" as soon as one row has something to change, but not while a row with a single value is
## selected.
func help_actions() -> Array:
	var row := get_viewport().gui_get_focus_owner() as MenuSettingRow
	var lists: Array = [_courses] + _arenas.values()
	if (row == null or row.has_arrows()) and lists.any(func(list): return list.size() > 1):
		return [&"choose", &"change", &"confirm", &"back"]
	return [&"choose", &"confirm", &"back"]


func initial_focus() -> Control:
	return $List/Flow
