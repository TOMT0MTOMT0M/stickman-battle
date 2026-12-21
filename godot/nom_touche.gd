extends RefCounted
## Nom d'une liaison (ADR 0020, point 7) : la seule fonction pour la page des touches, la future
## page de règles et les invites en jeu. Aucun texte n'écrit une touche en dur : il demande ce nom.
##
## Clavier : la lettre du clavier du joueur (`keyboard_get_label_from_physical`). Vérifié avec
## Godot 4.7.2 le 21 décembre 2026 : avec une fenêtre, la position A rend « Q » sur un clavier
## AZERTY ; en `--headless` la fonction n'existe pas (elle écrit une erreur et rend la position).
## On ne l'appelle donc pas sans affichage : la lettre QWERTY de la position est alors rendue.
## Manette : noms Xbox, ou PlayStation si le nom de la manette le dit.

const MenuText := preload("res://menus/menu_text.gd")
const Touches := preload("res://touches.gd")

## Mots du nom d'une manette PlayStation (Steam Input peut présenter toute manette comme une
## Xbox : les noms Xbox s'affichent alors).
const PLAYSTATION_WORDS := ["playstation", "dualshock", "dualsense", "sony", "ps3", "ps4", "ps5"]


static func is_playstation(joy_name: String) -> bool:
	var lower := joy_name.to_lower()
	for word in PLAYSTATION_WORDS:
		if lower.contains(word):
			return true
	return false


## Jamais vide.
static func name_of(binding: String, playstation := false) -> String:
	MenuText.install()
	var parsed := Touches.parse(binding)
	if parsed.is_empty():
		return _tr(&"BIND_NONE")
	var code: int = parsed["code"]
	var text := ""
	match parsed["type"]:
		"key":
			text = key_name(code, label_of(code))
		"mouse":
			text = _mouse_name(code)
		"button":
			text = _button_name(code, playstation)
		"axis":
			text = _axis_name(code, playstation)
	return text if not text.is_empty() else _tr(&"BIND_NONE")


## La touche que le clavier du joueur écrit à cette position, ou la position sans affichage.
static func label_of(physical: int) -> int:
	if DisplayServer.get_name() == "headless":
		return physical
	var label := DisplayServer.keyboard_get_label_from_physical(physical as Key)
	return label if label != KEY_NONE else physical


## `physical` : position ; `label` : ce que le clavier y écrit.
static func key_name(physical: int, label: int) -> String:
	var special := _special_name(label)
	if not special.is_empty():
		return special
	# Un caractère (les touches sans caractère ont le 22e bit).
	if label > KEY_SPACE and label < (1 << 22):
		return String.chr(label).to_upper()
	var name := OS.get_keycode_string(label as Key).to_upper()
	return name if not name.is_empty() else _tr(&"BIND_UNKNOWN") % physical


static func _special_name(label: int) -> String:
	if label >= KEY_KP_0 and label <= KEY_KP_9:
		return _tr(&"BIND_NUMPAD") % str(label - KEY_KP_0)
	match label:
		KEY_SPACE: return _tr(&"BIND_SPACE")
		KEY_SHIFT: return _tr(&"BIND_SHIFT")
		KEY_CTRL: return _tr(&"BIND_CTRL")
		KEY_ENTER: return _tr(&"BIND_ENTER")
		KEY_ESCAPE: return _tr(&"BIND_ESCAPE")
		KEY_BACKSPACE: return _tr(&"BIND_BACKSPACE")
		KEY_DELETE: return _tr(&"BIND_DELETE")
		KEY_INSERT: return _tr(&"BIND_INSERT")
		KEY_HOME: return _tr(&"BIND_HOME")
		KEY_END: return _tr(&"BIND_END")
		KEY_PAGEUP: return _tr(&"BIND_PAGE_UP")
		KEY_PAGEDOWN: return _tr(&"BIND_PAGE_DOWN")
		KEY_PAUSE: return _tr(&"BIND_PAUSE_KEY")
		KEY_MENU: return _tr(&"BIND_MENU_KEY")
		KEY_UP: return _tr(&"BIND_UP")
		KEY_DOWN: return _tr(&"BIND_DOWN")
		KEY_LEFT: return _tr(&"BIND_LEFT")
		KEY_RIGHT: return _tr(&"BIND_RIGHT")
		KEY_KP_ENTER: return _tr(&"BIND_NUMPAD") % _tr(&"BIND_ENTER")
		KEY_KP_ADD: return _tr(&"BIND_NUMPAD") % "+"
		KEY_KP_SUBTRACT: return _tr(&"BIND_NUMPAD") % "-"
		KEY_KP_MULTIPLY: return _tr(&"BIND_NUMPAD") % "*"
		KEY_KP_DIVIDE: return _tr(&"BIND_NUMPAD") % "/"
		KEY_KP_PERIOD: return _tr(&"BIND_NUMPAD") % "."
	return ""


