extends SceneTree
## L'aide `udp_ports.gd` : deux suites lancées en même temps n'ont jamais le même port, même quand
## le port est relâché entre le choix et le lancement du jeu. Chaque recherche part du même numéro :
## sans la garde, elles rendraient toutes les mêmes ports.
## Run: godot --headless --path godot --script res://tests/udp_ports_test.gd

const UdpPorts := preload("res://tests/udp_ports.gd")
const CHILD := "--take-from="
const COUNT := 8

var _failed := false


func _init() -> void:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with(CHILD):
			# L'autre suite : dit ses ports et sort.
			print("ports ", JSON.stringify(UdpPorts.new().take(COUNT, int(arg.trim_prefix(CHILD)))))
			quit(0)
			return
	_run()
	if not _failed:
		print("udp ports ok")
	quit(1 if _failed else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("udp ports test failed: ", what)
		_failed = true


func _bind(port: int) -> PacketPeerUDP:
	var socket := PacketPeerUDP.new()
	return socket if socket.bind(port, "127.0.0.1") == OK else null


func _shared(a: Array[int], b: Array[int]) -> Array[int]:
	return a.filter(func(port: int) -> bool: return port in b)


func _run() -> void:
	var mine := UdpPorts.new()
	var ports := mine.take(COUNT)
	var from := ports[0]
	_check(ports.size() == COUNT, "%d ports: %s" % [COUNT, ports])
	for port in ports:
		_check(ports.count(port) == 1, "port %d is given once" % port)
		_check(_bind(port) != null, "port %d is free for the game" % port)
	_check(_shared(ports, mine.take(COUNT, from)).is_empty(), "the same object never gives a port twice")

	# Un autre processus, pendant que les ports sont relâchés.
	var output := []
	var status := OS.execute(OS.get_executable_path(), ["--headless", "--path", ProjectSettings.globalize_path("res://"),
			"--script", "res://tests/udp_ports_test.gd", "--", CHILD + str(from)], output, true)
	var theirs: Array[int] = []
	for line: String in "".join(output).split("\n"):
		if line.begins_with("ports "):
			for port in JSON.parse_string(line.trim_prefix("ports ")):
				theirs.append(int(port))
	_check(status == 0 and theirs.size() == COUNT, "the other process takes its ports (%d): %s" % [status, output])
	_check(_shared(ports, theirs).is_empty(), "another process never gets them: %s and %s" % [ports, theirs])

	# Un port tenu par un programme étranger est laissé.
	var last := UdpPorts.new()
	var wanted: int = last.take(1, from)[0]
	var stranger := _bind(wanted)
	_check(stranger != null, "setup: a stranger holds port %d" % wanted)
	last = null
	_check(UdpPorts.new().take(1, wanted)[0] != wanted, "a port held by a stranger is left")
	stranger.close()

	# L'objet libéré rend ses ports. Une autre suite peut prendre celui-là aussitôt, à bon droit :
	# un seul port repris sur cinq essais suffit.
	var given_back := false
	for attempt in 5:
		var owner := UdpPorts.new()
		var port: int = owner.take(1)[0]
		owner = null
		given_back = given_back or UdpPorts.new().take(1, port)[0] == port
	_check(given_back, "a freed object gives its ports back")
