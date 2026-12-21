# 0016 — Plan B réseau : critères de bascule et esquisse

> **Nom du jeu (Hugo, 20/12/2026)** : le « Roi de la plateforme » s'appelle désormais **« Last Stand »**. Les nouvelles phrases disent « Last Stand » ; les anciennes gardent « Roi ».

- Statut : Proposé (écrit en autonomie le 19 décembre 2026). **Mise à jour du 20 décembre 2026 : Hugo a répondu aux questions pour Hugo n° 1 à 10 de cet ADR (réponses 22 à 25 et 27 à 32 du PDF « Questions pour Hugo ») et validé les seuils.** La bascule vers le plan B se décide toujours après la soirée de test ; Tom n'a pas encore relu cet ADR.
- Date : 2026-12-19 (mis à jour le 2026-12-20, puis le 2026-12-21 avec les mesures sur Last Stand)
- Décideurs : Hugo et Tom ensemble (spec 006, critère 40, questions H13 et T6)

## Contexte

Le GDD laisse la classe C ouverte : « À trancher : rollback à 8 joueurs, ou hôte qui fait autorité avec prédiction locale » (p. 27), avec le risque « Groupe à 8 trop lourd en rollback » (p. 30). Le comparatif recommande le rollback aussi pour les groupes, « un seul modèle réseau pour tout le jeu, c'est moins de code et moins de bugs » (p. 2), nomme le point faible (« plus il y a de joueurs, plus il y a de corrections visibles quand une connexion est mauvaise », p. 3) et prévoit le repli : « si les tests à 8 échouent, seule la classe C passe à un hôte qui fait autorité. La simulation reste la même, seule la couche réseau change » (p. 3 ; risque « Rollback à 8 trop instable », p. 4). Le jalon 4 est fini quand le Roi « tourne à 8 en ligne sans lag gênant », avec une « première vraie soirée test, décision sur le plan B réseau si besoin » (Équipe, outils et jalons, p. 3). L'ADR 0001 a retenu GGRS ; les ADR 0010 et 0014 ont écrit la session.

Trois faits mettent le plan B sur la table. Aucun ne vient d'une soirée.

1. **Le plus lent des 7 arrête tout le groupe.** L'image confirmée de GGRS est le minimum sur tous les joueurs (ADR 0014, contexte). Un seul pair en retard remplit la fenêtre de prédiction (8 images, 133 ms) des 8 machines : c'est la pause. « Celui qui a le pire ping fixe la quantité de rollback pour tout le monde » (`docs/recherches-2026-12.md`).
2. **Une déconnexion finit la partie de tous.** L'expérience de la tâche 6 (`docs/specs/006-experience-deconnexion.md`) montre qu'avec GGRS 0.13.0, continuer à N après une déconnexion fait paniquer GGRS chez les survivants dès que leurs liens n'ont pas la même latence, et à coup sûr quand un seul lien est coupé. Décision de Tom du 19 décembre 2026 (note datée de l'ADR 0014 et `docs/decisions-jour.md`, PR 80) : à N joueurs, une déconnexion finit la session pour tout le groupe. Une soirée à 8 s'arrête donc pour un seul départ. Le GDD demande autre chose : « Un joueur déconnecté est remplacé par un bot le temps du jeu, et les autres choisissent de faire une pause jusqu'à son retour ou de continuer sans lui » (p. 3). **Hugo a tranché le 20/12/2026 (réponses 22 et 24) : le bot reprend le stickman tout de suite, vote de pause de 60 s au plus, la manche continue, aucune pénalité pour celui qui part ; arrêter la partie pour tous n'est toléré que dans le prototype.**
3. **Un maillage de 28 liens.** Chaque machine parle aux 7 autres, sans relais des entrées. La partie ne démarre que si les 28 liens se synchronisent (délai maximal de 30 s, spec 006, critère 26). Un seul lien coupé entre deux joueurs suffit à finir la partie des 8. Le relais Steam n'a jamais porté plus de 2 PC chez nous.

**Ce qui est mesuré sur Last Stand** (tâche 23, 21 décembre 2026, `crates/sb_net/tests/group_measures.rs` et `rollback_cost.rs`). Règles finales, entrées d'un pilote qui joue la manche ; réseau simulé en mémoire ; 8 joueurs, 3 600 pas, 2 images de délai, 8 de prédiction ; release. Médiane de 20 tirages du réseau, avec le minimum et le maximum. Aucune erreur ni désynchronisation.

| Profil (ping calculé, moyenne ; perte) | Attente, pire machine | Pas rejoués/s, moyenne des 8 machines | Profondeur max | Plus longue attente, en images | Débit envoyé, pire machine |
|---|---|---|---|---|---|
| bon (67 à 100 ms, 83 ; 1 %) | 0,02 % (0 à 0,05) | 40 (34 à 57) | 7 | 1 (0 à 2) | 44 ko/s |
| moyen (133 à 200 ms, 167 ; 2 %) | 0,6 % (0,4 à 1,9) | 137 (134 à 142) | 7 | 21 (12 à 69) | 51 ko/s |
| mauvais (233 à 333 ms, 283 ; 5 %) | **14 %** (13,7 à 15,5) | 239 (238 à 241) | 7 | 53 (39 à 117) | 58 ko/s |

