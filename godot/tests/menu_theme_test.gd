extends SceneTree
## Spec 008, critères 15 à 19 (tâche 3) : palette, teinte, états, police, glyphes, taille du thème
## des menus (`menus/menu_theme.gd`). Sans affichage. Lancement à la main :
##   godot --headless --path godot --script res://tests/menu_theme_test.gd
## Pas dans godot-smoke.sh ni dans la CI (consigne de la tâche).

const MenuTheme := preload("res://menus/menu_theme.gd")

## Critère 15 : les sept couleurs d'interface déjà dans le code (main.gd, online_hud.gd).
const ALLOWED := ["1E2230", "F2F2F2", "8A90A0", "394058", "505668", "D9DEE8", "FFFFFF"]
## ADR 0005 : les huit couleurs de joueur.
const PLAYER_COLORS := ["22D3EE", "3B82F6", "8B5CF6", "EC4899", "22C55E", "0EA5A4", "F98BC2", "C4B5FD"]
## Critère 16 et ADR 0018 point 5 : rouge, orange, ambre, jaune = teinte de 340° à 65°
## (enroulée par 0°) avec saturation d'au moins 25 %. Le guide de style interdit ces teintes
## dans l'interface ; danger #FF5A1F et objectif #FFD23F y tombent.
const HUE_FROM := 340.0
const HUE_TO := 65.0
const SAT_MIN := 0.25
## Taille minimale de texte : PROVISOIRE, choisie ici (la spec la laisse à T5, « taille minimale
## de texte ? » ouverte). À remplacer par la réponse de Tom.
const MIN_FONT_SIZE := 24
## Critère 18.
const GLYPHS := "éèêàçœñ¿¡"
## Types qui doivent avoir un état focus distinct de normal (critère 17).
const FOCUS_TYPES := ["Button", "CheckBox", "CheckButton", "OptionButton", "LineEdit", "ItemList"]

var _failed := false


