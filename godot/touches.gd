extends RefCounted
## Règles des touches (ADR 0020, points 4 à 6). Fonctions pures : aucun nœud, aucune lecture
## d'entrée, aucun fichier. Aucune règle de jeu ici : on ne décide que quelle touche alimente
## quelle commande ; le pont lit ensuite la table.
##
## Une liaison est une chaîne « type:nombre » : « key:<position physique> », « mouse:<bouton> »,
## « button:<bouton de manette> », « axis:<axe de manette> ». Une table est un dictionnaire
## action -> liaison, une par périphérique, avec une liaison pour CHAQUE action.

const KEYBOARD := "keyboard"
const GAMEPAD := "gamepad"

## Ordre fixe des actions (la réparation le suit). `pause` est toujours la dernière.
const ACTIONS := {
	"keyboard": [&"left", &"right", &"up", &"down", &"jump", &"action", &"defense", &"parry", &"pause"],
	"gamepad": [&"jump", &"action", &"defense", &"parry", &"pause"],
}

## Les liaisons d'aujourd'hui (input.rs) : les mêmes touches par défaut.
const DEFAULTS := {
	"keyboard": {
		&"left": "key:65", &"right": "key:68", &"up": "key:87", &"down": "key:83",
		&"jump": "key:32", &"action": "mouse:1", &"defense": "key:4194325", &"parry": "mouse:2",
		&"pause": "key:4194305",
	},
	"gamepad": {
		&"jump": "button:0", &"action": "button:2", &"defense": "axis:5", &"parry": "button:1",
		&"pause": "button:6",
	},
}

## Déplacement à la manette : stick gauche ou croix (le stick droit reste à la visée).
const MOVES := ["left_stick", "dpad"]
const DEFAULT_MOVE := "left_stick"

const DEAD_ZONE_MIN := 10
const DEAD_ZONE_MAX := 60
const DEAD_ZONE_STEP := 5
const DEAD_ZONE_DEFAULT := 25

## Raisons d'un refus, à la capture ou à l'échange.
const RESERVED := &"reserved"
const WHEEL := &"wheel"
const NO_POSITION := &"no_position"
## Réservée à Recommencer (R, Y), ligne qui n'apparaîtra qu'avec le Parkour.
const RESTART := &"restart"
## La seule exception à l'échange : Pause est sur Échap (ou Start) et la nouvelle touche est prise.
const HELD := &"held"

## Touches jamais proposées : développement et plein écran (F1 à F12), Steam (Tab), Alt, Windows,
## verrouillages, impression d'écran.
const RESERVED_KEYS := [
	KEY_F1, KEY_F2, KEY_F3, KEY_F4, KEY_F5, KEY_F6, KEY_F7, KEY_F8, KEY_F9, KEY_F10, KEY_F11,
	KEY_F12, KEY_TAB, KEY_BACKTAB, KEY_ALT, KEY_META, KEY_CAPSLOCK, KEY_NUMLOCK, KEY_SCROLLLOCK,
	KEY_PRINT, KEY_SYSREQ,
]
const RESTART_BINDINGS := ["key:82", "button:3"]
## Menu de partie : jamais prises par une autre action que Pause.
const MENU_BINDINGS := {"keyboard": "key:4194305", "gamepad": "button:6"}
## Clics acceptés : gauche, droit, milieu, les deux boutons latéraux.
const MOUSE_BUTTONS := [1, 2, 3, 8, 9]
const WHEEL_BUTTONS := [4, 5, 6, 7]
## Gâchettes (les sticks servent au déplacement et à la visée).
const TRIGGER_AXES := [JOY_AXIS_TRIGGER_LEFT, JOY_AXIS_TRIGGER_RIGHT]


static func make(type: String, code: int) -> String:
	return "%s:%d" % [type, code]


## {"type": "key"|"mouse"|"button"|"axis", "code": int}, ou {} si la chaîne ne se lit pas.
static func parse(binding) -> Dictionary:
	if not (binding is String):
		return {}
	var parts: PackedStringArray = binding.split(":")
	if parts.size() != 2 or parts[0] not in ["key", "mouse", "button", "axis"] \
			or not parts[1].is_valid_int() or parts[1].begins_with("-"):
		return {}
	# Une seule écriture par nombre : « key:032 » passerait sinon pour une autre touche que
	# « key:32 », et « key:04194305 » contournerait la réservation d'Échap.
	if parts[1] != str(int(parts[1])):
		return {}
	return {"type": parts[0], "code": int(parts[1])}


