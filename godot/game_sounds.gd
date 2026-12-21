extends Node
## Sons de partie de la spec 012 : le sabre, le mouvement et l'annonceur. Un nœud sous `main`, un
## lecteur par son (jamais deux sons dans le même lecteur : une touche ne coupe pas un coup). Ce
## script ne décide de rien : `main.gd` lui dit quand jouer, d'après les signaux du pont (une fois
## par événement, ADR 0011). Un fichier absent donne un lecteur sans flux : rien ne joue, aucune
## erreur.
##
## Tout part dans l'image du pas qui a produit l'événement : `play` n'attend rien. Aucun lecteur
## ne dépend de `Engine.time_scale` (pas de `pitch_scale` ni de pause) : un ralenti éventuel ou
## l'arrêt sur image de la simulation ne change ni leur hauteur ni leur durée.

const BUS_EFFECTS := &"Effets"
const BUS_ANNOUNCER := &"Annonceur"
## Variation de hauteur des sons fréquents (art/elevenlabs/README.md, règle 4).
const PITCH := 1.05
const LANGUAGES: Array[String] = ["fr", "en", "es"]
const DEFAULT_LANGUAGE := "en"

## Un son : fichiers (plusieurs = variantes tirées au hasard), polyphonie, gain en dB, hauteur
## variée de +-5 %. Combat : aucune variante ni variation (README, règle 2). `max_polyphony` d'au
## moins 4 sur le combat, 8 sur le mouvement : une touche n'en coupe pas une autre.
const SOUNDS := {
	&"coup": {"files": ["res://sons/coup.wav"], "poly": 4},
	&"parade_ratee": {"files": ["res://sons/parade_ratee.wav"], "poly": 4},
	&"choc": {"files": ["res://sons/choc.wav"], "poly": 4},
	&"etourdi": {"files": ["res://sons/etourdi.wav"], "poly": 4},
	&"double_saut": {"files": ["res://sons/double_saut.wav"], "poly": 8},
	&"glissade": {"files": ["res://sons/glissade.wav"], "poly": 8},
	&"saut_mural": {"files": ["res://sons/saut_mural.wav"], "poly": 8},
	# Les pas reviennent toutes les 12 images : variantes, hauteur variée, niveau encore plus bas.
	&"pas": {"files": ["res://sons/pas_1.wav", "res://sons/pas_2.wav", "res://sons/pas_3.wav"],
			"poly": 8, "pitch": true, "db": -4.0},
	&"victoire": {"files": ["res://sons/victoire.wav"], "poly": 2},
}
## Annonces : clé -> début du nom de fichier (`annonce_<nom>_<langue>.wav`).
const VOICES := {
	&"prets": "prets",
	&"partez": "partez",
	&"ko": "ko",
	&"mort_subite": "mort_subite",
	&"victoire": "victoire",
	&"record": "record",
}

## Nombre de fois que chaque son a été lancé (lu par les tests), par nom de `SOUNDS` ou
## `voice:<clé>` pour une annonce.
var played := {}
var _players := {}
var _voices := {}
var _voice_cache := {}
var _silent := false


func _ready() -> void:
	for sound in SOUNDS:
		var spec: Dictionary = SOUNDS[sound]
		var player := _make_player(BUS_EFFECTS, spec["poly"], spec.get("db", 0.0))
		player.name = "Sound_%s" % sound
		player.stream = _stream_of(spec["files"], spec.get("pitch", false))
		add_child(player)
		_players[sound] = player
		played[sound] = 0
	# Une annonce par lecteur : « Prêts ? » n'est pas coupé par « Partez ! » (le neutre ne dure
	# que 24 pas, les annonces plus longtemps).
	for key in VOICES:
		var voice := _make_player(BUS_ANNOUNCER, 1, 0.0)
		voice.name = "Voice_%s" % key
		add_child(voice)
		_voices[key] = voice
		played["voice:%s" % key] = 0


func _make_player(bus: StringName, polyphony: int, volume_db: float) -> AudioStreamPlayer:
	var player := AudioStreamPlayer.new()
	player.bus = bus
	player.max_polyphony = polyphony
	player.volume_db = volume_db
	# Ni pause ni ralenti : le son suit l'horloge de la carte son, pas celle du jeu.
	player.process_mode = Node.PROCESS_MODE_ALWAYS
	player.pitch_scale = 1.0
	return player


## Un flux : le fichier seul, ou un tirage entre les variantes (hauteur variée si demandé). Sans
## aucun fichier, null.
static func _stream_of(files: Array, vary_pitch: bool) -> AudioStream:
	var streams: Array[AudioStream] = []
	for path: String in files:
		if ResourceLoader.exists(path):
			streams.append(load(path) as AudioStream)
	if streams.is_empty():
		return null
	if streams.size() == 1 and not vary_pitch:
		return streams[0]
	var random := AudioStreamRandomizer.new()
	random.random_pitch = PITCH if vary_pitch else 1.0
	for stream in streams:
		random.add_stream(-1, stream)
	return random


## Lance le son `sound` (un nom de `SOUNDS`) maintenant.
func play(sound: StringName) -> void:
	played[sound] += 1
	var player: AudioStreamPlayer = _players[sound]
	if player.stream != null and not _silent:
		player.play()


## Lance l'annonce `key` (une clé de `VOICES`) dans la langue du jeu.
func speak(key: StringName) -> void:
	played["voice:%s" % key] += 1
	var player: AudioStreamPlayer = _voices[key]
	if _silent:
		return
	player.stream = _voice(key)
	if player.stream != null:
		player.play()


## Langue de l'annonceur : celle du jeu si elle est connue, sinon l'anglais.
static func language() -> String:
	var code := TranslationServer.get_locale().substr(0, 2).to_lower()
	return code if code in LANGUAGES else DEFAULT_LANGUAGE


## Chemin du fichier de l'annonce `key` dans la langue `lang`.
static func voice_path(key: StringName, lang: String) -> String:
	return "res://sons/annonce_%s_%s.wav" % [VOICES[key], lang]


func _voice(key: StringName) -> AudioStream:
	var path := voice_path(key, language())
	if not _voice_cache.has(path):
		_voice_cache[path] = load(path) as AudioStream if ResourceLoader.exists(path) else null
	return _voice_cache[path]


## Retire tous les flux (tests qui ne parlent pas de son, comme `main.silence`).
func silence() -> void:
	_silent = true
	for player: AudioStreamPlayer in _players.values() + _voices.values():
		player.stop()
		player.stream = null
	_voice_cache.clear()
