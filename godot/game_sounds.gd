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
	# Coup de sabre en l'air : à la place de `coup` (la vue dit lequel, comme pour la pose).
	&"plongeant": {"files": ["res://sons/plongeant.wav"], "poly": 4},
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
	# Last Stand, annonce d'un rétrécissement : provisoire, le décompte n'a pas d'autre usage (H).
	&"retrecissement": {"files": ["res://sons/decompte.wav"], "poly": 2},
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

## Plusieurs instances d'un même son dans la même image (8 sauts au même pas) : une seule est
## lancée, montée de min(3, 10 log10 n) dB, au lieu de n instances qui s'additionnent en phase.
const BURST_MAX_DB := 3.0
## Fondu d'une annonce coupée par « Partez ! ».
const CUT_FADE_S := 0.03

## Nombre d'événements de chaque son (lu par les tests), par nom de `SOUNDS` ou `voice:<clé>` pour
## une annonce demandée.
var played := {}
## Nombre de lancements réels de chaque son : un par image et par son, quel que soit le nombre
## d'événements (voir `BURST_MAX_DB`), et la dernière montée de niveau en dB.
var launches := {}
var last_boost_db := {}
## Journal des annonces jouées : {key, start, end} en secondes d'horloge de jeu (`advance`), `end`
## étant la fin de la voix, ou celle du fondu si « Partez ! » l'a coupée (lu par les tests).
var announcements: Array[Dictionary] = []
var _players := {}
var _base_db := {}
var _silent := false
var _voice_cache := {}
## Annonceur : un seul canal logique avec une file d'une place. Deux lecteurs ne servent qu'à
## laisser finir le fondu de 30 ms de l'annonce coupée pendant que « Partez ! » démarre.
var _voice_players: Array[AudioStreamPlayer] = []
var _active := 0
var _clock := 0.0
var _current := {}
var _pending := {}


func _ready() -> void:
	for sound in SOUNDS:
		var spec: Dictionary = SOUNDS[sound]
		var player := _make_player(BUS_EFFECTS, spec["poly"], spec.get("db", 0.0))
		player.name = "Sound_%s" % sound
		player.stream = _stream_of(spec["files"], spec.get("pitch", false))
		add_child(player)
		_players[sound] = player
		played[sound] = 0
		launches[sound] = 0
		_base_db[sound] = spec.get("db", 0.0)
	for i in 2:
		var voice := _make_player(BUS_ANNOUNCER, 1, 0.0)
		voice.name = "Voice_%d" % i
		add_child(voice)
		_voice_players.append(voice)
	for key in VOICES:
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


## Lance le son `sound` (un nom de `SOUNDS`) maintenant pour `count` événements de la même image :
## un seul lancement, monté de min(3, 10 log10 count) dB.
func play(sound: StringName, count := 1) -> void:
	played[sound] += count
	var boost := burst_boost_db(count)
	launches[sound] += 1
	last_boost_db[sound] = boost
	var player: AudioStreamPlayer = _players[sound]
	player.volume_db = _base_db[sound] + boost
	if player.stream != null and not _silent:
		player.play()


## Montée de niveau de `count` instances jouées d'un coup : 10 log10 n, bornée à 3 dB.
static func burst_boost_db(count: int) -> float:
	return minf(BURST_MAX_DB, 10.0 * log(float(maxi(count, 1))) / log(10.0))


## Demande l'annonce `key` (une clé de `VOICES`), dans la langue du jeu.
## - « Partez ! » part tout de suite : si une annonce est en cours, elle est fondue en 30 ms.
## - Les autres attendent la fin de l'annonce en cours ; une seule attend, la plus récente.
func speak(key: StringName) -> void:
	played["voice:%s" % key] += 1
	if _silent:
		return
	var stream := _voice(key)
	var length := stream.get_length() if stream != null else 0.0
	var request := {"key": key, "stream": stream, "length": length}
	if key == &"partez":
		_pending = {}
		_start_voice(request, true)
	elif _current.is_empty():
		_start_voice(request, false)
	else:
		_pending = request


## Fait avancer l'horloge des annonces de `delta` secondes (appelé par `main.gd` à chaque image,
## avec le même `delta` que la simulation) : une annonce finie laisse sa place à celle qui attend.
func advance(delta: float) -> void:
	_clock += delta
	if not _current.is_empty() and _clock >= _current["end"]:
		_current = {}
		if not _pending.is_empty():
			var next := _pending
			_pending = {}
			_start_voice(next, false)


## Une partie neuve : plus d'annonce en cours ni en attente (le journal reste, pour les tests).
func reset_announcer() -> void:
	_current = {}
	_pending = {}


func _start_voice(request: Dictionary, cut: bool) -> void:
	if cut and not _current.is_empty():
		# The announcement in progress fades out on its own player, the new one starts on the other.
		var old := _voice_players[_active]
		var fade := create_tween()
		fade.set_ignore_time_scale(true)
		fade.tween_property(old, "volume_db", -40.0, CUT_FADE_S)
		fade.tween_callback(old.stop)
		var logged: Dictionary = announcements[-1]
		logged["end"] = _clock + CUT_FADE_S
		_active = 1 - _active
	var player := _voice_players[_active]
	player.volume_db = 0.0
	player.stream = request["stream"]
	if player.stream != null:
		player.play()
	_current = {"key": request["key"], "end": _clock + request["length"]}
	announcements.append({"key": request["key"], "start": _clock, "end": _current["end"]})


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
	for player: AudioStreamPlayer in _players.values() + _voice_players:
		player.stop()
		player.stream = null
	_voice_cache.clear()
