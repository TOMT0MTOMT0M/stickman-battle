extends Node
## Musique du jeu (spec 012, critère 6), autoload `Musique` : un nœud qui vit plus longtemps que
## les scènes, donc la boucle des menus ne redémarre pas d'un écran à l'autre. Trois boucles :
## menus, combat, tension (les 10 dernières secondes d'une manche ou la mort subite, paquet 38).
## Un fondu de 0,5 s va des menus au combat et du combat aux menus, un fondu court de 0,25 s va du
## combat à la tension. Chaque piste a son lecteur sur le bus `Musique` ; seule la piste en cours
## est jouée, les autres sont arrêtées une fois fondues. Rien ici ne décide d'une règle de jeu :
## la scène de partie donne la vue du match (`match_update`).
##
## Aucun fondu ne dépend de `Engine.time_scale` (`set_ignore_time_scale`) : un ralenti éventuel ne
## change pas la musique. Sans affichage (tests, serveurs : pas de carte son), les pistes ne sont
## pas jouées : un flux encore lu à la sortie serait signalé comme perdu. Le reste (piste en
## cours, nombre de démarrages) est tenu à jour pour les tests.

const BUS := &"Musique"
const TRACKS := {
	&"menu": "res://sons/musique_menu.ogg",
	&"combat": "res://sons/musique_combat.ogg",
	&"tension": "res://sons/musique_tension.ogg",
}
const FADE_S := 0.5
const TENSION_FADE_S := 0.25
## 10 dernières secondes d'une manche, à 60 pas par seconde.
const TENSION_STEPS := 600
const SILENT_DB := -60.0
## `MatchPhase` du pont : seuls le combat et l'arrêt sur image comptent pour la tension.
const PHASE_FIGHTING := 0
const PHASE_HIT_STOP := 1
const PHASE_OVER := 3

## Piste en cours (&"menu", &"combat", &"tension", ou &"" avant la première).
var current: StringName = &""
## Nombre de démarrages de piste depuis le lancement, et par piste (lus par les tests).
var starts := 0
var starts_by_track := {}

var _players := {}
var _fades := {}
var _audible := DisplayServer.get_name() != "headless"


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	_make_players()


## Les lecteurs, créés une seule fois : à l'entrée dans l'arbre, ou à la première demande si une
## scène demande une piste avant que `_ready` ait tourné (un script de test lancé dans `_init`).
func _make_players() -> void:
	if not _players.is_empty():
		return
	for track in TRACKS:
		var player := AudioStreamPlayer.new()
		player.name = "Track_%s" % track
		player.bus = BUS
		player.process_mode = Node.PROCESS_MODE_ALWAYS
		player.pitch_scale = 1.0
		var path: String = TRACKS[track]
		if ResourceLoader.exists(path):
			player.stream = load(path) as AudioStream
		add_child(player)
		_players[track] = player
		starts_by_track[track] = 0


func _exit_tree() -> void:
	for player: AudioStreamPlayer in _players.values():
		player.stop()
		player.stream = null


## Passe à la piste `track` avec un fondu de `fade` secondes. Déjà en cours : rien ne bouge (la
## boucle ne redémarre pas). Une piste inconnue est ignorée.
func play_track(track: StringName, fade := FADE_S) -> void:
	if track == current or not TRACKS.has(track):
		return
	_make_players()
	var previous := current
	current = track
	starts += 1
	starts_by_track[track] += 1
	if not _audible:
		return
	if previous != &"":
		_fade(previous, SILENT_DB, fade, true)
	var player: AudioStreamPlayer = _players[track]
	if player.stream == null:
		return
	if not player.playing:
		player.volume_db = SILENT_DB
		player.play()
	_fade(track, 0.0, fade, false)


## La vue du match, à chaque image de la partie : tension quand il reste 600 pas ou moins à la
## manche (en combat ou arrêt sur image) ou en mort subite, combat sinon (la phase `Over` aussi,
## la manche suivante comprise). Hors du Sabre (pas de manche), la scène ne l'appelle pas : la piste de combat reste.
func match_update(round_steps_left: int, sudden_death: bool, phase: int) -> void:
	var fighting := phase == PHASE_FIGHTING or phase == PHASE_HIT_STOP
	# Le match est fini : la mort subite qui vient de s'y décider ne laisse pas la tension.
	if phase == PHASE_OVER:
		play_track(&"combat", FADE_S)
	elif sudden_death or (fighting and round_steps_left <= TENSION_STEPS):
		play_track(&"tension", TENSION_FADE_S)
	else:
		play_track(&"combat", FADE_S)


## La piste est-elle chargée pour `track` (le fichier existe) ?
func has_stream(track: StringName) -> bool:
	_make_players()
	return (_players[track] as AudioStreamPlayer).stream != null


## Le flux de `track`, pour les tests (boucle).
func stream_of(track: StringName) -> AudioStream:
	_make_players()
	return (_players[track] as AudioStreamPlayer).stream


func _fade(track: StringName, to_db: float, seconds: float, stop_after: bool) -> void:
	var player: AudioStreamPlayer = _players[track]
	if _fades.has(track) and (_fades[track] as Tween).is_valid():
		(_fades[track] as Tween).kill()
	var tween := create_tween()
	tween.set_ignore_time_scale(true)
	tween.tween_property(player, "volume_db", to_db, seconds)
	if stop_after:
		tween.tween_callback(player.stop)
	_fades[track] = tween
