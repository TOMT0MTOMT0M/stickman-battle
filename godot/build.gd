extends RefCounted
## The one place that knows whether this is the exported game and whether the development keys
## work (spec 008, criterion 48). A test sets `exported` and `args`, then puts them back.

## After `--` on the command line: the development keys work in the exported game too.
const DEV_KEYS_ARGUMENT := "--dev-keys"
## The development keys read by main.gd (and F9 by flow.gd). F11 (full screen) and F5 (writes the replay: a player
## sends it when an online game goes wrong) are player's keys and are not in the list.
const DEV_KEYS := [KEY_F1, KEY_F2, KEY_F3, KEY_F4, KEY_F6, KEY_F7, KEY_F8, KEY_F9]

## True in the exported game (export template, not the editor).
static var exported := OS.has_feature("template")
## The user arguments of the launch.
static var args := OS.get_cmdline_user_args()


## True if `event` is a development key that must do nothing here.
static func blocks(event: InputEvent) -> bool:
	return event is InputEventKey and event.physical_keycode in DEV_KEYS \
			and exported and DEV_KEYS_ARGUMENT not in args
