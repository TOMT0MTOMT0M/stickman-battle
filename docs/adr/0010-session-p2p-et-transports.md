# 0010 — Session pair à pair et transports (`sb_net`)

- Statut : Proposé (écrit en autonomie le 18 décembre 2026, à valider par Tom)
- Date : 2026-12-18
- Décideurs : Tom (tech lead)

## Contexte

L'ADR 0007 a branché GGRS sur le contrat `MiniGame` sans session ni réseau, et a laissé au jalon 3 la session P2P, le transport et le sens de `PeerId`. La fiche du Sabre fixe les réglages : 2 images de délai d'entrée, 8 images de prédiction, seules les entrées circulent, pause sur déconnexion puis forfait après 60 s, ping affiché.

Lu dans le code de `ggrs` 0.13.0 le 18 décembre 2026 : `P2PSession` prend un `NonBlockingSocket<Address>` (envoi et réception sans attente, non fiable, sans ordre) ; elle lit elle-même l'horloge (`Instant`) pour la synchronisation, les relances et les délais de déconnexion ; `advance_frame` rend `NotSynchronized` avant la fin de la poignée de main ; quand la fenêtre de prédiction est pleine, il ne rend pas d'erreur mais des requêtes sans nouvelle avance, et un même appel peut charger un état et rejouer des pas sans avancer d'image ; l'entrée locale d'une image bloquée n'est prise qu'une fois, les suivantes pour la même image sont ignorées ; `confirmed_frame()` donne la dernière image dont toutes les entrées sont reçues, et peut avancer pendant une simple réception ; `network_stats(handle).ping` donne l'aller-retour en millisecondes, et rend `NotEnoughData` pendant la première seconde ; les événements signalent interruption, reprise, déconnexion, désynchronisation et conseil d'attente.

## Décision

