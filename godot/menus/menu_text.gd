extends RefCounted
## Text catalogue of the menus (ADR 0018, section 6). One .po file per language (French,
## English, Spanish), loaded by code (no import, no change to project.godot). Scenes hold keys in
## `text`; Godot translates them again by itself when the language changes. A script that writes a
## translated text writes it again on NOTIFICATION_TRANSLATION_CHANGED.
## A text that comes from the bridge (already French, built in Rust) must NOT go through here:
## show it with `show_raw`.

const PATHS := {
	"fr": "res://menus/text/menu_fr.po",
	"en": "res://menus/text/menu_en.po",
	"es": "res://menus/text/menu_es.po",
}
## The languages in the order the flag walks them.
const LANGUAGES := ["fr", "en", "es"]
## Each language written in itself: the same in the three catalogues, so not in them.
const NAMES := {"fr": "Français", "en": "English", "es": "Español"}
## The language without any choice nor detection.
const LOCALE := "fr"
## The language of a detected language that is not one of ours (answer 36, series 2).
const UNKNOWN_LOCALE := "en"
## The comment line that marks a provisional text, right before its entry.
const PROVISIONAL_MARK := "#. PROVISOIRE"

static var _installed: Dictionary = {}
static var _current := LOCALE


## Loads the catalogues and selects the current language. Safe to call twice.
static func install() -> void:
	if _installed.is_empty():
		for code in LANGUAGES:
			var translation := load(PATHS[code]) as Translation
			assert(translation != null, "menu catalogue %s did not load" % PATHS[code])
			_installed[code] = translation
			TranslationServer.add_translation(translation)
	TranslationServer.set_locale(_current)


## Selects a language at once: every node of the tree is told (NOTIFICATION_TRANSLATION_CHANGED).
## An unknown code gives French.
static func set_language(code: String) -> void:
	_current = code if code in LANGUAGES else LOCALE
	install()


static func language() -> String:
	return _current


## The language the flag goes to from `code`.
static func next_language(code: String) -> String:
	return LANGUAGES[posmod(LANGUAGES.find(code) + 1, LANGUAGES.size())]


## The language to use, from the one a platform reports (`detected`: "fr", "es_ES", "de"...; ""
## when nothing was detected) and the one the player chose (`chosen`, "" if never). The choice of
## the player wins; a known detected language is kept, another one gives English; no detection
## gives French. What is detected (Steam, else the system) is decided by reglages.gd.
static func language_for(detected: String, chosen: String) -> String:
	if chosen in LANGUAGES:
		return chosen
	if detected.is_empty():
		return LOCALE
	var code := detected.to_lower().replace("-", "_").get_slice("_", 0)
	return code if code in LANGUAGES else UNKNOWN_LOCALE


## The loaded catalogue of a language (for tests: `get_message_list`, `get_message`).
static func catalogue(code := LOCALE) -> Translation:
	install()
	return _installed[code]


## True if `key` has a text in the catalogue (a missing key would be shown as itself).
static func has_key(key: StringName, code := LOCALE) -> bool:
	return catalogue(code).get_message_list().has(key)


## All the keys of a catalogue, sorted.
static func keys(code := LOCALE) -> Array[String]:
	var out: Array[String] = []
	for key in catalogue(code).get_message_list():
		out.append(String(key))
	out.sort()
	return out


## Keys marked provisional in a .po file (the texts still to be validated), in file order.
static func provisional_keys(code := LOCALE) -> Array[String]:
	var out: Array[String] = []
	var file := FileAccess.open(PATHS[code], FileAccess.READ)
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