func _init() -> void:
	_run()
	quit(1 if _failed else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("menu theme test failed: ", what)
		_failed = true


static func _hex(c: Color) -> String:
	return c.to_html(false).to_upper()


static func _in_forbidden_hue(c: Color) -> bool:
	var h := c.h * 360.0
	return c.s >= SAT_MIN and (h >= HUE_FROM or h <= HUE_TO)


func _colors(theme: Theme) -> Array:
	## Chaque entrée : [description, Color].
	var out: Array = []
	for type in theme.get_color_type_list():
		for name in theme.get_color_list(type):
			out.append(["color %s/%s" % [type, name], theme.get_color(name, type)])
	for type in theme.get_stylebox_type_list():
		for name in theme.get_stylebox_list(type):
			var box := theme.get_stylebox(name, type)
			if box is StyleBoxFlat:
				out.append(["bg %s/%s" % [type, name], box.bg_color])
				out.append(["border %s/%s" % [type, name], box.border_color])
				if box.shadow_size > 0:
					out.append(["shadow %s/%s" % [type, name], box.shadow_color])
			elif not (box is StyleBoxEmpty):
				_check(false, "unsupported stylebox class %s/%s" % [type, name])
	return out


func _run() -> void:
	var theme: Theme = MenuTheme.build()
	_check(theme != null, "build() returns a Theme")

	var colors := _colors(theme)
	_check(colors.size() >= 50, "theme walk found colors (%d)" % colors.size())
	for entry in colors:
		var hex := _hex(entry[1])
		_check(hex in ALLOWED, "%s is %s, not in the allowed list" % [entry[0], hex])
		_check(not (hex in PLAYER_COLORS), "%s is a player color (%s)" % [entry[0], hex])
		_check(not _in_forbidden_hue(entry[1]), "%s (%s) has a forbidden hue" % [entry[0], hex])
	# La liste autorisée elle-même ne contient ni couleur de joueur ni teinte interdite.
	for hex in ALLOWED:
		_check(not (hex in PLAYER_COLORS), "allowed %s is a player color" % hex)
		_check(not _in_forbidden_hue(Color(hex)), "allowed %s has a forbidden hue" % hex)
	# Le test mord : danger, objectif et une couleur de joueur sont bien rejetés.
	_check(_in_forbidden_hue(Color("#FF5A1F")), "guard: danger orange is caught")
	_check(_in_forbidden_hue(Color("#FFD23F")), "guard: objective yellow is caught")
	_check(not (_hex(Color("#22D3EE")) in ALLOWED), "guard: a player color is not allowed")

	# Critère 17 : focus existe, diffère de normal ET de disabled, et pas par la couleur seule.
	for type in FOCUS_TYPES:
		var focus := theme.get_stylebox("focus", type) if theme.has_stylebox("focus", type) else null
		_check(focus is StyleBoxFlat, "%s has a focus StyleBoxFlat" % type)
		if not (focus is StyleBoxFlat):
			continue
		for other_name in ["normal", "disabled"]:
			if not theme.has_stylebox(other_name, type):
				continue  # Pas d'état « disabled » pour ce type : seul normal est comparé.
			var other := theme.get_stylebox(other_name, type)
			_check(other is StyleBoxFlat, "%s/%s is a StyleBoxFlat" % [type, other_name])
			if other is StyleBoxFlat:
				_check(
					focus.border_width_left > other.border_width_left,
					"%s focus bar (%d) is not thicker than %s (%d): focus relies on color alone"
					% [type, focus.border_width_left, other_name, other.border_width_left]
				)
	_check(theme.has_stylebox("normal", "Button") and theme.has_stylebox("disabled", "Button"), "Button has normal and disabled")
	for state in ["normal", "hover", "pressed", "disabled", "focus"]:
		_check(theme.has_stylebox(state, "Button"), "Button style %s exists" % state)
	_check(theme.has_color("font_focus_color", "Button"), "Button focus font color")

	# Champ sélectionné : la barre des boutons et un cadre blanc à la place du gris (P). Le style
	# « focus » est dessiné par-dessus « normal » : il ne peint pas le centre. Le blanc pur du texte est réservé à la sélection,
	# qu'un thème ne sait pas donner au texte d'un champ.
	var field := theme.get_stylebox("focus", "LineEdit") as StyleBoxFlat
	var button := theme.get_stylebox("focus", "Button") as StyleBoxFlat
	var rest := theme.get_stylebox("normal", "LineEdit") as StyleBoxFlat
	_check(field.border_width_left == button.border_width_left, "field bar %d is not the button bar %d"
			% [field.border_width_left, button.border_width_left])
	_check(field.border_color == button.border_color, "the field bar has the colour of the button bar")
	_check(field.border_width_top == rest.border_width_top and field.border_width_right == rest.border_width_right
			and field.border_width_bottom == rest.border_width_bottom, "the white frame covers the gray one")
	_check(not field.draw_center, "the focus box of a field does not paint over it")
	_check(rest.border_width_top > 0 and rest.border_width_right > 0 and rest.border_width_bottom > 0
			and rest.border_width_left > 0 and rest.border_color == MenuTheme.BORDER, "a field has a gray frame")
	_check(theme.get_color("font_color", "LineEdit") == MenuTheme.TEXT, "typed text is the plain text colour")
	_check(theme.get_color("font_placeholder_color", "LineEdit") != theme.get_color("font_color", "LineEdit"),
			"the placeholder differs from typed text")

	# Critère 18 : une police, la police de repli, posée explicitement.
	var font := theme.default_font
	_check(font != null, "default_font is set")
	_check(font == ThemeDB.fallback_font, "default_font is the Godot fallback font")
	if font != null:
		for ch in GLYPHS:
			_check(font.has_char(ch.unicode_at(0)), "font has no glyph for %s" % ch)
		_check(not font.has_char(0x24B6), "expected: circled A absent (help bar stays text)")

	# Taille : posée explicitement et au-dessus du minimum ; aucune taille de type plus petite.
	_check(theme.default_font_size >= MIN_FONT_SIZE, "default font size %d < %d" % [theme.default_font_size, MIN_FONT_SIZE])
	for type in theme.get_font_size_type_list():
		for name in theme.get_font_size_list(type):
			_check(theme.get_font_size(name, type) >= MIN_FONT_SIZE, "font size %s/%s below minimum" % [type, name])
	for type in theme.get_font_type_list():
		for name in theme.get_font_list(type):
			_check(theme.get_font(name, type) == font, "font %s/%s is not the theme font" % [type, name])

	_no_stray_colors()

	if _failed:
		printerr("menu theme test FAILED")
	else:
		print("menu theme test ok: %d colors, font size %d" % [colors.size(), theme.default_font_size])


## Spec 008 task 15: the screens and widgets take their colours from the theme (or the bridge, for
## the player colour). A colour literal outside the theme is refused, except the three bands of
## the language flag (a flag, not a colour with a meaning in the game).
const COLOR_LITERAL_ALLOWED := ["res://menus/menu_theme.gd", "res://menus/menu_flag.gd"]


func _no_stray_colors() -> void:
	var regex := RegEx.create_from_string('Color\\(|"#[0-9A-Fa-f]{6}"')
	var scanned := 0
	for path in _menu_files("res://menus"):
		scanned += 1
		if path in COLOR_LITERAL_ALLOWED:
			continue
		_check(regex.search(FileAccess.get_file_as_string(path)) == null,
				"%s holds a colour literal: use a MenuTheme constant" % path)
	_check(scanned >= 10, "colour scan found the menu files (%d)" % scanned)
	# The test bites: the flag does hold literals.
	_check(regex.search(FileAccess.get_file_as_string("res://menus/menu_flag.gd")) != null,
			"guard: the colour scan sees the flag literals")


func _menu_files(dir: String) -> Array[String]:
	var out: Array[String] = []
	for file in DirAccess.get_files_at(dir):
		if file.get_extension() in ["gd", "tscn"]:
			out.append(dir + "/" + file)
	for sub in DirAccess.get_directories_at(dir):
		out.append_array(_menu_files(dir + "/" + sub))
	return out
