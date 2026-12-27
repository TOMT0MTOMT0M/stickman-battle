extends RefCounted
## Ports UDP de 127.0.0.1 réservés à ce processus, pour les tests qui donnent un numéro de port au
## jeu (il lie le socket lui-même : le test ne peut pas lui passer un port resté ouvert).
##
## Plusieurs suites tournent en même temps sur une machine. Chaque port du jeu a donc sa garde : un
## socket lié au port `+ GUARD_OFFSET`, que cet objet tient jusqu'à sa libération. Lier la garde est
## atomique et se voit des autres processus ; qui n'obtient pas la garde ne touche pas au port, même
## pour le sonder. Le système ferme les gardes d'un processus tué : aucun verrou périmé.
##
## Les deux plages sont sous les ports que le système donne pour « port 0 » (à partir de 49152 sous
## Windows, de 32768 sous Linux) : un programme qui demande un port libre n'y tombe jamais.

const FIRST := 20000
const COUNT := 5000
const GUARD_OFFSET := 5000

var _guards: Array[PacketPeerUDP] = []


## `count` ports libres distincts, à ce processus tant que cet objet vit. Un port n'est jamais rendu
## deux fois. `from` : où commencer à chercher (au hasard par défaut, pour ne pas se suivre).
func take(count: int, from: int = randi_range(FIRST, FIRST + COUNT - 1)) -> Array[int]:
	var ports: Array[int] = []
	for i in COUNT:
		if ports.size() == count:
			break
		var port := FIRST + (from - FIRST + i) % COUNT
		var guard := PacketPeerUDP.new()
		if guard.bind(port + GUARD_OFFSET, "127.0.0.1") != OK:
			continue
		# Un programme étranger aux tests peut tenir le port : il est alors laissé.
		var probe := PacketPeerUDP.new()
		if probe.bind(port, "127.0.0.1") != OK:
			continue
		probe.close()
		_guards.append(guard)
		ports.append(port)
	if ports.size() < count:
		push_error("udp_ports: only %d free ports of %d" % [ports.size(), count])
	return ports
