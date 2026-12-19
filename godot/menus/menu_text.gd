extends RefCounted
## Text catalogue of the menus (ADR 0018, section 6). One .po file, French only, loaded by code
## (no import, no change to project.godot). Scenes hold keys in `text`; Godot translates them.
## A text that comes from the bridge (already French, built in Rust) must NOT go through here:
## show it with `show_raw`.

const PATH := "res://menus/text/menu_fr.po"
const LOCALE := "fr"
## The comment line that marks a provisional text, right before its entry.
const PROVISIONAL_MARK := "#. PROVISOIRE"

static var _installed: Translation = null


## Loads the catalogue and selects French. Safe to call twice.
static func install() -> void:
	if _installed == null:
		_installed = load(PATH) as Translation
		assert(_installed != null, "menu catalogue %s did not load" % PATH)
		TranslationServer.add_translation(_installed)
	TranslationServer.set_locale(LOCALE)


## The loaded catalogue (for tests: `get_message_list`, `get_message`).
static func catalogue() -> Translation:
	install()
	return _installed


## True if `key` has a text in the catalogue (a missing key would be shown as itself).
static func has_key(key: StringName) -> bool:
	return catalogue().get_message_list().has(key)


## All the keys of the catalogue, sorted.
static func keys() -> Array[String]:
	var out: Array[String] = []
	for key in catalogue().get_message_list():
		out.append(String(key))
	out.sort()
	return out


## Keys marked provisional in the .po file (the list Hugo has to replace), in file order.
static func provisional_keys() -> Array[String]:
	var out: Array[String] = []
	var file := FileAccess.open(PATH, FileAccess.READ)
	if file == null:
		return out
	var marked := false
	while not file.eof_reached():
		var line := file.get_line().strip_edges()
		if line == PROVISIONAL_MARK:
			marked = true
		elif line.begins_with("msgid "):
			if marked:
				out.append(line.trim_prefix("msgid ").trim_prefix('"').trim_suffix('"'))
			marked = false
	return out


## Shows `text` as is: the control never takes it for a key (bridge messages).
static func show_raw(control: Control, text: String) -> void:
	control.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	control.set("text", text)