**Le ping des profils est une plage, pas un chiffre.** Le retard à sens unique est de 33, 67 et 117 ms au minimum ; la gigue ne fait qu'y ajouter 0 à 1, 2 ou 3 images, tirées également. À sens unique : 33 à 50, 67 à 100 et 117 à 167 ms.

**Avec le conseil d'attente de GGRS, comme en jeu.** Le jeu saute des pas quand GGRS le conseille (`skip_frames`) ; le tableau ci-dessus ne le fait pas, et ses machines partent ensemble. Mêmes 20 tirages, pas sautés comptés dans l'attente de la pire machine :

| Profil | Sans conseil, ensemble | Sans conseil, une machine part 20 images après | Avec conseil, ensemble | Avec conseil, une machine part 20 images après |
|---|---|---|---|---|
| bon | 0,02 % (0 à 0,05) | 0,46 % (0,41 à 0,49) | 0,02 % (0 à 0,08) | 0,60 % (0,52 à 0,66) |
| moyen | 0,6 % (0,4 à 1,9) | 1,0 % (0,7 à 2,0) | 0,7 % (0,4 à 2,4) | 1,0 % (0,7 à 2,6) |
| mauvais | 14,2 % (13,7 à 15,5) | 14,3 % (14,0 à 15,3) | 14,3 % (13,8 à 16,0) | 14,5 % (14,1 à 16,0) |

Le départ décalé coûte une attente d'environ 16 images, une seule fois ; le conseil ajoute peu. Sur « bon », 1 % tient encore ; sur « moyen », la médiane est déjà à la limite de 1 %.

Le débit vient d'exécutions à 60 images par seconde, sur un seul tirage : elles donnent 0 %, 0,5 % et 14 % d'attente sans conseil, 0,6 %, 1,5 % et 14 % avec conseil et départ décalé. La plus longue attente y est de 0, 0,2 et 0,6 s, puis de 0,3, 0,4 et 0,6 s. Sur 20 tirages, elle peut dépasser une seconde (60 images), même sur « moyen » ; hors rythme réel, elle est un peu surestimée. Rollback complet de Last Stand à 8 : 12,8 µs (médiane de 30 exécutions, de 12,3 à 18,7) ; image sans rollback : 1,7 µs. Limite : 2 ms. Le PC compilait autre chose pendant les mesures : les durées sont un peu gonflées, les comptes ne le sont pas.

Deux choses changent par rapport aux mesures du 19 décembre :

- **Les 14 % de « mauvais » sont réels.** Le conducteur de test comptait un blocage de 200 ms pour 200 appels au lieu d'une douzaine ; il est corrigé, et la surestimation n'était que de 17 au lieu de 14 %. À 283 ms de ping moyen (233 à 333) et 5 % de perte, le rollback à 8 attend trop, près de trois fois le maximum de 5 %.
- **Les en-têtes pèsent deux fois plus que prévu ici.** Chaque machine envoie environ 940 messages par seconde (deux par image et par pair, plus les rapports de GGRS), pas 420 ; l'essai à 8 instances du 19 décembre en montrait déjà 950. En-têtes UDP/IPv4 compris, soit environ 26 ko/s de plus (calcul), les trois profils passent les 64 Kio/s : environ 69, 75 et 82 Kio/s. Sans en-têtes, tous restent dessous.

**Mesures du 19 décembre, sur le bac à sable** (PR 79, chiffres de `docs/decisions-jour.md`), gardées pour comparer ; une seule exécution en release.

| Profil (retard minimal à sens unique, perte) | Appels sans nouveau pas (fenêtre pleine) | Pas rejoués/s par machine | Profondeur max | Débit envoyé par machine |
|---|---|---|---|---|
| bon (33 ms, 1 %) | 0 % | 58 (pire machine 118) | 6 | 43 ko/s |
| moyen (67 ms, 2 %) | 0,4 % (pire 0,5 %) | 167 (pire 230) | 7 | 51 ko/s |
| mauvais (117 ms, 5 %) | 15 à 17 %, surestimé par le conducteur de test (14 % après correction) | 290 | 7 | 58 ko/s |

Rollback complet du bac à sable à 8 (1 chargement, 8 sauvegardes, 9 pas) : 11 µs. Image sans rollback : 1,5 µs. Le débit compte les octets sérialisés, sans en-têtes UDP ni Steam. Face à l'alerte de 150 ms de l'Étude game feel (p. 3) : « bon » est toujours dessous, « moyen » est à cheval et **au-dessus en moyenne** (167 ms), « mauvais » toujours au-dessus. Un lien « moyen » serait donc le plus souvent hors du périmètre de Hugo.

**Limites de ces mesures.** Elles sont faites pour comparer, pas pour prédire la soirée :

