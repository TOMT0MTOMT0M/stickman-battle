# Spec 006, tâche 6 : expérience de déconnexion à N joueurs

- Date : 2026-12-19
- Question (ADR 0014, « À prouver à la tâche 6 ») : quand un joueur sur 8 est coupé en pleine partie, les 7 autres restent-ils d'accord ?
- Tests : `crates/sb_net/tests/disconnect_experiment.rs` (bac à sable, `MemoryMesh`, 8 et 3 joueurs). Mesures : `cargo test -p sb_net --test disconnect_experiment -- --nocapture --test-threads 1`.

## Montage

`Session` finit à la première déconnexion lue : pour voir la suite, le test conduit directement les sessions P2P de GGRS 0.13.0, avec les réglages de `Session` (2 images de délai, 8 de prédiction, sommes toutes les 10 images) et `apply_requests_observed`, sans rien arrêter. `session.rs` n'a pas changé. Délai de déconnexion réduit à 1 s (signal d'interruption à 0,5 s). Une panique de GGRS est rattrapée (`catch_unwind`) et la machine n'est plus appelée. Un dernier test fait tourner la `Session` d'aujourd'hui, inchangée, sur les mêmes coupures.

Coupure au pas 240 de l'emplacement 0, partie jusqu'au pas 900. Liens « égaux » : 2 tours de retard partout, ni gigue ni perte. Liens « inégaux » : retard fixe de 0 à 4 tours selon le lien dirigé (un tour = une image ici, donc 0 à 67 ms d'écart à 60 images/s).

## Observé

| Scénario | Dernier pas reçu du coupé, par survivant | Observé |
|---|---|---|
| (a) 8 et 3 joueurs, liens égaux, coupure nette | le même partout (239) | **Accord** : entrée vide au même pas (240), mêmes entrées et sommes sur les 897 à 899 pas confirmés de chacun, aucune désynchronisation, aucun pas confirmé rejoué. Chacun lit `Disconnected` par l'événement. |
| (a) 8 joueurs, liens inégaux, coupure nette | de 234 à 241 | **GGRS panique** chez les 5 survivants qui ont reçu 2 pas ou plus de plus que le moins servi : `cannot load frame outside of prediction window` (`SyncLayer::load_frame`, un `assert!`, aussi en release). Les 2 restants (234 tous les deux) s'accordent entre eux, voient une désynchronisation au pas 240 (sommes des machines tombées), puis voient les 5 autres se taire et les déclarent déconnectées 1 s plus tard. |
| (a) 3 joueurs, liens inégaux | 237 et 239 | Même chose : le survivant à 239 panique. |
| (b) 5 % de perte sur les envois du coupé, 30 tours avant la coupure, 3 graines | égal dans 3 essais sur 3 | Accord. |
| (b) 20 %, 3 graines | inégal dans 2 essais sur 3 | Dans ces 2 essais, panique chez tous les survivants en avance de 2 pas ou plus (6 sur 7) ; le moins servi finit seul. Le compte varie d'une exécution à l'autre (pertes tirées sur des messages cadencés par l'horloge réelle) ; le test n'affirme que la règle ci-dessous. |
| (c) un seul lien coupé, A–B (8 et 3 joueurs) | sans objet | A et B se déclarent déconnectés au délai et le disent aux autres, qui étaient bloqués 17 pas plus loin : **panique chez tous les autres** (6 sur 6, 1 sur 1). A et B finissent chacun seul, l'autre en entrée vide, et ne calculent pas la même partie (désynchronisation au pas 240). Il n'y a pas « deux groupes qui jouent chacun de leur côté » (ADR 0014) : il y a deux joueurs seuls. |
| (d) 2 joueurs coupés à 3 pas d'écart, liens égaux | le même partout en local | **Dépend de l'horloge.** Accord en local (5 lancements sur 5) ; sur la CI Windows, les survivants se sont séparés en deux groupes qui ne calculent plus la même partie, sans panique. Test ignoré, à lancer à la main. |
| (e) le joueur coupé lui-même | — | Voit les 7 autres se taire, les déclare tous déconnectés (événements) au délai, finit la partie seul avec 7 entrées vides. Aucune panique. |
| `Session` d'aujourd'hui (fin à la première déconnexion), cas (a) inégal et (c) | — | Aucune panique : chaque machine finit en `Disconnected`. Mais le joueur nommé est parfois faux : après un blocage, `Session` désigne le premier pair (`blocking_slot`), pas le coupé (en (c), les 6 autres accusent l'emplacement 0 ou 1). |

Règle vérifiée dans tous les essais (`Outcome::assert_rule`) : si tous les survivants ont reçu autant d'entrées du coupé, ils s'accordent ; sinon chaque survivant qui en a reçu 2 ou plus de plus que le moins servi panique dans GGRS quand le signalement de ce dernier lui arrive. Avec exactement 1 de plus : panique ou partie différente selon qu'il avait déjà franchi la coupure de lui-même (non isolé par un test déterministe).

Temps de détection : GGRS déclare la déconnexion exactement au délai après le dernier message reçu du coupé (mesuré : 999 à 1 001 ms pour 1 s ; ce serait 10 s avec les réglages de groupe prévus, 60 s au duel). Les survivants jouent encore au plus 8 pas (fenêtre de prédiction), puis la partie est figée jusqu'au délai. Le nombre de tours n'a pas de sens (la conduite dort 1 ms par tour sans pas).

Désynchronisation : la détection de GGRS voit l'écart seulement chez ceux qui restent ; en pratique la panique arrive avant.

## Pourquoi (code de GGRS 0.13.0)

Le survivant le moins servi, A, déclare le coupé X à son dernier pas `a` et le met dans ses messages d'entrées. Chez B (dernier pas `b > a`), `update_player_disconnects` appelle `disconnect_player_at_frame(X, a)` : rejeu demandé depuis `a + 1`, mais `last_frame` de X reste `b` (l'hypothèse de l'ADR 0014 est juste sur ce point). Or B, bloqué faute des entrées de X, est à `b + 8` : charger `a + 1` sort de la fenêtre dès que `b ≥ a + 2`, et `load_frame` panique avant de rien simuler. Une coupure d'un seul lien est le cas extrême : les autres ont reçu les deux joueurs jusqu'au bout.

La `Session` d'aujourd'hui y échappe parce qu'elle n'appelle plus GGRS après l'événement `Disconnected`, et que l'appel qui le lit ne fait partir aucune entrée nouvelle (l'image était bloquée) : aucun signalement ne part. C'est une propriété de détail, gardée par le test `today_s_session_ends_on_the_first_disconnection_without_panic`.

## Conclusion

L'hypothèse de l'ADR 0014 tient, en pire : deux survivants qui ont reçu un nombre différent d'entrées du joueur coupé ne divergent pas seulement, **GGRS panique** chez celui qui en a reçu au moins 2 de plus (le processus du jeu s'arrête). Cela arrive sans aucune perte, avec de simples écarts de latence entre les liens, et à coup sûr pour la coupure d'un seul lien. Avec GGRS 0.13.0 tel quel, la politique `Continue` de l'ADR 0014 n'est pas utilisable.

## Options pour la tâche 7 (à trancher par Tom)

| Option | Ce que ça coûte |
|---|---|
| Continuer tel quel (`Continue` sur GGRS 0.13.0) | Rien à écrire, mais panique des survivants dans les cas courants (latences inégales, lien coupé). `catch_unwind` ne sauve pas la partie : l'état de GGRS est perdu. À écarter sauf preuve contraire. |
| Ramener le dernier pas au minimum par un échange entre survivants au-dessus de GGRS | Un canal à nous dans le socket (multiplexage du transport mémoire, UDP et Steam) et un protocole d'accord. Mais l'API publique ne permet ni de baisser `last_frame` ni d'empêcher `update_player_disconnects` de traiter le signalement d'un pair : je n'ai pas trouvé comment éviter la panique sans toucher GGRS. Il faudrait aussi que GGRS ne déclare jamais la déconnexion lui-même (délai infini) et que la session s'en charge entièrement. Coût élevé, faisabilité non démontrée. |
| Finir la session pour tout le groupe (`EndSession`, comportement d'aujourd'hui) | Déjà en place et observé sans panique. Une soirée à 8 s'arrête pour un seul départ (question H10 de Hugo). À corriger en tâche 7 : le joueur accusé après un blocage (`blocking_slot`, aujourd'hui le premier pair), et le texte « déconnecté » pour chacun. Repose sur un détail (aucune entrée envoyée après la déconnexion lue), gardé par un test. |
| Copie corrigée de GGRS (`[patch.crates-io]`, version figée, ADR 0002) | Plus que « quelques lignes » (ADR 0014) : baisser `last_frame` au minimum vu ne suffit pas, car le survivant en avance doit recharger un état plus vieux que sa fenêtre ; il faut aussi garder plus d'états sauvegardés (ou borner l'avance d'un survivant bloqué) et vérifier le rejeu de pas déjà confirmés (`ConfirmedStepReplayed` dans `Session`). Une copie à maintenir, des tests à écrire dans le fork, une décision d'équipe (version figée). |

Rien n'est choisi ici.

Les comptes précis de ce document (« 5 survivants sur 7 », « 2 essais sur 3 ») sont ceux d'une exécution, pas des invariants : les tests n'affirment que la règle (derniers pas égaux : accord ; écart d'au moins 2 pas : panique du survivant en avance).

Ajout après le premier passage en CI : le scénario (d) montre que même avec des liens égaux, deux déconnexions rapprochées peuvent laisser les survivants en désaccord sans panique. Des liens égaux ne suffisent donc pas à garantir l'accord.

Second ajout après la CI : le scénario (b) a contredit une fois la règle sur la CI Windows (perte de 5 %, un survivant en avance de 3 pas n'a pas paniqué). « Écart d'au moins 2 pas : panique » est donc établi pour les retards fixes du scénario (a) et la coupure d'un lien (c), mais **pas comme règle générale** : sous pertes, l'issue (panique, désaccord ou accord) dépend de l'horloge réelle. Le test (b) est ignoré lui aussi. La conclusion pratique ne change pas : avec GGRS 0.13.0 tel quel, continuer la partie après une déconnexion à N n'est pas sûr.

Troisième ajout après la CI (19 décembre 2026, PR 84) : dans le scénario (a) à liens égaux, « chacun lit `Disconnected` par l'événement » n'est pas garanti non plus. Sur la CI Windows, un survivant sur 7 a appris la déconnexion par le signalement d'un pair avant son propre événement (le délai de GGRS tombe à quelques millisecondes d'écart selon la machine). Les 7 sont restés d'accord : même pas de coupure, mêmes sommes, aucune désynchronisation ni panique. Le test n'affirme donc plus par quel chemin la déconnexion est lue ; il affirme toujours l'accord. **Conséquence pour la `Session`** (constatée à la PR 84, corrigée à la suite de la tâche 7, branche `fix/006-7-group-unread-disconnection`) : à 3 joueurs ou plus, un survivant qui reçoit le signalement d'un pair avant son propre événement s'arrêtait sur l'erreur `NetError::UnreadDisconnection` (garde-fou d'`advance`) au lieu de l'état `Disconnected`, et ce joueur aurait vu un écran d'erreur au lieu de « déconnecté ».

Correction : quand les requêtes de GGRS portent l'entrée marquée déconnectée d'un joueur dont la session n'a lu aucune déconnexion, `advance` finit la session comme si l'événement `Disconnected` de ce joueur était arrivé dans le même appel : les requêtes ne sont pas exécutées (le jeu et les pas confirmés restent ceux d'avant l'appel), l'état devient `Disconnected { slot }`, le joueur entre dans `disconnected()`, et GGRS n'est plus appelé. Plusieurs joueurs signalés au même appel : tous dans `disconnected()`, l'état nomme le plus petit emplacement (même règle que plusieurs événements lus au même appel). Le duel ne change pas : GGRS n'y déconnecte jamais un joueur sans l'événement, et le garde-fou `UnreadDisconnection` reste tel quel (même message), comme dans un groupe pour une entrée déconnectée d'un joueur déjà lu (impossible : la session n'exécute plus rien après une déconnexion lue).

Ce qui est prouvé par un test : la décision seule (fonction `unread_disconnection` de `session.rs`, testée sans réseau : groupe → fin `Disconnected` sur le bon emplacement, plusieurs signalements → plus petit emplacement, duel → garde-fou inchangé, aucune entrée déconnectée → requêtes exécutées), et son effet sur une session de groupe (`end_disconnected`, commun avec la lecture des événements : état `Disconnected` sur le plus petit emplacement, liste complète, `advance` rend `Ok` sans pas et ne touche plus au jeu). Ce qui ne l'est pas par un test de la suite : qu'une `Session` à 3 machines ou plus reçoive vraiment ce signalement avant son événement et finisse en `Disconnected`. Ce chemin suit l'horloge réelle de GGRS (son délai de déconnexion), qu'aucun test de la suite ne doit attendre.

Essai local, hors de la suite (non commité, horloge réelle) : trois `Session` sur le maillage en mémoire, A (0), B (1), C (2) ; seul C a un délai de déconnexion de GGRS à portée (1 s), A et B une heure, horloges de session à la main jamais avancées. Partie au pas, A retenu `k` tours, coupure A–C, puis personne n'est appelé pendant 1,5 s ; à la reprise, C déclare A par l'événement et son entrée suivante porte « A déconnecté » vers B, qui ne peut pas avoir d'événement à lui. Pour `k` de 3 à 8 : avant la correction, B s'arrête sur `UnreadDisconnection` (`Failed`) ; après, B finit `Disconnected { slot: 0 }`, `disconnected() == [0]`, comme C. Pour `k` de 0 à 2, GGRS panique chez C avant toute requête (« must load frame in the past ») : quand la dernière entrée connue du joueur déclaré précède d'une seule image l'image courante, GGRS 0.13.0 demande de recharger l'image courante (`disconnect_frame = last_frame + 1`). Ce défaut de GGRS est hors de portée de la `Session` (la panique naît dans `advance_frame`) ; il demande qu'une machine soit restée sans appel (gel du processus) au moins le délai de déconnexion au moment du départ. Reste à voir entre machines réelles : le relevé des compteurs d'un essai à N doit dire `state disconnected`, et non `failed`.