static func _mouse_name(button: int) -> String:
	match button:
		MOUSE_BUTTON_LEFT: return _tr(&"BIND_CLICK_LEFT")
		MOUSE_BUTTON_RIGHT: return _tr(&"BIND_CLICK_RIGHT")
		MOUSE_BUTTON_MIDDLE: return _tr(&"BIND_CLICK_MIDDLE")
		MOUSE_BUTTON_XBUTTON1: return _tr(&"BIND_MOUSE") % "4"
		MOUSE_BUTTON_XBUTTON2: return _tr(&"BIND_MOUSE") % "5"
	return _tr(&"BIND_MOUSE") % str(button)


static func _button_name(button: int, playstation: bool) -> String:
	match button:
		JOY_BUTTON_A: return _tr(&"BIND_PS_CROSS") if playstation else "A"
		JOY_BUTTON_B: return _tr(&"BIND_PS_CIRCLE") if playstation else "B"
		JOY_BUTTON_X: return _tr(&"BIND_PS_SQUARE") if playstation else "X"
		JOY_BUTTON_Y: return _tr(&"BIND_PS_TRIANGLE") if playstation else "Y"
		JOY_BUTTON_BACK: return _tr(&"BIND_PS_SHARE") if playstation else _tr(&"BIND_PAD_VIEW")
		JOY_BUTTON_GUIDE: return _tr(&"BIND_PAD_GUIDE")
		JOY_BUTTON_START: return _tr(&"BIND_PS_OPTIONS") if playstation else _tr(&"BIND_PAD_START")
		JOY_BUTTON_LEFT_STICK: return "L3" if playstation else "LS"
		JOY_BUTTON_RIGHT_STICK: return "R3" if playstation else "RS"
		JOY_BUTTON_LEFT_SHOULDER: return "L1" if playstation else "LB"
		JOY_BUTTON_RIGHT_SHOULDER: return "R1" if playstation else "RB"
		JOY_BUTTON_TOUCHPAD: return _tr(&"BIND_PAD_TOUCHPAD")
	if button >= JOY_BUTTON_PADDLE1 and button <= JOY_BUTTON_PADDLE4:
		return _tr(&"BIND_PAD_PADDLE") % str(button - JOY_BUTTON_PADDLE1 + 1)
	return _tr(&"BIND_PAD_BUTTON") % str(button)


static func _axis_name(axis: int, playstation: bool) -> String:
	match axis:
		JOY_AXIS_TRIGGER_LEFT: return "L2" if playstation else "LT"
		JOY_AXIS_TRIGGER_RIGHT: return "R2" if playstation else "RT"
	return _tr(&"BIND_PAD_BUTTON") % str(axis)


## `tr` des fonctions statiques (le balayage de menu_text_test.gd voit ces appels).
static func _tr(key: StringName) -> String:
	return TranslationServer.translate(key)