- pertes indépendantes d'un message à l'autre, sans rafales : un vrai wifi perd souvent par paquets, ce qui peut allonger les pauses ;
- 56 liens identiques (28 paires, deux sens) : jamais un seul mauvais lien ;
- aucune dérive d'horloge : toutes les machines vont exactement au même rythme, seul le départ peut être décalé ;
- jamais deux pas dus dans une image, donc aucun pas abandonné (`dropped_steps`) ;
- la CI ne vérifie qu'un tirage du réseau par profil. Pour refaire les 20 tirages (9 min sur un PC occupé) : `cargo test --release -p sb_net --test group_measures over_20_draws -- --ignored --nocapture`. Les relances de GGRS suivent l'horloge réelle : les chiffres bougent un peu d'une fois à l'autre.

**Jamais mesuré** : Last Stand en ligne avec des joueurs, le vrai ping, la gigue et la perte entre joueurs, le relais Steam à plus de 2 pairs, plus de 2 PC, le ressenti.

Pourquoi maintenant : la spec 006 veut cet ADR **avant** la soirée, pour que la décision soit prête (T6). Le lobby du jalon 6, chaque jeu de classe C et le test FPS de l'ADR 0004 (« en rollback à 8 ») s'appuient sur ce choix.

## Décision (proposée)

**1. Ce que cet ADR fait.** Il fixe quoi relever à la soirée, propose des seuils, dit qui décide, et esquisse le plan B. Il ne décide pas la bascule, ne valide aucun seuil et n'écrit aucun code. Le plan B, s'il est retenu, aura son propre ADR et sa spec.

**2. Grandeurs à relever, par partie et par machine.** Le relevé des compteurs de session (`crates/sb_net/src/counters.rs`, critère 27 : un compteur par ligne, emplacements seulement) donne les six premières. Les autres se notent à la main : lu le 19 décembre 2026, le relevé ne porte ni l'état final de la session, ni sa durée, ni le nombre de pauses.

| # | Grandeur | D'où elle vient |
|---|---|---|
| G1 | Part d'attente | attente = `blocked_calls + skipped_steps + dropped_steps` ; part = attente / (`new_steps` + attente). `skipped_steps` : pas sautés sur conseil de GGRS ; `dropped_steps` : pas abandonnés dans l'image après un appel bloqué. La part sautée se lit aussi seule. Un relevé sans ces deux lignes sous-estime l'attente |
| G2 | Plus longue pause | `longest_wait_ms`, `longest_wait_calls` |
| G3 | Pauses signalées | somme des `peerN.interruptions` (silence d'un pair pendant le délai d'interruption, 1 s). Le nombre d'accrocs visibles par manche n'est pas dans le relevé : la personne qui note le compte |
| G4 | Pas rejoués | `replayed_steps / (new_steps / 60)` par seconde ; `rollbacks` ; `deepest_rollback` |
| G5 | Ping | `peerN.last_ping_ms` et `peerN.max_ping_ms`, sur les deux bouts de chaque lien ; le relevé n'a pas de moyenne. `none` : jamais mesuré. 0 entre deux PC distants : pas encore mesuré, pas un bon ping (ADR 0010) ; sur un seul PC, il peut être vrai |
| G6 | Débit envoyé | somme des `peerN.sent_bytes` / durée de la partie, sans en-têtes |
| G7 | Désynchronisations | écran d'erreur, à la main : partie, pas |
| G8 | Parties arrêtées par une déconnexion | à la main : partie, pas, départ voulu (test du critère 40) ou subi |
| G9 | Lancements | à la main : temps de synchronisation à 8, lancements qui échouent au délai de 30 s |
| G10 | Les questions | « qu'est-ce qui était fun, qu'est-ce qui était frustrant, est-ce qu'on relance ? » (Équipe, outils et jalons, p. 2), **plus la question « as-tu senti du lag ? »** (Hugo, 20/12, réponse 32), plus le nombre de joueurs qui citent d'eux-mêmes le lag, une pause, une téléportation ou une partie coupée, et qui disent « c'est du hasard » (Étude game feel, p. 3, point 4) |

Les 8 relevés d'une même partie se lisent ensemble : une attente peut ne toucher qu'une machine.

**3. Seuils.** Hugo a validé ou fixé les seuils le 20/12/2026 (réponses 23 et 25, marquées « Hugo, 20/12 » ci-dessous) ; Tom doit encore les relire (T6). « Tient » : le rollback passe sur ce point. « Pèse pour la bascule » : un argument, pas un déclencheur. Les seuils que Hugo n'a pas touchés restent des hypothèses.