1. **`PeerId(u64)` reste l'adresse.** C'est un numéro opaque que chaque transport traduit : l'identifiant Steam 64 bits pour Steam (ADR 0012), un numéro de table pour les autres.
2. **Une seule enveloppe, `DuelSession<G>`** (nom indicatif, `crates/sb_net/src/session.rs`), générique sur `MiniGame`, possède le jeu et la session GGRS. Le pont ne voit jamais GGRS :
   - `poll()` : reçoit et traite les messages ;
   - `advance(local: StepInput) -> Result<Advance, NetError>` : donne l'entrée locale et exécute les requêtes par `apply_requests_observed`, la variante observée d'`apply_requests` (ADR 0007, seule porte d'entrée). `Advance` dit trois choses : si un nouveau pas a été simulé, combien de pas ont été rejoués (possible sans nouveau pas), et si GGRS a pris l'entrée locale. Tant qu'elle n'est pas prise (pas encore synchronisé, fenêtre de prédiction pleine), l'appelant garde ses appuis en attente pour ne perdre ni doubler aucun `pressed` ;
   - `game()`, `status()` (synchronisation, en jeu, interrompu avec le temps restant, déconnecté, désynchronisé), `ping_ms()`, `skip_frames()` (conseil d'attente de GGRS, que l'appelant applique en sautant des images) ;
   - `take_confirmed()` : les pas confirmés depuis le dernier appel, chacun une seule fois et dans l'ordre, avec ses entrées et la somme de l'état après ce pas. Mécanisme : `apply_requests` gagne une variante qui appelle un observateur après chaque avance, avec le numéro du pas, les entrées converties et la somme de l'état (l'ADR 0007 est précisé sur ce point, sans changer ce que fait la fonction). L'enveloppe garde ainsi les entrées et la somme de chaque pas simulé au-delà du dernier pas rendu, et les remplace à chaque resimulation. Elle retient l'image confirmée lue juste après les requêtes de chaque `advance`, jamais pendant un `poll`. Les entrées de l'image GGRS `c` produisent le pas `c + 1` : avec l'image confirmée `c`, les pas 1 à `c + 1` sont confirmés, dans la limite de `game.step()` (vérifié dans le code de `ggrs` 0.13.0 et par un test : à chaque appel bloqué par la fenêtre pleine, les pas confirmés vont exactement jusqu'à `game.step() - max_prediction + 1`). Exception du début : tant qu'aucune entrée distante n'est arrivée, l'image confirmée vaut -1 et aucun pas n'est rendu, même fenêtre pleine (GGRS compte alors l'avance depuis l'image 0). Un pas confirmé simulé de nouveau (possible à 3 joueurs ou plus, quand un pair signale une déconnexion plus ancienne) ou un trou dans les pas simulés arrête la session, comme une erreur de `apply_requests`. Le pont appelle `take_confirmed` après chaque `advance`, même sans enregistrement : le journal ne garde alors que les pas au-delà de l'image confirmée, au plus `max_prediction`, alors que les pas confirmés non pris restent en mémoire. Pas encore garanti, à la tâche 7b : après une déconnexion, `confirmed_frame()` ignore le joueur déconnecté, et les pas rendus porteraient son entrée vide à partir d'une image qui dépend de l'horloge de chaque machine ; après une désynchronisation, des pas rendus avant sa détection peuvent déjà différer. C'est la seule source d'un enregistrement de replay en ligne (ADR 0008 : « sous rollback, on ne lui donne que les pas confirmés »).
3. **Réglages** : délai d'entrée de 2 images, `max_prediction` de 8, 60 images par seconde, détection de désynchronisation active toutes les 10 images (H), délai de déconnexion de 60 s avec un signal d'interruption après 1 s (H). Une interruption remplit la fenêtre de prédiction : le jeu s'arrête de lui-même, c'est la pause de la fiche. À 60 s, GGRS déclare le joueur déconnecté : l'enveloppe passe à « déconnecté », le pont annonce le forfait. Une désynchronisation ou une erreur de `apply_requests` arrête la partie (ADR 0002) : jamais de reprise sur un état douteux.
4. **Trois transports**, chacun un `NonBlockingSocket<PeerId>` :
   - **mémoire** (`transport/memory.rs`, public pour les tests de `sb_net` et de `sb_godot`) : file entre deux bouts d'un même processus, avec retard compté en tours d'horloge avancés à la main par le test, perte et désordre tirés d'une graine. Le retard en tours produit de vraies prédictions fausses sans dépendre de l'horloge ;
   - **UDP local** (`transport/udp.rs`) : `std::net::UdpSocket` non bloquant, table `PeerId` → adresse. Sert au duel sur la boucle locale (deux fenêtres sur un PC) et aux tests ; aucune garantie hors d'un réseau de confiance ;
   - **Steam** (ADR 0012), derrière une feature.
   Les messages de GGRS sont sérialisés avec `bincode` 1.3.3, déjà verrouillé : il passe de dépendance de test à dépendance normale de `sb_net`, sans changer de version.
5. La feature `sync-send` de GGRS reste coupée : la session vit dans le fil de Godot.

## Alternatives écartées

- **Laisser `sb_godot` piloter `P2PSession` directement** : on perd une couche. Écartée, car le pont devrait connaître les requêtes, les événements et les erreurs de GGRS, et l'enregistrement des pas confirmés serait écrit côté Godot.
- **`UdpNonBlockingSocket` fourni par GGRS** : on perd du code en moins. Écartée, car son adresse est une `SocketAddr` : il faudrait deux types de session selon le transport.
- **Enregistrer le replay au premier passage, puis le corriger à chaque rollback** : on perd un enregistrement sans retard. Écartée, car l'enregistreur de `sb_replay` refuse un pas donné deux fois, et c'est voulu.
- **Faux réseau piloté par l'horloge réelle dans les tests** : on perd un test plus proche du vrai. Écartée pour le retard et la perte (tests lents et instables) ; l'UDP sur la boucle locale couvre le chemin réel.
- **Retirer le joueur déconnecté ou le remplacer par un bot** : la fiche l'exclut pour les duels (pause, puis forfait).

## Conséquences

- Facile : le même code de session sert en mémoire, en UDP et sur Steam ; le pont n'a qu'une enveloppe à appeler ; un replay en ligne ne contient que des pas confirmés.
- Difficile : la poignée de main et les relances de GGRS dépendent de l'horloge réelle, donc certains tests attendent quelques dizaines de millisecondes. Le replay s'arrête à la dernière image confirmée : les dernières images d'une partie interrompue n'y sont pas.
- Limite connue : pas de reprise après une déconnexion déclarée (GGRS ne la permet pas). Avant 60 s, la partie reprend seule.
- Risque accepté : l'UDP local n'a ni chiffrement ni contrôle de l'expéditeur au-delà de l'adresse. Il ne sort pas du prototype.