## &"" si `binding` peut être donnée à `action` sur `device`, sinon la raison du refus.
static func refusal(device: String, action: StringName, binding: String) -> StringName:
	var parsed := parse(binding)
	if parsed.is_empty():
		return RESERVED
	var type: String = parsed["type"]
	var code: int = parsed["code"]
	if binding in RESTART_BINDINGS:
		return RESTART
	if binding == MENU_BINDINGS.get(device, ""):
		return &"" if action == &"pause" else RESERVED
	if device == KEYBOARD:
		if type == "key":
			if code == 0:
				return NO_POSITION
			# Au-delà de KEY_UNKNOWN, le pont refuse la table entière.
			return RESERVED if code in RESERVED_KEYS or code >= KEY_UNKNOWN else &""
		if type == "mouse":
			if code in WHEEL_BUTTONS:
				return WHEEL
			return &"" if code in MOUSE_BUTTONS else RESERVED
		return RESERVED
	if type == "button":
		# Guide, et la croix (déplacement), ne sont pas des touches de jeu.
		if code < 0 or code >= JOY_BUTTON_SDL_MAX or code == JOY_BUTTON_GUIDE \
				or (code >= JOY_BUTTON_DPAD_UP and code <= JOY_BUTTON_DPAD_RIGHT):
			return RESERVED
		return &""
	if type == "axis":
		return &"" if code in TRIGGER_AXES else RESERVED
	return RESERVED


static func is_allowed(device: String, action: StringName, binding) -> bool:
	return binding is String and refusal(device, action, binding) == &""


static func defaults(device: String) -> Dictionary:
	return (DEFAULTS[device] as Dictionary).duplicate()


## Une table complète à partir de `table` (ce qu'un fichier a donné, peut-être abîmé) : les actions
## gardent leur liaison si elle est permise et libre, les autres reçoivent leur touche par défaut
## si elle est libre, sinon la première touche par défaut libre. Aucune perte des autres réglages.
static func repair(device: String, table: Dictionary) -> Dictionary:
	var out := {}
	var used := {}
	var actions: Array = ACTIONS[device]
	for action in actions:
		var wanted = table.get(action, table.get(String(action)))
		if is_allowed(device, action, wanted) and not used.has(wanted):
			out[action] = wanted
			used[wanted] = true
	for action in actions:
		if out.has(action):
			continue
		var chosen: String = DEFAULTS[device][action]
		if used.has(chosen):
			for other in actions:
				if not used.has(DEFAULTS[device][other]):
					chosen = DEFAULTS[device][other]
					break
		# Échap ou Start ne sert jamais à une action de jeu : Pause la reprend et cède la sienne.
		if chosen == MENU_BINDINGS[device] and action != &"pause" and out.has(&"pause"):
			var given: String = out[&"pause"]
			out[&"pause"] = chosen
			used[chosen] = true
			chosen = given
		out[action] = chosen
		used[chosen] = true
	# Remis dans l'ordre des actions.
	var ordered := {}
	for action in actions:
		ordered[action] = out[action]
	return ordered


## Donne `binding` à `action`. L'action qui la tenait reçoit l'ancienne liaison (échange). Rend
## {"ok": bool, "table": Dictionary (la nouvelle, ou l'ancienne), "other": action qui tenait la
## liaison ou &"", "reason": &"" ou la raison du refus}.
static func swap(device: String, table: Dictionary, action: StringName, binding: String) -> Dictionary:
	var reason := refusal(device, action, binding)
	if reason != &"":
		return {"ok": false, "table": table, "other": &"", "reason": reason}
	var other := &""
	for name in table:
		if name != action and table[name] == binding:
			other = name
	var old: String = table[action]
	if other != &"" and not is_allowed(device, other, old):
		# Pause sur Échap (ou Start) : l'échange donnerait Échap à une action de jeu.
		return {"ok": false, "table": table, "other": other, "reason": HELD}
	var out := table.duplicate()
	out[action] = binding
	if other != &"":
		out[other] = old
	return {"ok": true, "table": out, "other": other, "reason": &""}


static func sanitize_move(raw) -> String:
	return raw if raw is String and raw in MOVES else DEFAULT_MOVE


## Zone morte en %, de 10 à 60 par pas de 5 ; tout le reste vaut le défaut.
static func sanitize_dead_zone(raw) -> int:
	if not (raw is int or (raw is float and is_finite(raw))):
		return DEAD_ZONE_DEFAULT
	var value := int(raw)
	if value < DEAD_ZONE_MIN or value > DEAD_ZONE_MAX or value % DEAD_ZONE_STEP != 0:
		return DEAD_ZONE_DEFAULT
	return value
