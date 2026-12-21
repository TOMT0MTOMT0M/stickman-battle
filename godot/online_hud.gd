extends Node2D
## Ce que la partie en ligne affiche en plus du jeu (spec 003, critères 48 et 49) : le ping en
## haut à droite, son avertissement, et le texte d'état au milieu (synchronisation, pause avant
## forfait, victoire par forfait). Tout vient de SimDisplay.online_hud()
## (crates/sb_godot/src/online_texts.rs) : ici on ne fait que placer du texte. Rien n'est dessiné
## hors d'un duel. Couleurs : texte d'interface clair et gris, couleur du joueur resté pour la
## victoire par forfait ; ni rouge-orangé (danger) ni jaune (objectif), même pour l'avertissement.

const TEXT := Color("#F2F2F2")
const DIM := Color("#8A90A0")

var sim: SimDisplay


func _draw() -> void:
	if sim == null:
		return
	var hud := sim.online_hud()
	if hud.is_empty():
		return
	var font := ThemeDB.fallback_font
	var size := get_viewport_rect().size
	# Le ping : là pendant un duel, « — » tant qu'il n'est pas connu, sauf si le joueur l'a caché
	# (option « afficher le ping », reglages.gd : affiché par défaut). L'avertissement reste.
	var settings := get_node_or_null(^"/root/Reglages")
	if settings == null or settings.get_value(&"show_ping"):
		draw_string(font, Vector2(size.x - 432.0, 44.0), hud["ping"], HORIZONTAL_ALIGNMENT_RIGHT,
				400.0, 30, DIM)
	if hud["ping_warning"]:
		draw_string(font, Vector2(size.x - 832.0, 84.0), hud["ping_warning_text"],
				HORIZONTAL_ALIGNMENT_RIGHT, 800.0, 26, TEXT)
	# Dans un groupe : le ping de chaque pair sous le ping maximal, une ligne par pair, en gris.
	var peers: String = hud.get("peers", "")
	if not peers.is_empty():
		draw_multiline_string(font, Vector2(size.x - 432.0, 176.0), peers,
				HORIZONTAL_ALIGNMENT_RIGHT, 400.0, 22, -1, DIM)
	var banner: String = hud["banner"]
	if not banner.is_empty():
		var slot: int = hud["banner_slot"]
		var color := TEXT if slot < 0 else sim.slot_color(slot)
		draw_multiline_string(font, Vector2(size.x / 2.0 - 700.0, 620.0), banner,
				HORIZONTAL_ALIGNMENT_CENTER, 1400.0, 44, -1, color)