| # | Grandeur | Tient si (hypothèse) | Pèse pour la bascule si (hypothèse) | D'où vient le chiffre |
|---|---|---|---|---|
| S1 | G7, désynchronisation | 0 sur toute la soirée | — : c'est un bogue, on corrige et on refait la soirée | Critère 40 de la spec 006 ; ADR 0002 (jamais de reprise sur un état douteux) |
| S2 | G1, part d'attente, pings habituels sous 150 ms (jugés comme en S4) | 1 % au plus sur chaque machine (environ 0,7 s sur une manche de 70 s) (Hugo, 20/12, réponse 23 : « 1 % d'attente ») | plus de 5 % sur une machine (environ 3,5 s par manche) (Hugo, 20/12 : « 5 % au maximum ») | Limites du critère 24 de la spec 006, qui fixe 1 % pour le profil « bon » et 5 % pour « moyen » ; **Hugo les a confirmées comme seuils de jugement.** Mesure sur Last Stand en mémoire, pire machine : 0,02 % (« bon »), 0,6 % (« moyen », 1,9 % au pire tirage), 14 % (« mauvais ») ; avec le conseil de GGRS et un départ décalé, 0,6 %, 1,0 % (2,6 %) et 14,5 %. « Moyen » est à 167 ms de ping moyen, déjà au-dessus du périmètre. Manche de 70 s : spec 006, critère 7 |
| S3 | G2 et G3, accrocs visibles, hors départ réel, pings habituels sous 150 ms | **au plus 1 accroc visible par manche** (Hugo, 20/12, réponse 23 ; remplace « aucune ») | plus de 1 accroc visible par manche (Hugo, 20/12) | « 1 accroc par manche » est de Hugo. **La durée d'une seconde ne l'est pas** : elle vient du signal d'interruption, le moment où le jeu affiche qu'il attend un joueur (ADR 0010, point 3 ; ADR 0014, point 1). Un accroc plus court peut se voir. Le nombre par manche vient de la personne qui note ; `longest_wait_ms` ne donne que la plus longue attente de la partie |
| S4 | G5, ping | **ping maximal de 150 ms** (Hugo, 20/12, réponse 23) : sert de périmètre à S2 et S3. **Un joueur à plus de 150 ms n'est pas compté pour juger le lag et il est seulement averti, jamais refusé** (Hugo, 20/12, réponse 25) | pas de chiffre pour « trop de parties avec un lien au-dessus » (reste ouvert) | « un avertissement si un joueur dépasse environ 150 ms » (Étude game feel, p. 3) ; « Alerte dans le lobby au-delà de 150 ms de ping » (GDD, p. 4). En mémoire, attente de 0,02 % à 83 ms de ping moyen, 0,6 % à 167 ms, 14 % à 283 ms : la mesure ne montre pas de cassure à 150 ms, elle la situe entre 167 et 283 ms (la perte monte aussi, de 2 à 5 %). **Un seul pic ne met personne hors périmètre** : on regarde le dernier ping de ses 7 liens, vu des deux bouts, sur plusieurs parties |
| S5 | G4 et G10, corrections visibles | personne ne dit « c'est du hasard » ni ne cite une téléportation ; **moins de 2 joueurs sur 8 citent du lag** (Hugo, 20/12, réponse 23) | **2 joueurs sur 8 ou plus citent du lag : ce n'est pas jouable** (Hugo, 20/12). Pas de chiffre pour les pas rejoués par seconde : aucun lien connu avec le ressenti | « Personne dans le groupe ne dit "c'est du hasard" après un Roi de la plateforme » (Étude game feel, p. 3, point 4). 40 à 239 pas rejoués/s mesurés sur Last Stand : à comparer, pas à juger seuls |
| S6 | Coût du pas (critère 28, refait sur Last Stand le 21/12) | médiane sous 2 ms | au-dessus de 2 ms | Limite du critère 28 (T5). Mesure : 13 µs sur Last Stand, environ 150 fois sous la limite (0,15 ms en debug). Le calcul n'est pas un argument aujourd'hui |
| S7 | G6, débit | 64 Kio/s au plus par machine | pas seul : valeur de surveillance | Limite (H) du critère 28. Mesure sur Last Stand : 44 à 58 ko/s sans en-têtes, sous la limite (65,5 ko/s). Environ 940 messages par seconde et par machine ajoutent environ 26 ko/s d'en-têtes UDP/IPv4 (calcul) : avec eux, les trois profils passent la limite. En-tête du relais Steam inconnu |
| S8 | G8, partie arrêtée par un départ subi | aucune hors prototype (Hugo, 20/12, réponse 22 e : l'arrêt pour tous n'est toléré que dans le prototype ; réponse 24 : la manche continue avec le bot) | toute partie coupée après le prototype | Le GDD veut que la partie continue (p. 3). Toute partie coupée est un écart au GDD |
| S9 | G9, lancement à 8 | chaque lancement se synchronise sous 30 s | pas de chiffre | 30 s : délai maximal (P) du critère 26 |

**4. Lecture proposée.** La décision tient en deux questions. La seconde n'a pas besoin de la soirée.

- **Le rollback à 8 est-il jouable ?** S2 à S5 et S9 : seule la soirée le dit.
- **Finir la partie de tous quand un joueur part est-il acceptable ?** Le fait est connu depuis la tâche 6. **Réponse de Hugo (20/12, réponse 22 e) : seulement dans le prototype.** La colonne « Fin pour tous acceptable » ne vaut donc que pour le prototype ; ensuite c'est « refusée » : bot, manche qui continue.

