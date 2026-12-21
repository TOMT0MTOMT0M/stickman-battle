extends Node
## Outil de développement (spec 006, tâche 17) : joue la VRAIE scène (main.tscn) en Last Stand local
## et écrit des images pleines pour juger l'affichage à l'œil. Ne fait partie ni du jeu ni de la
## CI. À lancer avec une fenêtre (pas --headless) :
##   godot --path godot res://tools/capture_last_stand.tscn -- --out=<dossier>
## Un pas de simulation par image (temps fixe de 1/60 s : le script appelle lui-même la boucle).
## Images : depart (8 joueurs, pas 5), annonce (palier 1 annoncé), retreci (après le palier),
## mort-subite (à 70 s), fin-de-manche (2 joueurs, un tombe : gagnant et classement).

const STEP := 1.0 / 60.0

var _main: Node
var _sim: SimDisplay
var _out := ""


func _arg(name: String, default: String) -> String:
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--%s=" % name):
			return a.substr(name.length() + 3)
	return default


func _ready() -> void:
	_out = _arg("out", "")
	DirAccess.make_dir_recursive_absolute(_out)
	_main = load("res://main.tscn").instantiate()
	add_child(_main)
	_main.set_process(false)
	_sim = _main._sim
	_main.get_node("InputReader").notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_main.silence()
	_run()


func _key(code: Key) -> void:
	for down in [true, false]:
		var ev := InputEventKey.new()
		ev.physical_keycode = code
		ev.keycode = code
		ev.pressed = down
		Input.parse_input_event(ev)
		Input.flush_buffered_events()


func _until(step: int) -> void:
	while _sim.step_count() < step:
		_main._process(STEP)
		await get_tree().process_frame


func _shot(name: String) -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	var image := get_viewport().get_texture().get_image()
	image.save_png("%s/%s.png" % [_out, name])
	print("CAPTURE %s %s step %d" % [name, image.get_size(), _sim.step_count()])


func _run() -> void:
	# `--only=fin` saute les quatre premières images (70 s de jeu en temps réel).
	if _arg("only", "") != "fin":
		_key(KEY_F8)
		await _until(5)
		await _shot("1-depart")
		await _until(570)
		await _shot("2-annonce")
		await _until(620)
		await _shot("3-retreci")
		await _until(4210)
		await _shot("4-mort-subite")
		# Retour au bac à sable (F8), puis un Last Stand à deux.
		_sim.toggle_last_stand(2)
	# Fin de manche : à deux, le joueur 1 marche hors de la plateforme.
	_sim.toggle_last_stand(2)
	_main._after_new_game()
	_sim.test_set_input(1, 0, 0, 0)
	while _sim.last_stand_hud()["banner"] == "" and _sim.step_count() < 900:
		_main._process(STEP)
		await get_tree().process_frame
	_sim.test_clear_input()
	await _until(_sim.step_count() + 30)
	await _shot("5-fin-de-manche")
	get_tree().quit()
