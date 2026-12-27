extends SceneTree
## Règles des touches (ADR 0020, points 4 à 6 ; spec 008, tâche 23) : fonctions pures, aucune
## fenêtre. Run: godot --headless --path godot --script res://tests/touches_test.gd

const Touches := preload("res://touches.gd")

var failures := 0


func _init() -> void:
	await process_frame
	_defaults()
	_parse_and_refusals()
	_swaps()
	_repairs()
	_scalars()
	await _defaults_give_the_same_steps()
	await _the_bridge_defaults_are_these()
	if failures == 0:
		print("touches ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


## Chaque action a une liaison permise et aucune n'est en double.
func _is_complete(device: String, table: Dictionary, what: String) -> void:
	var seen := {}
	for action in Touches.ACTIONS[device]:
		_check(table.has(action) and Touches.is_allowed(device, action, table.get(action)),
				"%s: %s has an allowed binding (%s)" % [what, action, table.get(action)])
		_check(not seen.has(table.get(action)), "%s: %s is not held twice" % [what, table.get(action)])
		seen[table.get(action)] = true
	_check(table.size() == Touches.ACTIONS[device].size(), "%s: nothing else in the table" % what)


func _defaults() -> void:
	for device in Touches.ACTIONS:
		_is_complete(device, Touches.defaults(device), "defaults %s" % device)
		_check(Touches.ACTIONS[device][-1] == &"pause", "%s: pause is last" % device)
	_check(Touches.defaults("keyboard")[&"left"] == "key:%d" % KEY_A, "left is the physical A (Q in AZERTY)")
	_check(Touches.defaults("keyboard")[&"pause"] == "key:%d" % KEY_ESCAPE, "pause is Escape")
	_check(Touches.defaults("gamepad")[&"defense"] == "axis:%d" % JOY_AXIS_TRIGGER_RIGHT, "dash is the right trigger")
	_check(Touches.defaults("gamepad")[&"pause"] == "button:%d" % JOY_BUTTON_START, "pause is Start")


func _parse_and_refusals() -> void:
	_check(Touches.parse("key:32") == {"type": "key", "code": 32}, "a key is read")
	for bad in ["", "key", "key:", "key:-1", "key:+3", "key:032", "key:04194305", "key:-0",
			"button:06", "mouse:00", "wheel:1", "key:1:2", "key:x", 12, null]:
		_check(Touches.parse(bad).is_empty(), "%s is not a binding" % str(bad))
	var kb := "keyboard"
	for code in [KEY_F1, KEY_F5, KEY_F11, KEY_F12, KEY_TAB, KEY_ALT, KEY_META, KEY_CAPSLOCK,
			KEY_NUMLOCK, KEY_SCROLLLOCK, KEY_PRINT]:
		_check(Touches.refusal(kb, &"jump", "key:%d" % code) == Touches.RESERVED, "%s is reserved" % OS.get_keycode_string(code))
	_check(Touches.refusal(kb, &"jump", "key:0") == Touches.NO_POSITION, "a key without a physical position")
	for button in [4, 5, 6, 7]:
		_check(Touches.refusal(kb, &"jump", "mouse:%d" % button) == Touches.WHEEL, "the wheel is refused")
	for button in [1, 2, 3, 8, 9]:
		_check(Touches.refusal(kb, &"jump", "mouse:%d" % button) == &"", "click %d is accepted" % button)
	_check(Touches.swap(kb, Touches.defaults(kb), &"jump", "key:%d" % KEY_R)["other"] == &"restart", "R is Restart: a swap")
	_check(Touches.swap("gamepad", Touches.defaults("gamepad"), &"jump", "button:%d" % JOY_BUTTON_Y)["other"] == &"restart", "Y is Restart: a swap")
	_check(Touches.refusal(kb, &"jump", "key:%d" % KEY_ESCAPE) == Touches.RESERVED, "Escape is only for Pause")
	_check(Touches.refusal(kb, &"pause", "key:%d" % KEY_ESCAPE) == &"", "Pause takes Escape")
	_check(Touches.refusal("gamepad", &"jump", "button:%d" % JOY_BUTTON_START) == Touches.RESERVED, "Start is only for Pause")
	_check(Touches.refusal("gamepad", &"pause", "button:%d" % JOY_BUTTON_START) == &"", "Pause takes Start")
	for button in [JOY_BUTTON_GUIDE, JOY_BUTTON_DPAD_UP, JOY_BUTTON_DPAD_DOWN, JOY_BUTTON_DPAD_LEFT, JOY_BUTTON_DPAD_RIGHT]:
		_check(Touches.refusal("gamepad", &"jump", "button:%d" % button) == Touches.RESERVED, "button %d is refused" % button)
	_check(Touches.refusal("gamepad", &"jump", "axis:%d" % JOY_AXIS_TRIGGER_LEFT) == &"", "the left trigger is accepted")
	_check(Touches.refusal("gamepad", &"jump", "axis:%d" % JOY_AXIS_LEFT_X) == Touches.RESERVED, "a stick is refused")
	_check(Touches.refusal("gamepad", &"jump", "key:32") == Touches.RESERVED, "a key is not a gamepad binding")
	_check(Touches.refusal(kb, &"jump", "button:0") == Touches.RESERVED, "a button is not a keyboard binding")


func _swaps() -> void:
	var kb := "keyboard"
	var table := Touches.defaults(kb)
	# Une écriture détournée d'une touche prise ou réservée est refusée.
	for twisted in ["key:032", "key:04194305"]:
		_check(not Touches.swap(kb, table, &"jump", twisted)["ok"], "%s is refused" % twisted)
	# Sur une touche libre : rien d'autre ne bouge.
	var free := Touches.swap(kb, table, &"jump", "key:%d" % KEY_E)
	_check(free["ok"] and free["other"] == &"" and free["table"][&"jump"] == "key:%d" % KEY_E, "a free key is just taken")
	_is_complete(kb, free["table"], "free key")
	# Sur une touche prise : échange.
	var both := Touches.swap(kb, free["table"], &"parry", "key:%d" % KEY_E)
	_check(both["ok"] and both["other"] == &"jump", "parry takes the key of jump")
	_check(both["table"][&"parry"] == "key:%d" % KEY_E and both["table"][&"jump"] == "mouse:2", "the two are swapped")
	_is_complete(kb, both["table"], "swap")
	# Toutes les paires : chaque action garde une touche.
	for device in Touches.ACTIONS:
		for action in Touches.ACTIONS[device]:
			for other in Touches.ACTIONS[device]:
				var result := Touches.swap(device, Touches.defaults(device), action, Touches.DEFAULTS[device][other])
				_is_complete(device, result["table"], "%s %s -> %s" % [device, action, other])
				if other == &"pause" and action != &"pause":
					_check(not result["ok"] and result["reason"] == Touches.RESERVED, "%s cannot take Escape/Start" % action)
	# Exception : Pause sur Échap ne peut pas prendre une touche déjà prise.
	var held := Touches.swap(kb, Touches.defaults(kb), &"pause", "key:%d" % KEY_SPACE)
	_check(not held["ok"] and held["reason"] == Touches.HELD and held["other"] == &"jump", "Pause on Escape cannot take Space, jump holds it")
	_check(held["table"] == Touches.defaults(kb), "nothing changes")
	# Pause sur une autre touche : l'échange marche comme pour les autres.
	var moved := Touches.swap(kb, Touches.defaults(kb), &"pause", "key:%d" % KEY_P)
	var after := Touches.swap(kb, moved["table"], &"pause", "key:%d" % KEY_SPACE)
	_check(after["ok"] and after["table"][&"jump"] == "key:%d" % KEY_P, "Pause on P swaps with jump")
	# Pause reprend Échap : personne ne le tient, toujours permis.
	var back := Touches.swap(kb, after["table"], &"pause", "key:%d" % KEY_ESCAPE)
	_check(back["ok"] and back["other"] == &"" and back["table"][&"pause"] == "key:%d" % KEY_ESCAPE, "Pause takes Escape back")
	# Même touche que la sienne : rien à échanger.
	var same := Touches.swap(kb, table, &"jump", table[&"jump"])
	_check(same["ok"] and same["other"] == &"" and same["table"] == table, "its own key changes nothing")


func _repairs() -> void:
	var kb := "keyboard"
	_is_complete(kb, Touches.repair(kb, {}), "empty table")
	_check(Touches.repair(kb, {}) == Touches.defaults(kb), "empty table: the defaults")
	# Liaison absente, invalide, réservée, en double : les autres ne bougent pas.
	var table := Touches.defaults(kb)
	table[&"jump"] = "key:%d" % KEY_E
	table[&"left"] = "key:%d" % KEY_F5
	table[&"right"] = 7
	table.erase(&"up")
	table[&"down"] = "key:%d" % KEY_E
	table[&"action"] = "nonsense"
	var fixed := Touches.repair(kb, table)
	_is_complete(kb, fixed, "damaged table")
	# L'ordre des actions : `down` vient avant `jump`, il garde donc la touche en double.
	_check(fixed[&"down"] == "key:%d" % KEY_E and fixed[&"jump"] == "key:32", "a duplicate: the first keeps it (%s, %s)" % [fixed[&"down"], fixed[&"jump"]])
	_check(fixed[&"left"] == "key:65" and fixed[&"right"] == "key:68" and fixed[&"up"] == "key:87"
			and fixed[&"action"] == "mouse:1" and fixed[&"parry"] == "mouse:2" and fixed[&"defense"] == table[&"defense"], "the rest is the default")
	# La touche par défaut est prise : la première touche par défaut libre.
	var stolen := Touches.defaults(kb)
	stolen[&"left"] = "key:32"
	stolen.erase(&"jump")
	var repaired := Touches.repair(kb, stolen)
	_is_complete(kb, repaired, "default taken")
	_check(repaired[&"left"] == "key:32" and repaired[&"jump"] == "key:65", "jump gets the first free default (%s)" % repaired[&"jump"])
	# La seule touche par défaut libre est Échap : Pause la reprend et cède la sienne.
	var only_escape := {
		&"left": "key:65", &"right": "key:68", &"up": "key:87", &"down": "key:83",
		&"jump": "key:32", &"action": "mouse:1", &"defense": "key:4194325", &"restart": "key:82", &"pause": "mouse:2",
	}
	var escaped := Touches.repair(kb, only_escape)
	_is_complete(kb, escaped, "only Escape left")
	_check(escaped[&"pause"] == "key:%d" % KEY_ESCAPE and escaped[&"parry"] == "mouse:2", "Pause takes Escape back, parry gets the rest")
	# Chaînes au lieu de StringName (fichier relu) et table de manette.
	var pad := Touches.repair("gamepad", {"jump": "button:2", "action": "button:2", "restart": "button:3",
			"pause": "button:0"})
	_is_complete("gamepad", pad, "gamepad from strings")
	# Le seul défaut libre pour PARER est Start : Pause le reprend et cède sa touche.
	_check(pad[&"jump"] == "button:2" and pad[&"action"] != "button:2" and pad[&"pause"] == "button:6"
			and pad[&"parry"] == "button:0", "gamepad: first keeps, the others repaired %s" % [pad])


func _scalars() -> void:
	_check(Touches.sanitize_move("dpad") == "dpad" and Touches.sanitize_move("right_stick") == "left_stick"
			and Touches.sanitize_move(3) == "left_stick", "the move is the left stick or the d-pad")
	_check(Touches.sanitize_dead_zone(10) == 10 and Touches.sanitize_dead_zone(60) == 60 and Touches.sanitize_dead_zone(35) == 35, "10 to 60 by 5")
	for bad in [5, 65, 27, -10, "30", null, INF]:
		_check(Touches.sanitize_dead_zone(bad) == 25, "%s: the default dead zone" % str(bad))


## Les défauts de cette table donnent les mêmes StepInput que le lecteur sans table (spec 008,
## tâche 23, à finir en 26 avec `set_bindings`).
func _defaults_give_the_same_steps() -> void:
	var reader: Node = ClassDB.instantiate(&"InputReader")
	var other: Node = ClassDB.instantiate(&"InputReader")
	root.add_child(reader)
	root.add_child(other)
	await process_frame
	for node in [reader, other]:
		node.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	var gamepad := _strings(Touches.defaults("gamepad"))
	gamepad["move"] = Touches.DEFAULT_MOVE
	_check(other.set_bindings(_strings(Touches.defaults("keyboard")), gamepad), "the bridge accepts the defaults")
	for device in Touches.ACTIONS:
		for action in Touches.ACTIONS[device]:
			# Lus par Godot, pas par le pont.
			if action in [&"pause", &"restart"]:
				continue
			var binding: String = Touches.DEFAULTS[device][action]
			_send(binding, true)
			var a: Dictionary = reader.take_step()
			_check(a == other.take_step(), "%s by %s: same step" % [action, binding])
			_send(binding, false)
			_check(reader.take_step() == other.take_step(), "%s released: same step" % action)
	for node in [reader, other]:
		root.remove_child(node)
		node.free()


## A reader that was never given a table answers to the default binding of `touches.gd` with the
## very command of that action: the two lists of defaults are the same.
func _the_bridge_defaults_are_these() -> void:
	var reader: Node = ClassDB.instantiate(&"InputReader")
	root.add_child(reader)
	await process_frame
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	var expected := {
		&"left": ["h", -1], &"right": ["h", 1], &"up": ["v", -1], &"down": ["v", 1],
		&"jump": ["jump_held", true], &"action": ["action_held", true],
		&"defense": ["defense_held", true], &"parry": ["parry_held", true],
	}
	for device in Touches.ACTIONS:
		for action in Touches.ACTIONS[device]:
			# Lus par Godot, pas par le pont.
			if action in [&"pause", &"restart"]:
				continue
			var binding: String = Touches.DEFAULTS[device][action]
			_send(binding, true)
			var step: Dictionary = reader.take_step()
			_check(step[expected[action][0]] == expected[action][1], "bridge default: %s is %s (%s)" % [binding, action, step])
			_send(binding, false)
			reader.take_step()
	# The default move is the left stick, with the default dead zone.
	_stick(float(Touches.DEAD_ZONE_DEFAULT) / 100.0 - 0.02)
	await process_frame
	_check(reader.take_step()["h"] == 0, "below the default dead zone")
	_stick(float(Touches.DEAD_ZONE_DEFAULT) / 100.0 + 0.02)
	await process_frame
	_check(reader.take_step()["h"] == 1, "beyond the default dead zone")
	_stick(0.0)
	root.remove_child(reader)
	reader.free()


func _send(binding: String, down: bool) -> void:
	var event := _event(binding)
	if event is InputEventJoypadMotion:
		event.axis_value = 1.0 if down else 0.0
	else:
		event.pressed = down
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _stick(x: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.axis = JOY_AXIS_LEFT_X
	event.axis_value = x
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _strings(table: Dictionary) -> Dictionary:
	var out := {}
	for key in table:
		out[String(key)] = table[key]
	return out


func _event(binding: String) -> InputEvent:
	var parsed := Touches.parse(binding)
	if parsed["type"] == "mouse":
		var mouse := InputEventMouseButton.new()
		mouse.button_index = parsed["code"]
		return mouse
	if parsed["type"] == "button":
		var button := InputEventJoypadButton.new()
		button.button_index = parsed["code"]
		return button
	if parsed["type"] == "axis":
		var motion := InputEventJoypadMotion.new()
		motion.axis = parsed["code"]
		return motion
	var key := InputEventKey.new()
	key.physical_keycode = parsed["code"]
	key.keycode = parsed["code"]
	return key