| | Fin pour tous acceptable | Fin pour tous refusée |
|---|---|---|
| Rollback jouable | Rester en rollback (option 2 plus bas) | Copie corrigée de GGRS (option 1) ou plan B |
| Rollback pas jouable | Réglages (option 4), puis plan B | Plan B |

Deux cas que la première question laisse ouverts :

- **S2 entre 1 % et 5 % sur une machine** : ni « tient » ni « pèse ». S3 et S5 tranchent. S'ils tiennent, le rollback est jouable, et l'on essaie quand même un réglage (option 4). Si l'un des deux rate, il n'est pas jouable.
- **S5 raté seul** (S2 et S3 tiennent) : pas jouable en l'état (Hugo, réponse 23). La gêne vient alors des corrections, pas des attentes : réglages d'abord (option 4), puis une soirée courte. Encore raté : Hugo et Tom décident du plan B en sachant qu'il garde la prédiction locale, donc ces corrections.

**5. Qui décide, et quand.**

- Avant la soirée : Hugo a validé les seuils le 20/12/2026 (réponses 23 et 25) ; Tom relit cet ADR. Hugo était indisponible jusqu'au lundi 21 décembre 2026 (`CLAUDE.md`) ; ses réponses sont arrivées avant.
- Paliers : 2 PC, puis 3 ou 4 PC (critère 39). Leurs relevés donnent un premier signal, pas la décision.
- Après la soirée à 8 (critère 40) : Hugo et Tom décident ensemble, sur les 8 relevés et les trois questions. La décision s'écrit dans `docs/decisions-jour.md` et dans cet ADR, qui passe alors à Accepté (on reste en rollback) ou est complété par l'ADR du plan B.
- La soirée attend le Last Stand ; ses règles sont tranchées par Hugo depuis le 20/12 (spec 006). Voir la question Tom 3.
- **Hôte du plan B (Hugo, 20/12, réponse 28)** : le rôle de l'hôte tourne à chaque manche, pour être « le plus équitable possible ». Cela retient l'option B de la question 6 ci-dessous.

