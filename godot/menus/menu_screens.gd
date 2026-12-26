extends RefCounted
## The one list of menu screens (ADR 0018, section 1). Every .tscn in res://menus/screens/ must be
## listed here and every path here must exist: menu_screens_test.gd checks both ways.

## Screen id -> scene path. Add a screen = one scene, one script, one line here.
const LIST := {
	&"title": "res://menus/screens/title_screen.tscn",
	&"main_menu": "res://menus/screens/main_menu_screen.tscn",
	&"coming_soon": "res://menus/screens/coming_soon_screen.tscn",
	# PROVISIONAL (criterion 43, without the three record tables): Flow and the two trainings.
	&"solo": "res://menus/screens/solo_screen.tscn",
	# PROVISIONAL (task 6): reached from "play online"; the development launch tools.
	&"launch": "res://menus/screens/launch_screen.tscn",
	# PROVISIONAL (task 7): the entry forms of the network modes, opened from the launch screen.
	&"duel_steam": "res://menus/screens/duel_steam_screen.tscn",
	&"room_udp": "res://menus/screens/room_udp_screen.tscn",
	&"room_steam": "res://menus/screens/room_steam_screen.tscn",
	# Task 18: the options (the list of rubriques, then the sound and image pages). Opened from the
	# main menu and from the in-game menu.
	&"options": "res://menus/screens/options_screen.tscn",
	&"options_sound": "res://menus/screens/options_sound_screen.tscn",
	&"options_image": "res://menus/screens/options_image_screen.tscn",
	# Task 28: the key bindings (ADR 0020).
	&"options_controls": "res://menus/screens/controls_screen.tscn",
	# Tasks 8 and 19: opened by MenuRoot over a running game (Escape or Start).
	&"in_game": "res://menus/screens/in_game_screen.tscn",
	# Task 19: asked by the in-game menu before leaving a game (Hugo, answer 59).
	&"quit_confirm": "res://menus/screens/quit_confirm_screen.tscn",
	# Asked by "back" on the title screen before closing the game (Hugo, answer 55).
	&"quit_game": "res://menus/screens/quit_game_screen.tscn",
	# PROVISIONAL (task 9): opened by MenuRoot when an online game is over (or stopped on an error).
	&"game_over": "res://menus/screens/game_over_screen.tscn",
	# PROVISIONAL (task 21, local part): opened by MenuRoot when a local match is over.
	&"result": "res://menus/screens/result_screen.tscn",
}

## The screen the menu opens on. Back never leaves it.
const ROOT := &"title"