**6. Esquisse du plan B** (à préciser par son ADR ; aucun nom n'est fixé).

*Ce qui change : `sb_net` seulement, et pour la classe C seulement.*

- **Une étoile au lieu d'un maillage.** Une connexion par joueur, vers l'hôte : 7 liens au lieu de 28. L'hôte est l'un des joueurs et **change à chaque manche** (Hugo, 20/12, réponse 28) : l'étoile se refait entre deux manches, ce qui demande un protocole de changement d'hôte propre, à écrire dans l'ADR du plan B. Aucun serveur : « le jeu ne peut pas payer de serveurs » (GDD, p. 28).
- **L'hôte fait autorité sur les entrées.** Chaque client envoie ses entrées à l'hôte. L'hôte fixe, pour chaque pas, l'entrée de chaque joueur, et diffuse cette suite. Il n'attend personne : une entrée qui n'est pas arrivée à temps est remplacée (dernière entrée tenue, sans appui inventé, comme `HeldPredictor`). Le joueur lent est corrigé chez lui ; les 7 autres ne s'arrêtent plus.
- **Prédiction locale.** Chaque client joue son entrée tout de suite et prédit celles des autres, puis recharge et rejoue quand la suite de l'hôte le dément : le même enchaînement sauvegarde, chargement, avance qu'aujourd'hui (ADR 0007), sans les types de GGRS. « Le tireur voit sa touche tout de suite » (Étude game feel, p. 3) reste vrai.
- **Un réglage de tolérance.** L'hôte accepte une entrée jusqu'à n pas en retard et rejoue lui-même (n grand : proche du rollback d'aujourd'hui, plus équitable) ou la date à son arrivée (n = 0 : plus simple, l'hôte est très avantagé). La valeur est à mesurer.
- **Déconnexion.** L'hôte décide seul du pas à partir duquel un absent reçoit l'entrée vide. Plus d'accord à trouver entre survivants : la partie des autres continue. Un bot (GDD, p. 3) devient possible plus tard, côté hôte.
- **GGRS** reste pour les duels (classe B) : `Session`, ses réglages et ses tests ne bougent pas. Il ne sert plus à la classe C : sa session pair à pair est un maillage par construction (ADR 0014, contexte). Synchronisation au lancement, ping, relances, conseil d'attente, délais : tout ce que GGRS fait pour nous est à écrire.
- **Transports.** Mémoire, maillage, UDP et Steam portent aujourd'hui le type `Message` de GGRS (`NonBlockingSocket<PeerId>`). Il leur faut un second type de message, ou des octets.
- **Désynchronisation.** Plus de comparaison entre pairs par GGRS. Chaque client envoie à l'hôte la somme (`checksum()`) de pas confirmés, à intervalle fixe ; l'hôte compare avec les siennes. La règle reste celle de l'ADR 0002 : arrêt. Recaler un client en lui envoyant l'état n'est pas dans l'esquisse (l'état n'a pas de format d'octets, ADR 0007).
- **Replays.** La suite d'entrées fixée par l'hôte est exactement ce qu'un replay enregistre (graine et entrées, ADR 0008). Chaque machine enregistre les pas confirmés, comme avec `take_confirmed`. Le replay ne s'arrête plus à une déconnexion.

*Ce qui ne change pas.* `sb_sim`, le contrat `MiniGame`, le déterminisme et ses garde-fous, le format des replays, `RoomPairing`, le Sabre et les duels. Le pont ne voit pas GGRS aujourd'hui (aucune mention de `ggrs` dans `crates/sb_godot/src`) : il garde le même vocabulaire d'état (synchronisation, en jeu, interrompu, déconnecté). Godot ne change que ses textes.

*Ordre de grandeur du travail* (estimation de l'architecte, sans spec). 15 à 20 tâches d'une demi-journée sans migration d'hôte : protocole et ADR, transports, session de l'hôte, session du client, synchronisation et horloge, déconnexion, désynchronisation, compteurs, tests en mémoire à 8 (les mêmes profils que la tâche 23), pont et textes, essais à la main. La piste réseau de la spec 006 en compte une dizaine, en s'appuyant sur GGRS. La migration d'hôte ajoute 4 à 6 tâches et son propre ADR.

*Ce que le plan B coûte au jeu.*

- **Équité.** L'hôte a zéro ping : ses entrées ne sont jamais remplacées, les autres le sont selon leur lien. Hugo accepte cet avantage si l'hôte change à chaque manche (réponse 28), ce qui le répartit sur les manches mais ne le supprime pas dans une manche. « Un modèle à hôte est plus simple mais moins équitable » (GDD, p. 27), dans un jeu où « le skill décide » (p. 1) et qui n'a que le mode classé.
- **L'hôte devient le point faible.** Son lien et sa machine comptent pour tous. Deux clients se voient à travers lui : deux trajets au lieu d'un, donc plus de corrections entre eux qu'en maillage.
- **Départ de l'hôte.** **Hugo (20/12, réponse 29) : terminer la manche suffit pour commencer ; la migration d'hôte n'est pas exigée dans la première version.** Sans migration, il finit la partie de tous : un joueur sur 8 au lieu de n'importe lequel (la manche suivante aurait de toute façon un nouvel hôte, réponse 28). Cela tient avec le principe de Hugo (réponse 22) seulement pour le prototype : à terme le bot reprend aussi le rôle de l'hôte. Avec migration, les survivants doivent s'entendre sur le dernier pas confirmé : le problème d'accord de la tâche 6 revient, dans un protocole à nous, et seulement quand l'hôte part. Le GDD écrit, pour le lobby : « Si l'hôte quitte, un nouvel hôte prend le relais et l'ancien peut revenir » (p. 3).
- **Un seul modèle réseau perdu.** Deux sessions à maintenir et à tester (comparatif, p. 2), et chaque jeu de classe C à essayer sur la seconde. Hugo veut un plan B jeu par jeu (réponse 30) : deux modèles peuvent donc coexister dans la même classe C, et la soirée choisit le modèle par jeu.
- **Du temps.** Le jalon 4 n'est pas « fini » tant que la session de l'hôte n'a pas passé sa propre soirée.

## Options intermédiaires

Aucune n'est écartée. Chacune dit ce qu'elle règle et ce qu'on perd.

1. **Copie corrigée de GGRS pour la déconnexion** (`[patch.crates-io]`). Règle : la partie des autres continue. Ne règle pas : le plus lent arrête tout le monde, les 28 liens. Coût (expérience de la tâche 6) : plus que « quelques lignes » ; il faut garder plus d'états sauvegardés ou borner l'avance d'un survivant bloqué, et accepter le rejeu de pas déjà confirmés (`ConfirmedStepReplayed`). On perd une dépendance figée et non modifiée (ADR 0002) : une copie à maintenir, ses tests à écrire, une décision d'équipe.
2. **Garder le rollback et accepter la fin de partie.** (Hugo, 20/12 : acceptable pour le prototype seulement, réponse 22 e ; c'est le rollback qu'il veut partout, réponse 27.) Rien à écrire : c'est l'état d'aujourd'hui. On perd la règle du GDD (p. 3), et n'importe quel joueur peut couper la partie des 7 autres, exprès ou non. Ce qui limite la perte : une manche du Roi dure 70 s au plus, et le lobby du jalon 6 pourrait relancer une session sans le joueur parti. La perte serait alors une manche, pas la soirée. Ce que vaut une manche coupée est une question de design (question Hugo 3).
3. **Relais des entrées par un hôte sans autorité.** Les messages de GGRS passent par un joueur qui les retransmet tels quels : une connexion par joueur, 7 liens. Règle : les 28 sessions du relais Steam, et la coupure d'un seul lien entre deux joueurs. Ne règle pas : GGRS attend toujours le plus lent, et la déconnexion finit toujours la partie. On perd le trajet direct (deux trajets entre deux clients, donc plus de rollbacks), le départ de l'hôte coupe tout le monde, et l'hôte envoie environ 7 fois plus : 49 flux au lieu de 7, soit 300 à 400 ko/s (calcul d'après 43 à 58 ko/s pour 7 flux). C'est le coût d'une étoile sans son bénéfice principal.
4. **Régler avant de basculer** (Hugo, 20/12, réponse 31 : on essaie d'abord d'autres réglages de délai) : fenêtre de prédiction plus longue (moins d'attentes, rollbacks plus profonds, donc corrections plus visibles) ou délai d'entrée plus long (moins de corrections, commandes moins vives : l'Étude game feel fixe 2 images, p. 3). Peu de code. Ne règle pas la déconnexion. Ces réglages sont ceux du Sabre, repris pour le Last Stand (spec 006) : Hugo accepte de les changer avant le plan B (question 9, réponse 31).

## Alternatives écartées

- **Décider après la soirée, sans rien écrire avant** : on perd une soirée qui relève les bons chiffres. Écartée, car sans seuils posés à l'avance on juge après coup, et les relevés manquants (G7 à G10) ne se rattrapent pas.
- **Coder le plan B tout de suite** : on perd du temps si le rollback tient. Écartée : 15 à 20 tâches sur une décision qui n'est pas prise, et le comparatif ne le prévoit que « si les tests à 8 échouent » (p. 3).
- **Décider sur le ressenti seul, sans relevé** : on perd un jugement simple. Écartée, car « lag gênant » ne dit pas si la gêne vient d'une attente (le plus lent), d'une correction (le rollback) ou d'un lien : le plan B ne soigne pas les trois de la même façon.
- **Décider sur les mesures en mémoire seules** : on perd une décision sans attendre huit PC. Écartée : ni les joueurs, ni le vrai ping, ni le relais Steam n'y sont.
- **Serveur dédié** : il règle l'équité et le départ de l'hôte. Écartée par le GDD : aucun serveur à payer (p. 28).

## Conséquences

- Facile : la soirée a une liste de choses à relever et une grille de lecture ; la décision peut se prendre en une séance. La question de la déconnexion peut être posée à Hugo sans attendre la soirée.
- Facile : si la bascule est décidée, le périmètre est borné à `sb_net`, parce que le pont et la simulation ne connaissent pas GGRS.
- Difficile : Hugo a validé les seuils le 20/12 mais Tom ne les a pas encore relus, et quelques lignes n'ont toujours pas de chiffre (S4, S5 pour les pas rejoués). Les mesures sur Last Stand viennent d'un réseau simulé en mémoire et d'un pilote, pas de joueurs.
- Facile : la feuille de route de la soirée (étapes, relevés, seuils, grille, tableaux à remplir) est dans `docs/playtests/soiree-8-last-stand.md`.
- Difficile : le relevé ne porte pas tout (G7 à G10 à la main). Une soirée sans notes ne permet pas de décider.
- À corriger ailleurs, hors de cet ADR : les critères 25 et 40 de la spec 006 disaient « les 7 autres continuent », ce que la décision de Tom du 19 décembre 2026 démentait. Mis à jour le 20/12/2026 : le bot de Hugo (réponses 22 et 24) est la règle voulue, l'arrêt pour tous reste celui du prototype.
- Si la bascule est décidée : un ADR de la session à hôte, qui complète les ADR 0010 et 0014 (Proposés). Les ADR 0001 et 0004 (Acceptés) parlent de rollback pour les jeux à 8 : ils ne sont pas modifiés ici ; le nouvel ADR dira ce qu'il remplace.
- Risque accepté : écrire une esquisse qui ne servira peut-être pas.

## Questions ouvertes

Pour Hugo :

1. (H13) Les seuils S2 (1 % et 5 % d'attente) et S3 (aucune pause d'une seconde) conviennent-ils ? Quels chiffres pour les cases vides : combien de pauses par manche, combien de joueurs sur 8 qui citent le lag ou une téléportation ?
    **Réponse de Hugo (20/12)** : (réponse 23) les seuils proposés sont ok : 1 % d'attente, 5 % au maximum. Au plus 1 accroc visible par manche. Ping maximal de 150 ms. Si 2 joueurs sur 8 ou plus citent du lag, ce n'est pas jouable. Reporté dans S2 à S5.
2. (H10) Finir la partie de tous quand un joueur part : acceptable pour un jeu de groupe, pour le prototype seulement, ou jamais ? Le GDD (p. 3) prévoit un bot, puis pause ou suite sans lui.
    **Réponse de Hugo (20/12)** : (réponse 22) le bot reprend le stickman tout de suite ; vote de pause possible, 60 s au plus ; on n'attend pas un joueur déjà éliminé ; les points gagnés par le bot comptent pour le joueur parti (Hugo) ; arrêter la partie pour tout le monde n'est toléré que dans le prototype.
3. Que vaut une manche coupée par un départ : annulée, rejouée, ou classée au dernier pas vérifié ? Que faire d'un joueur qui quitte pour annuler une manche qu'il perd ?
    **Réponse de Hugo (20/12)** : (réponse 24) la manche continue avec le bot ; aucune pénalité pour celui qui quitte : « tu quittes tant pis » (Hugo). Ce n'est ni annulée, ni rejouée, ni classée au dernier pas vérifié.
    **Réponse de Hugo (20/12, 2e série, n° 26)** : s'il reste moins de 2 humains, la manche s'arrête et le dernier humain gagne ; les autres sont classés dans l'ordre de sortie (choix B). Cela complète la réponse 24 : le bot ne tient pas la partie seul. Écrit dans la spec 006 (critère 25, tâche 25).
4. Un joueur au-dessus de 150 ms compte-t-il dans le jugement « sans lag gênant » ? Est-il seulement averti (Étude game feel, p. 3), ou peut-il être refusé ?
    **Réponse de Hugo (20/12)** : (réponse 25) un joueur à plus de 150 ms n'est pas compté pour juger le lag, et il est seulement averti (pas refusé).
5. Quand un joueur lague, que préfère le jeu : tout le monde attend (rollback), ou lui seul est corrigé (plan B) ?
    **Réponse de Hugo (20/12)** : (réponse 27) A partout (rollback). Le plan B n'est utilisé que là où A ne tient pas.
6. L'avantage de l'hôte (zéro ping) est-il acceptable en mode classé ? À quelles conditions : hôte tiré avec la graine, hôte qui change à chaque manche, hôte au meilleur ping ?
    **Réponse de Hugo (20/12)** : (réponse 28) le rôle de l'hôte tourne à chaque manche, pour être « le plus équitable possible » (option B).
7. Départ de l'hôte : la fin de la manche est-elle acceptable dans une première version du plan B, ou la migration (GDD, p. 3) est-elle exigée d'entrée ?
    **Réponse de Hugo (20/12)** : (réponse 29) terminer la manche suffit pour commencer (option A).
8. La bascule vaut-elle pour toute la classe C d'un coup, ou jeu par jeu ? Le GDD (p. 27) dit que Golf et Pétanque tolèrent plus de latence et que Mini-foot est le cas le plus dur.
    **Réponse de Hugo (20/12)** : (réponse 30) le plan B s'applique jeu par jeu (option B).
9. Peut-on changer les réglages du groupe (2 images de délai, 8 de prédiction) avant de basculer, ou sont-ils fixés comme au Sabre ?
    **Réponse de Hugo (20/12)** : (réponse 31) on essaie d'abord d'autres réglages de délai (option A).
10. Les trois questions de la soirée suffisent-elles, en comptant ce que les joueurs disent d'eux-mêmes, ou ajoute-t-on une question directe sur le lag ?
    **Réponse de Hugo (20/12)** : (réponse 32) on ajoute la question « as-tu senti du lag ? ».

Pour Tom :

1. (T6) Qui tranche en cas de désaccord entre Hugo et Tom, et la grille du point 4 convient-elle ?
2. (T5) Les limites de 2 ms, de 64 Kio/s et les trois profils restent-ils ? Le débit se juge-t-il avec ou sans en-têtes ? (21/12 : sans, tout tient ; avec, les trois profils passent les 64 Kio/s. « Moyen » est à 167 ms de ping en moyenne : faut-il un profil juste sous 150 ms ?)
3. Fait-on une soirée « réseau seul » sur le bac à sable à 8, sans attendre le Roi ? Elle donnerait G1 à G9, pas les trois questions.
4. Ajoute-t-on au relevé l'état final de la session, sa durée, le nombre de pauses et le temps de synchronisation, ou les note-t-on à la main ?
5. Les critères 25 et 40 de la spec 006 sont à réécrire après la décision sur la déconnexion : par qui, avant la soirée ? (Hugo a décidé le 20/12 : bot, réponses 22 et 24 ; les critères portent une note en ce sens, la réécriture complète suit la spec du bot, tâche 25.)
6. Ouvre-t-on l'étude d'une copie corrigée de GGRS (version figée, ADR 0002) ? Fortress Rollback, cité dans `docs/recherches-2026-12.md`, n'a pas été évalué sur ce point.
7. Si la bascule est décidée : migration d'hôte dans la première version ou non (Hugo, 20/12, réponse 29 : non, terminer la manche suffit ; l'hôte change à chaque manche, réponse 28) ? Quelle tolérance côté hôte (entrée datée à l'arrivée, ou acceptée n pas en retard) ?
8. Le test FPS de l'ADR 0004 (« en rollback à 8 ») attend-il cette décision ?
9. Le relais Steam limite-t-il le débit ou le nombre de sessions par joueur ? Non vérifié.
10. Le conducteur de test surestime le profil « mauvais » : le corrige-t-on avant la soirée, pour avoir un point de comparaison ? **Fait le 21/12** (tâche 23) : 14 % au lieu de 17 %.
