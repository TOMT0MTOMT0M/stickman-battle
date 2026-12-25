# 013 — Le bot reprend le stickman d'un joueur parti

> **Statut** : proposée le 21 décembre 2026, complétée le 25 décembre 2026, à valider par Tom (réseau, contrat des mini-jeux) et par Hugo (règles). Seule la tâche 1 est faite et fusionnée (PR 140, contenue dans la PR 143) : c'est un essai, sans code de production. Le mécanisme réseau, venu d'une lecture du code, y a été **exécuté**, en mémoire et avec un arbitre joué par le test : il tient, avec les règles corrigées ci-dessous. La négociation entre machines, `Session` et Steam restent à prouver (section « Tâche 1 : résultat »). Les règles de l'éliminé encore connecté, ajoutées le 25 décembre, viennent d'une lecture de GGRS et de l'essai : **aucune n'a été exécutée** (tâches 1b et 1c). Remplit la tâche 25 de la spec 006. Décision technique : ADR 0021 (proposé).

## But

Dans un jeu de groupe, quand un joueur quitte ou perd sa connexion, un bot simple reprend son stickman et la manche continue pour les autres, sans désynchronisation ni panique. Aujourd'hui, un départ arrête la partie de tout le monde.

## Sources

- Réponses de Hugo du 20/12 (`docs/questions/2026-12-20-reponses-hugo.md`) : n° 22, 23, 24, 33, 57, 59. 2e série (`docs/questions/2026-12-20-reponses-hugo-serie2.md`) : n° 26, 39.
- GDD p. 3 (règle du joueur déconnecté) et `Fiches du prototype.pdf` p. 7, **lus à travers leurs citations** dans l'ADR 0016 et la spec 006 : les PDF n'ont pas pu être ouverts pendant l'écriture. À relire par Hugo.
- `docs/specs/006-groupe-a-8.md` (critères 9, 25, 40 ; tâches 6, 7, 21, 25 ; T10), `docs/specs/006-experience-deconnexion.md`.
- ADR 0002, 0006, 0007, 0008, 0010, 0014, 0015, 0016, 0017.
- Code lu sur `feat/006-last-stand-display` (bc63d95) : `sb_sim` (`lib.rs`, `games/last_stand.rs`), `sb_net` (`session.rs`, `rollback.rs`, `input.rs`, `counters.rs`, `transport/`), et GGRS **0.13.0**, la version figée du dépôt.
- Relecture du 25 décembre 2026, sur `main` (d6d7481), lecture seule, rien n'a été lancé : GGRS 0.13.0 dans le registre cargo local (`network/protocol.rs`, `input_queue.rs`, `sync_layer.rs`, `sessions/p2p_session.rs`), l'essai `crates/sb_net/tests/injection_experiment.rs`, `.github/workflows/ci.yml`.

**Marques.** **(Hugo, n° N)** : décidé par Hugo. **(P)** : proposition de cette spec, à confirmer. **(H)** : valeur de travail, à régler en test. **[code]** : constaté en lisant le code. **À prouver** : règle tirée d'une lecture, jamais exécutée ; la tâche qui la prouve est nommée. Le reste est de la conception.

**Pas et images.** L'image GGRS `f` porte les entrées qui font passer le jeu du pas `f` au pas `f + 1`. « Le bot reprend à l'image `f` » veut dire : le pas `f + 1` est le premier joué par le bot. Les seuils sont en images, 60 par seconde.

**Vocabulaire.** `X` : le joueur parti. `G` : l'ensemble des joueurs partis, tel qu'une machine le connaît. **Survivants** : les machines encore reliées, donc hors de `G`, éliminés compris. **Entrée réelle** : entrée décodée dans un message de la machine du joueur, jamais fabriquée par une enveloppe. `L_i` : la dernière image dont la machine `i` a reçu l'entrée réelle de `X`. **Éliminé confirmé** chez une machine : `is_active` est faux pour lui dans le dernier état confirmé de cette machine. **Délai de silence** : 3 s (P), soit 180 images.

## Ce que Hugo a décidé

| Règle | Réponse |
| --- | --- |
| Le bot reprend le stickman tout de suite, la manche continue | n° 22, 24 |
| Les points gagnés par le bot comptent pour le joueur parti | n° 22 |
| Aucune pénalité pour celui qui part | n° 24 |
| On n'attend pas un joueur déjà éliminé | n° 22 |
| Moins de 2 humains : la manche s'arrête, le dernier humain gagne, les autres sont classés dans l'ordre de sortie | série 2, n° 26 |
| « Quitter » : départ immédiat après confirmation, bot en groupe | n° 59 |
| Duel : pause de 60 s puis forfait, forfait immédiat si le joueur quitte ; jamais de bot | n° 33, 59 |
| Vote de pause en partie privée, à la majorité, 60 s au plus | n° 22, 57 |
| Arrêter la partie pour tous n'est toléré que dans le prototype | n° 22 |

## Ce que le jeu fait aujourd'hui

| Sujet | Constat | Où |
| --- | --- | --- |
| Départ dans un groupe | La session s'arrête pour tous : silence de 60 s, ou jeu bloqué 60 s. Elle n'appelle jamais `disconnect_player` | `session.rs` [code] |
| Déconnexion vue par GGRS | Chaque machine coupe `X` à sa propre dernière image, puis GGRS propage le **minimum** des images entre pairs et recule jusque-là | `p2p_session.rs`, `update_player_disconnects` [code] |
| Conséquence | Accord si tous ont reçu autant de pas de `X`. Sinon, panique de GGRS (retour hors de la fenêtre de 8 images) chez les machines qui en ont reçu au moins 2 de plus que la moins servie. Avec un seul lien coupé, panique chez toutes les autres | `006-experience-deconnexion.md` (résultats rapportés, non relancés ici) |
| Deux départs rapprochés | Accord en local, mais deux groupes divergents **sans panique** sur la CI Windows (test ignoré) | même document |
| Entrée d'un déconnecté | Entrée vide : le stickman reste debout sans rien faire | `rollback.rs` [code] |
| Éliminé | Le jeu ignore entièrement ses entrées et fige son corps, mais le réseau continue de l'attendre | `last_stand.rs`, `session.rs` [code] |
| Replay et journal | Ils gardent les entrées de chaque pas confirmé, telles que le jeu les a reçues | `rollback.rs`, ADR 0008 et 0017 [code] |

Laisser GGRS traiter la déconnexion ne convient donc pas : l'image de reprise dépendrait de ce que chaque machine a reçu.

## Choix proposés

### 1. Où vit le bot : une fonction pure de `sb_sim`, appelée comme source d'entrées (P)

Deux méthodes s'ajoutent au contrat `MiniGame`, avec une valeur par défaut :

```rust
/// Entrée que jouerait un bot à cet emplacement, d'après l'état courant.
fn bot_input(&self, slot: usize) -> StepInput { StepInput::default() }
/// Faux quand les entrées de cet emplacement ne changent plus rien (éliminé).
fn is_active(&self, slot: usize) -> bool { true }
```

`sb_net` appelle `bot_input` juste avant `advance`, sur l'état d'avant le pas, et donne le résultat au jeu à la place de l'entrée de `X`.

| Sujet | Effet |
| --- | --- |
| Déterminisme | Le bot suit les garde-fous de `sb_sim` (entiers, pas de hasard, pas d'horloge). Même état, donc même entrée ; un rollback la recalcule |
| État | Aucun champ ajouté, aucun tirage consommé : la taille et les sommes ne changent pas |
| `SIM_VERSION` | Reste à 9 : les règles et les fichiers figés ne bougent pas |
| Contrat | Le jeu ne sait pas quels emplacements sont des bots (ADR 0015, point 12, respecté). Bac à sable et Sabre gardent les valeurs par défaut |
| Replay | Il garde les entrées que le bot a jouées : format inchangé, et un replay reste juste si le bot est réglé plus tard |

Ce qu'on accepte : le replay ne dit pas quand le bot a pris la main, et deux versions du jeu dont le bot diffère se désynchronisent (question 6 pour Tom).

**Alternative sérieuse : le bot dans l'état et dans `advance`.** On perd en la rejetant un bot doté d'une mémoire et un replay qui montre la reprise. Elle coûterait un champ « bot » par emplacement, une information réseau dans la simulation, `SIM_VERSION` 10, et des replays cassés à chaque réglage du bot.

**Autre alternative : une seule machine joue le bot et envoie ses entrées.** On perd la tolérance à des versions différentes. Elle coûterait une élection, un trajet réseau de plus et une nouvelle panne si cette machine part.

### 2. À quel pas : la dernière image reçue par au moins un survivant (P)

**Règle.** `L` est le **maximum** des `L_i` des survivants. Toutes les machines jouent les vraies entrées de `X` jusqu'à l'image `L`, puis le bot **à partir de l'image `L + 1`, soit au pas `L + 2`**.

Pourquoi le maximum : une machine n'avance jamais de plus de 8 images après `L_i`, et `L ≥ L_i`. L'entrée qui lui manque est donc toujours dans sa fenêtre de retour, et aucun pas déjà confirmé n'est rejoué. Le minimum, celui de GGRS, oblige au contraire les mieux servis à revenir sur des pas confirmés : c'est la panique observée.

**GGRS n'apprend jamais le départ.** `sb_net` enveloppe déjà le socket donné à GGRS et lit déjà la forme de ses messages (`counters.rs`) [code]. La même enveloppe fait vivre `X` pour GGRS. Étapes, sur chaque survivant :

1. **Détection.** `X` entre dans `G` pour l'une de ces trois raisons. Il envoie `Leave` parce qu'il quitte (répété quelques fois). Ou il se tait pendant le délai de silence, 3 s (P) : aucun message de lui, de quelque sorte que ce soit ; certaines machines attendent alors 30 ou 60 images de plus avant de l'accuser (« Un seul lien coupé », plus bas). Ou, s'il est un éliminé confirmé, il laisse 100 de nos entrées sans accusé (choix 6). Les délais de déconnexion de GGRS sont mis hors d'atteinte dans une partie à bot. Le silence se mesure sur l'horloge réelle, mais il ne décide que du **moment** de la négociation, jamais du pas de reprise.
2. **Gel.** L'enveloppe jette tout nouveau message de `X`, rapports compris, et les envois vers lui. `L_i` ne bouge plus. Seul `Excluded` part encore vers lui (choix 3).
3. **Rapport.** La machine envoie à chaque survivant, par un canal à nous (choix 3), et renvoie jusqu'à réponse : l'ensemble `G` des partis, et pour chacun `L_i`, les 128 dernières entrées reçues, et la décision entière si elle est déjà prise. **Un rapport ne porte que des entrées réelles** (règle C, P) : ni comblement, ni marqueur, ni entrées vides mises à la place d'un éliminé (choix 6).
4. **Décision.** Quand elle a un rapport de tous les survivants **avec le même `G`**, elle calcule `L`. **La décision porte `L` et les entrées de `X`**, depuis la dernière image de la machine la moins servie jusqu'à `L`. Sans elles, une machine qui adopte la décision après le départ du mieux servi n'aurait nulle part où les trouver. Si deux rapports donnent une entrée différente pour la même image, `X` a envoyé deux versions : chaque GGRS garde la sienne pour de bon, aucun choix ne rattrape l'autre. La session s'arrête pour tous avec une erreur nommée.
5. **Comblement.** L'enveloppe donne à GGRS un message d'entrées « venu de `X` » avec les images `L_i + 1` à `L`, prises dans la décision. Elle ne lui donne jamais une image qu'il a déjà : si elle avait remplacé `X` éliminé, ces images portent déjà l'entrée vide, et le jeu les ignore (choix 6, règle C).
6. **Pair virtuel.** Ensuite, avant chaque passage au réseau, elle fournit pour `X` un **marqueur** (bit 12 de `NetInput`, ou bit 13, aujourd'hui invalides ; le même pour toute la reprise), assez loin pour que le jeu n'attende jamais `X`, et accuse réception de nos entrées à sa place.
7. **Traduction.** `apply_requests` remplace le marqueur par `game.bot_input(slot)`, seulement si l'emplacement est dans la table des reprises et que l'image est ≥ `L + 1`. Un marqueur reçu dans tout autre cas se lit comme l'entrée vide : un joueur ne peut pas demander à être joué par le bot.

Le marqueur est nécessaire, une entrée vide ne suffirait pas : si `X` ne touchait à rien, GGRS aurait déjà prédit une entrée vide, n'y verrait aucune erreur et ne rejouerait pas ces pas avec le bot. Après la reprise, `HeldPredictor` garde le marqueur tel quel [code].

**Choix du marqueur.** Il doit différer de ce que GGRS a **prédit**, donc de `HeldPredictor::predict(entrée de l'image L)`, ou de l'entrée vide si `L = -1`. Le comparer à la dernière entrée reçue ne suffit pas : `HeldPredictor` efface les bits 4, 6, 8 et 10, donc `BOT | 1<<4` fait prédire `BOT`. Deux marqueurs suffisent, puisqu'il n'y a qu'une prédiction à éviter. L'entrée de l'image `L` est dans la décision : toutes les machines choisissent le même marqueur, même si elles n'avaient pas reçu la même dernière entrée. Une machine qui avait prédit autre chose a de toute façon une erreur à corriger avant `L + 1`, et rejoue.

**Pendant le délai de silence (3 s, P ; question 1 pour Hugo).**

- Un seul message remet le compte à zéro. Une machine vivante en envoie au moins un toutes les 200 ms, même sans entrée (`KEEP_ALIVE_INTERVAL` et rapports de qualité de GGRS) [code]. Le silence veut donc dire : réseau coupé, jeu tué ou jeu figé.
- Si `X` est encore en jeu, chaque machine avance de 8 images au plus après sa dernière entrée, puis le jeu se fige pour tous [code]. Les éliminés qui regardent se figent avec lui. Le texte d'attente actuel s'affiche (choix 7) ; aujourd'hui la session signale l'interruption après 1 s (`DISCONNECT_NOTIFY_DELAY`) [code].
- Si `X` reparle avant la fin du délai, le jeu reprend et personne n'est remplacé. La correction ne dépasse pas 8 images.
- À la fin du délai, `X` entre dans `G` et ne revient plus (question 7 pour Hugo). Le jeu reste figé jusqu'à la décision : 500 ms de plus au pire (H, critère 4).
- Si `X` est un éliminé confirmé, personne ne l'attend : rien ne se fige (choix 6).
- Alternative : 10 s. On pardonne plus de coupures courtes, mais les autres restent figés d'autant.

**Un seul lien coupé : qui accuse, et quand (P, à prouver, tâche 9).** Une machine `A` n'entend plus `Y`, et entend encore au moins un autre joueur. Elle ne sait pas si `Y` est mort ou si seul leur lien est coupé : la règle vaut donc pour tout silence. Elle lit son dernier état confirmé. Après le délai de silence, elle met `Y` dans `G` :

| `A` | `Y` | Quand |
| --- | --- | --- |
| en jeu | éliminé | Tout de suite. Le plus souvent plus tôt : dès 100 entrées sans accusé (choix 6) |
| plus petit emplacement | même état que `A` (en jeu tous deux, ou éliminés tous deux) | Tout de suite |
| plus grand emplacement | même état que `A` | 30 images plus tard (H) |
| éliminée | en jeu | 60 images plus tard (H) |

Si `A` n'entend plus personne, il n'y a rien à arbitrer : c'est le câble débranché (question 10 pour Hugo). Pendant cette attente, `A` écoute les autres. Si `Y` entre dans un `G` reçu, `Y` était mort pour tous : elle l'adopte. Si elle reçoit `Excluded`, seul le lien était coupé, et c'est elle qui sort (choix 3). Ainsi **un éliminé cède toujours à un joueur en jeu** (règle B). Entre deux joueurs de même état, le plus grand emplacement cède (question 8 pour Hugo). Un seul des deux sort.

- Les 30 et 60 images laissent à `Excluded` le temps de deux trajets, par un tiers. Si elles sont trop courtes, les accusations se croisent et les deux sortent : sûr avant d'être doux.
- **Ce que voit un joueur.** Quand le joueur muet a un plus petit emplacement que tous les autres, le jeu reste figé 30 images de plus (0,5 s). Critère 4 bis ; question 11 pour Tom.
- Chaque machine juge sur son propre état confirmé. Si le joueur en jeu n'a pas encore confirmé l'élimination de l'autre, il le croit en jeu et l'accuse au plus tard après 30 images : toujours avant les 60 de l'éliminé.
- Le délai de silence doit rester au-dessus de 100 images (1,67 s). Ainsi l'abandon d'un éliminé passe avant toute accusation venue de lui : une fois dans `G`, ses rapports sont jetés.
- Alternative : la seule règle des emplacements, sans regarder qui est éliminé. Une ligne de moins ; mais un joueur en jeu peut être remplacé par un bot parce que son lien avec un spectateur est tombé.

**Signalements de déconnexion.** Dans tout message d'entrées venu d'un pair, l'enveloppe remet à faux `disconnected` (pour chaque joueur) et `disconnect_requested`. Les entrées et l'accusé passent. Sinon, GGRS déconnecte le joueur signalé au minimum des images, et peut paniquer. Seul le canal de groupe annonce un départ.

**Bornes [code].** D'après le délai d'entrée (2) et la fenêtre (8), l'écart entre deux `L_i` ne dépasse pas 20 images entre machines qui s'attendent. Mais personne n'attend un éliminé (choix 6) : sa machine peut en manquer bien plus (61 dans l'essai). D'où 128 entrées par rapport, la file entière de GGRS, soit 256 octets par joueur parti avant compression. Un trou malgré tout arrête la session de la machine à qui il manque une entrée, avec une erreur nommée ; les autres continuent (P).

**Constantes de GGRS 0.13.0, relues le 25 décembre 2026 [code].** Nos seuils en dépendent (choix 6).

| Valeur | Où | Effet |
| --- | --- | --- |
| 8 | `MAX_PREDICTION` de `sb_net` | Une machine avance de 8 images au plus après la dernière image confirmée |
| 16 | `protocol.rs`, `on_input` : `2 * max_prediction` | À la réception, GGRS ne garde comme références de décodage que les entrées des 16 images avant la dernière reçue. Un message codé sur une image plus ancienne est ignoré sans bruit, et sans accusé |
| 128 | `protocol.rs`, `PENDING_OUTPUT_SIZE` | À la 129e de nos entrées sans accusé, GGRS déclare le pair déconnecté |
| 128 | `input_queue.rs`, `INPUT_QUEUE_LENGTH` | La file d'un joueur garde les images depuis `c − 1`. `c` est la plus petite de l'image confirmée et de l'image courante, au dernier `advance_frame`. Une 129e entrée fait paniquer GGRS (`assert!(self.length <= INPUT_QUEUE_LENGTH)`) : cela arrive quand `dernière image reçue − c` atteint 127, soit 2,1 s chez une machine bloquée |

**Trois pièges trouvés en lisant GGRS**, à couvrir dans la tâche 1 :

- L'avance annoncée par `X` reste figée à sa dernière valeur, et GGRS prend le maximum des pairs : un `X` qui était en retard ferait ralentir les survivants pour toujours. L'enveloppe envoie donc aussi un rapport de qualité neutre « venu de `X` ».
- Les entrées sont codées par différence avec l'image précédente : la première image injectée doit être codée sur la vraie entrée `L_i`, ou sur l'entrée vide si rien n'a été reçu.
- Chaque message porte un numéro propre à la connexion : l'enveloppe doit l'avoir relevé dans un vrai message de `X`.

**Unicité de la décision.** Trois règles la garantissent :

- `G` ne fait que grandir, par union avec les `G` reçus. S'il grandit, les anciens rapports ne permettent plus de décider : chacun en refait un.
- Le rapport d'une machine pour un `G` donné ne change plus une fois envoyé, sauf pour y ajouter une décision prise avant lui.
- Une décision déjà prise est recopiée dans tous les rapports suivants et adoptée telle quelle par qui la lit.

**Alternative sérieuse : une copie corrigée de GGRS** (option 1 de l'ADR 0016). On perd en la rejetant un traitement propre, sans message fabriqué. Elle coûterait une dépendance à maintenir, et demanderait quand même un accord sur l'image. C'est la solution de repli si la tâche 1 échoue.

**Autre alternative : l'hôte décide** (plan B de l'ADR 0016). Plus simple à raisonner ; mais tout le réseau change et le départ de l'hôte devient le cas difficile.

### 3. Un canal de groupe à côté de GGRS (P)

Les messages `Leave`, `Report` et `Excluded` passent par les mêmes transports (mémoire, UDP, Steam), non fiables, renvoyés jusqu'à réponse. Leur en-tête porte un numéro de sorte que GGRS n'utilise pas (il en utilise 0 à 7) : une version sans canal les jette comme illisibles, sans panique. Mêmes limites que `transport::wire` : 4 096 octets au plus, expéditeur connu seulement.

**`Excluded` (P).** Toute machine qui a `Y` dans son `G` le lui dit : 3 fois quand `Y` y entre, puis en réponse à ses messages, une fois toutes les 30 images au plus (H). C'est le seul envoi vers un joueur gelé. La machine qui reçoit `Excluded` envoie `Leave` aux autres, puis finit sa session avec une erreur nommée ; son joueur voit un message clair (tâche 17, question 11 pour Hugo). C'est ainsi qu'apprennent leur sort : le joueur remplacé dont le réseau revient (critère 10), celui qui cède sur un lien coupé (choix 2), l'éliminé abandonné (choix 6). Un pair hostile peut donc faire sortir un joueur : ce n'est pas pire que le risque 6.

### 4. Le bot de Last Stand (P)

Sans mémoire, sans hasard, sans triche : il lit seulement ce qu'un joueur voit (positions, vitesses, regards, actions et leur ancienneté, plateforme et bande annoncée), plus son propre double saut. Il ne lit ni le tirage, ni les entrées des autres, ni un rétrécissement pas encore annoncé. Première règle vraie, première appliquée :

1. Éliminé, sans contrôle ou en parade ratée : rien.
2. Accroché au rebord : sauter vers la plateforme après 12 pas (H).
3. Hors de la plateforme : aller vers elle ; sauter, puis double saut, en retombant.
4. Trop près du bord, bande annoncée comprise : revenir vers le centre.
5. Un adversaire à portée devant lui, et aucune attaque de sa part depuis 30 pas (H) : un coup normal, jamais chargé.
6. Sinon : avancer vers l'adversaire en jeu le plus proche sans quitter la zone sûre. À égalité, le plus petit emplacement.

Il ne pare jamais dans cette version. Il réagit sans le temps de réaction d'un humain : les 30 pas entre deux coups et l'absence de parade compensent.

**Alternative : un stickman immobile.** Presque gratuit, mais contraire à la décision de Hugo, et une cible offerte à +1 par poussée. **Alternative : un bot qui pare et charge.** Partie plus intéressante, mais un bot trop fort donne des points à un absent.

**Coût.** Au plus 6 bots × 9 pas = 54 appels par rollback complet, chacun un parcours de 8 joueurs en entiers. À mesurer, sous la limite de 2 ms de `rollback_cost.rs`.

### 5. Points et classement (P, sauf mention)

- Le bot joue dans l'emplacement de `X` : poussées, place et points y restent (Hugo, n° 22), sans code en plus. `X` ne compte pas comme « sorti » tant que son bot est en jeu.
- **Humain** = joueur encore connecté, éliminé compris. La session continue tant qu'il en reste 2.
- **Moins de 2 humains** (Hugo, série 2, n° 26) : la manche s'arrête et le dernier humain gagne. Il n'y a plus qu'une machine, donc aucun accord à trouver ; `sb_net` calcule ce classement hors du jeu. Ordre des autres (P) : ceux dont le bot est encore en jeu, le dernier parti devant ; puis les éliminés, le dernier éliminé devant ; à égalité, l'ordre des emplacements.
- Un groupe commencé à 2 joueurs n'a jamais de bot.

### 6. Le joueur déjà éliminé (P sur le moyen, Hugo n° 22 sur la règle)

Dès que l'élimination de `X` est **confirmée**, chaque machine fournit elle-même des entrées vides à sa place et ne lit plus les siennes. Aucun accord n'est nécessaire pour cesser de l'attendre : ces entrées ne changent plus l'état. `apply_requests` remplace par l'entrée vide toute entrée d'un emplacement inactif, pour que journaux et replays restent identiques. Cela vaut jusqu'à la fin de la session : si les manches s'enchaînent un jour dans une même session, il faudra rendre la main au début de chaque manche.

**Tant que sa machine répond, ses accusés de réception sont les siens.** Les fabriquer ferait oublier à GGRS des entrées qu'elle n'a pas reçues : au premier paquet perdu, son spectacle se fige (vu dans l'essai). Règles (P) :

- L'enveloppe ne garde de ses messages d'entrées que l'accusé, et met à 0 l'avance de ses rapports de qualité. Elle ne fabrique **aucun** rapport de qualité tant que la machine est là : GGRS y répondrait à la vraie machine, qui paniquerait sur un aller-retour absurde (lu, non exécuté ; voir la tâche 8).
- À 100 de nos entrées sans accusé (H, 1,67 s), sa machine est abandonnée : gel, puis accusés fabriqués. GGRS la déclarerait déconnectée à la 129e. Son spectacle s'arrête ; elle doit voir un message clair, et les autres ne remarquent rien. Son statut est fixé plus bas (« Abandon = départ »).
- Sa machine joue deux pas par passage tant qu'elle a plus de 4 pas de retard. Sans cela, des pauses répétées débordent ses propres files et GGRS panique chez elle. **Retard** (P, à prouver, tâche 10) : la plus petite des dernières images reçues d'une vraie machine, moins l'image courante. Les joueurs de `G` et les éliminés déjà remplacés ne comptent pas : leurs entrées sont fabriquées sur place. L'essai lisait le retard sur une autre machine, ce qu'une vraie session ne peut pas faire.

**Reste une attente.** Un éliminé encore connecté est un survivant : si un autre joueur part, la décision attend aussi son rapport. S'il est figé à ce moment-là, les autres attendent son retour ou le délai de silence (3 s, P). L'abandon à 100 ne joue pas ici : plus aucune entrée ne s'ajoute une fois le jeu bloqué [code]. Non essayé ; question 8 pour Tom.

#### Règles de l'éliminé encore connecté (25 décembre 2026)

Toutes sont techniques, (P) pour Tom, tirées d'une lecture de GGRS et de l'essai. **Aucune n'a été exécutée : à prouver**, par les tâches 1b et 1c, dans l'essai, avant le code. La règle B est au choix 2 (« Un seul lien coupé »), `Excluded` au choix 3.

**Seuils.**

| Seuil | Valeur | Pourquoi cette valeur |
| --- | --- | --- |
| Abandon d'un éliminé confirmé | 100 de nos entrées sans accusé (H) | Sous la 129e, où GGRS le déclare déconnecté : 28 images de marge, et le compte ne monte que d'une image par passage. Au-dessus des 70 pas de pause que l'essai rattrape, et des 60 tours de coupure que la règle D doit tenir |
| Garde de file (règle A) | écart de 112 images (H) | Sous 127, où la file de GGRS panique : 14 images de marge. Au-dessus de 100 : une machine ne renonce qu'une fois abandonnée, avec 12 images (0,2 s) pour le trajet sur un lien à 150 ms |
| Rapport | 128 entrées réelles | Plus que la garde : une machine encore en vie n'a jamais plus de 112 images à combler |
| Accusé répété (règle D) | 8 images sans accusé parti (H) | La moitié des 16 images de référence de GGRS ; plus court que sa relance de 200 ms |

**Abandon = départ (statut de l'abandonné).** L'éliminé abandonné **entre dans `G`**, comme un joueur muet (choix 2, étape 1). La suite est le chemin commun : gel, rapport, `Excluded`. Les accusés fabriqués commencent tout de suite, sans attendre la décision : ses entrées sont déjà remplacées. `G` se répand par union : toutes les machines l'abandonnent, et il n'est plus un survivant. **Personne n'attend son rapport**, ni pour lui, ni pour un autre départ.

- Pourquoi `G` : la machine qui l'abandonne jette ses messages, rapports compris. Si elle attendait encore son rapport, elle ne déciderait plus jamais. Et une décision demande le même `G` partout (choix 2, étape 4).
- La négociation ouverte pour lui est celle de tout départ. Là où son élimination est confirmée, elle ne fige rien et ne change rien au jeu. Elle sert aux machines en retard, qui reçoivent par la décision ses dernières entrées réelles.
- **Ce que voit un joueur.** L'éliminé perd le spectacle sur toutes les machines, même si un seul lien était mauvais. Il l'aurait perdu de toute façon : sans les entrées d'un joueur en jeu, sa partie n'avance plus (le relais est hors périmètre). Les autres ne voient rien.
- Alternative : l'abandon reste local, hors de `G`. Deux éliminés dont le lien mutuel est coupé garderaient le spectacle. Mais il faudrait deux listes de survivants, et l'éliminé à moitié servi panique (point A).

**A. Garde de file.** Dans une partie à bot, avant de donner à GGRS un message d'entrées, vrai ou fabriqué, l'enveloppe calcule l'écart : la dernière image que ce message apporterait, moins `c` (choix 2, « Constantes »), relevé après le dernier `advance_frame`. Si l'écart dépasse 112, le message n'est pas donné. La machine envoie `Leave`, puis finit sa session avec une erreur nommée ; son joueur voit un message clair.

- Pourquoi : un éliminé qu'un joueur en jeu ne sert plus reste bloqué, mais reçoit encore les autres. Leur file atteint 128 en 2,1 s et GGRS panique chez lui [code]. Le plus souvent `Excluded` l'arrête avant ; la garde est le filet, quand `Excluded` ne passe pas.
- Elle vaut pour toute machine, mais seul un éliminé l'atteint : entre machines qui s'attendent, l'écart ne dépasse pas 20.
- Alternative : laisser le pont attraper la panique, comme il le fait déjà pour tout appel à la session (ADR 0002 et 0011). Rien à calculer ; mais l'erreur ne serait plus nommée, et le critère 12 exclut la panique.

**C. Entrées réelles gardées à part.** L'enveloppe garde, pour chaque pair, ses 128 dernières entrées réelles, à côté de ce que GGRS a reçu. Quand elle remplace un éliminé, elle cesse de lire ses entrées : son `L_i` reste la dernière image réelle lue. Les entrées vides qu'elle fabrique n'entrent dans aucun rapport.

- Pourquoi : l'essai tire ses rapports de ce que GGRS a reçu, fabriqué compris [code]. Si l'éliminé part juste après son élimination, la machine qui l'a déjà remplacé rapporterait des entrées vides, et une machine en retard ses vraies entrées. Les rapports se contrediraient et la partie s'arrêterait à tort pour tous.
- Pourquoi c'est sûr : une machine ne fabrique qu'après avoir confirmé l'élimination. Ces images sont donc ignorées par le jeu, et `apply_requests` écrit l'entrée vide dans le journal de toutes les machines.
- Pour un emplacement inactif, l'entrée vide l'emporte aussi sur le marqueur : aucun bot ne joue, et l'emplacement n'entre pas dans la liste des bots (critère 14).

**D. Accusé répété.** Dans une partie à bot, si aucun message portant un accusé (entrées, ou accusé seul) n'est parti vers un pair depuis 8 images (H), l'enveloppe lui envoie un accusé seul : la dernière image que GGRS a décodée de ce pair.

- Pourquoi : GGRS n'accuse qu'en décodant, ou en envoyant ses propres entrées [code]. Entre machines qui s'attendent, l'avance sur le dernier accusé reçu reste sous 16. Mais personne n'attend l'éliminé : une machine en jeu peut le devancer de bien plus.
- Si le sens éliminé vers machine se coupe plus de 16 images, l'éliminé a jeté la référence qu'il lui faut pour décoder. Il ignore les messages suivants et n'accuse plus rien. Ses propres entrées sont déjà accusées par la machine, qui en tient de fabriquées en avance : GGRS n'a rien à lui renvoyer. Il reste figé jusqu'à l'abandon [code, non exécuté].
- L'accusé répété donne à la machine une référence que l'éliminé a encore. Un accusé répété ou ancien ne retire rien de plus (`pop_pending_output`) [code].
- L'autre sens (machine vers éliminé) se répare seul : l'éliminé n'a rien reçu, sa référence est intacte.
- Alternative : abandonner l'éliminé dès 16 images sans accusé. Rien à fabriquer ; mais 16 images font 0,27 s, et la moindre gigue lui couperait le spectacle.

Alternative à tout le choix 6 : le même délai pour tous (P de T10, spec 006). Rien à ajouter au contrat, mais un éliminé qui part fige les autres, contre la réponse n° 22.

### 7. Affichage

La session expose la liste des bots (emplacement, pas de reprise). Godot la lit et la dessine : couleur du joueur gardée, marque « BOT » près du nom, texte court et neutre « J3 est parti, un bot le remplace ». Ni rouge-orangé ni jaune (ADR 0005). Pendant la négociation, le texte d'attente actuel suffit.

## Hors périmètre

- **Vote de pause** : le canal de groupe pourra le porter, et une pause est simple pour le rollback (tout le monde cesse d'avancer). Le vote, la majorité, la notion de partie privée et l'écran attendent les lobbies (jalon 6).
- **Retour d'un joueur parti.** Le GDD p. 3, tel que cité par l'ADR 0016, parle d'une « pause jusqu'à son retour ». Mais revenir demande d'envoyer l'état complet du jeu, qui n'a pas de format d'octets (ADR 0007). À spécifier à part si Hugo le confirme (question 7).
- Bots d'entraînement, remplissage d'une partie incomplète, bots du Sabre et des autres jeux, niveaux de difficulté.
- Relais des entrées par un tiers quand un seul lien est coupé.
- Départ pendant la mise en relation : l'échec actuel (30 s) ne change pas.

## Critères de réussite

**Reprise**

1. À 3, 5 et 8 joueurs, quand `X` part en pleine partie, tous les survivants annoncent le même pas de reprise, continuent au moins 600 pas, et ont les mêmes sommes et les mêmes journaux de pas confirmés.
2. Le critère 1 tient quand les survivants ont reçu un nombre différent de pas de `X`, écart de 0 à 17 pas : aucune panique, aucun pas confirmé rejoué, retour de 8 images au plus.
3. Les entrées de `X` jouées avant la reprise sont celles qu'il a envoyées, y compris sur les machines qui ne les avaient pas reçues.
4. « Quitter » : le bot joue au plus 500 ms après `Leave` avec 150 ms de ping (H), sans attendre le délai de silence. Coupure : au plus le délai de silence (3 s, P) plus 500 ms (H).

   4 bis. Coupure d'un joueur qui a un plus petit emplacement que tous les survivants : 30 images de plus que la borne du critère 4, pas davantage (H ; choix 2, « Un seul lien coupé »).
5. Si `X` n'envoyait aucune entrée avant de partir, le bot joue quand même dès le pas convenu, sur toutes les machines.
6. Un marqueur `BOT` reçu d'un joueur non remplacé se lit comme l'entrée vide, à l'identique partout.
7. Après la reprise, `X` ne figure plus dans `waiting_for`, ne fait ni attendre ni ralentir personne, et son dernier ping n'est plus affiché.

**Pannes**

8. Deux départs, au même moment ou à 1 à 30 pas d'écart, pendant ou après la négociation du premier : un seul pas de reprise par joueur parti, le même partout.
9. Un seul lien coupé : un seul des deux joueurs est remplacé, l'autre continue ; le remplacé voit un message clair.

   9 bis. (Règle B.) Lien coupé entre un éliminé confirmé et un joueur en jeu, à 3, 5 et 8 joueurs, l'éliminé ayant le plus petit puis le plus grand emplacement : l'éliminé sort avec un message clair, le joueur en jeu n'est jamais remplacé, aucun bot n'apparaît, et les autres ne s'arrêtent pas.
10. Un joueur remplacé dont le réseau revient ne perturbe personne : ses messages sont jetés et sa session finit avec un message clair.
11. Avec 20 % de messages perdus sur le canal de groupe, la négociation aboutit ; tant qu'elle n'aboutit pas, le jeu attend et ne diverge pas.
12. Toute désynchronisation ou entrée introuvable arrête la session avec une erreur nommée, jamais une panique ni une suite silencieuse.

    12 bis. (Règle A.) Un éliminé qu'un joueur en jeu ne sert plus, pendant que les autres le servent encore, finit sa session avec une erreur nommée, sans panique : aucun message portant un écart de plus de 112 images n'arrive à son GGRS. Témoin sans la garde : GGRS panique chez lui (`input_queue.rs`, file de 128).
13. Le duel ne change pas : pause de 60 s, puis arrêt, aucun bot. Les tests de session du duel passent sans modification.

**Règles**

14. Un éliminé qui se tait ou quitte ne fait attendre personne une fois son élimination confirmée, sauf pendant une négociation (choix 6), et aucun bot n'apparaît à sa place. S'il reste connecté, il voit la même partie que les autres jusqu'au bout, avec 20 % de pertes.

    14 bis. (Règle C.) Un éliminé qui appuie encore sur ses boutons quitte 0 à 20 images après le pas de son élimination, alors que seule une partie des survivants l'a confirmée : aucun arrêt pour rapports contradictoires, mêmes sommes et mêmes journaux partout, aucun bot dans la liste. Témoin avec des rapports tirés de ce que GGRS a reçu : arrêt à tort.

    14 ter. (Règle D.) Le sens éliminé vers une machine en jeu est coupé 30, 45 et 60 tours, à 3, 5 et 8 joueurs : aucune machine n'abandonne l'éliminé, il rattrape et voit la même partie jusqu'au bout. Témoin sans l'accusé répété : il reste figé, puis il est abandonné. L'autre sens, coupé de même, tient sans la règle.

    14 quater. (Abandon.) Un éliminé qu'une machine abandonne à 100 entrées sans accusé est dans le `G` de tous les survivants au plus 500 ms après, avec 150 ms de ping (H). Une négociation ouverte ensuite pour un autre joueur aboutit sans son rapport. Il reçoit `Excluded` et finit avec un message clair.
15. Poussées et place obtenues par le bot sont celles de l'emplacement de `X` dans `ranking()`.
16. Quand il reste 1 humain connecté, la manche s'arrête, il est premier et les autres suivent l'ordre du choix 5.

**Bot**

17. `bot_input` est pure : même état, même entrée ; l'appeler ne change ni l'état ni sa somme. Deux états qui ne diffèrent que par le tirage donnent la même entrée.
18. Seul sur la plateforme, le bot n'en tombe pas pendant les 70 premières secondes, rétrécissements compris, sur 100 graines.
19. Projeté hors de la plateforme avec son double saut, à une distance qu'un saut et un double saut permettent de couvrir, il y revient.
20. Il touche un adversaire immobile en moins de 10 s (H), laisse au moins 30 pas entre deux coups (H), ne charge pas et ne pare pas.
21. Un rollback de 8 images à 8 joueurs dont 6 bots reste sous 2 ms en release (médiane, comme `rollback_cost.rs`).

**Compatibilité**

22. `SIM_VERSION` reste à 9 ; aucun fichier figé ne change ; `scripts/ci/check-no-floats.sh` passe.
23. Le replay d'une partie avec reprise se relit avec la même somme finale, sans réseau, au format actuel.

**Affichage**

24. Le remplacement se voit en moins d'une seconde (marque et texte), sans changer la couleur du joueur. Aucune règle côté Godot.

## Cas limites

| Cas | Attendu |
| --- | --- |
| `X` part pendant un rollback | Impossible au milieu : le rollback se fait d'un bloc dans un appel, et l'enveloppe n'agit qu'au début du suivant |
| Un survivant part pendant la négociation | `G` grandit, chacun refait son rapport |
| Le seul à avoir reçu la fin des entrées de `X` part aussi | `L` est le maximum des survivants restants ; s'il avait déjà décidé et transmis, sa décision est adoptée |
| Deux joueurs s'accusent (lien coupé) | (P) Si un tiers entend encore les deux, celui au plus grand emplacement sort : il attend 30 images avant d'accuser et reçoit `Excluded` (choix 2, « Un seul lien coupé »). Si les accusations se croisent, les deux sont remplacés : sûr avant d'être doux |
| Les rapports se contredisent sur une entrée de `X` | Arrêt pour tous, erreur nommée ; jamais de choix entre les deux |
| Le mieux servi part juste après la décision | Les autres adoptent la décision, qui porte les entrées |
| La seule machine qui avait la décision part avec elle | Les survivants décident à nouveau, sur ce qu'ils ont |
| Joueur dont le câble est débranché | Chez lui, tous les autres semblent partis : il reste seul humain et se croit vainqueur (question 10 pour Hugo) |
| Le groupe se coupe en deux moitiés | Chaque moitié d'au moins 2 humains continue avec des bots : deux résultats. Sans serveur, rien ne peut trancher (question 4 pour Tom) |
| Machine figée plus longtemps que le délai de silence (3 s, P : fenêtre déplacée, chargement) | Joueur remplacé, sans retour possible (question 1 pour Hugo) |
| `X` part avant d'avoir envoyé une entrée | `L_i = -1` ; le bot joue dès la première image non reçue |
| `X` part au pas où il est éliminé | Négociation normale ; le bot n'a rien à faire |
| `X` part accroché, projeté ou en plein coup | Le bot hérite de l'état tel quel ; l'action en cours finit selon les règles |
| `X` part après la fin de la manche | Pas de bot, le classement est acquis |
| Il ne reste que des bots en jeu et 2 humains éliminés | La manche va à son terme entre bots (question 2 pour Hugo) |
| Dernier humain déjà éliminé | (P) Il gagne quand même, à la lettre de la réponse n° 26 (question 3 pour Hugo) |
| Éliminé dont le lien avec un seul joueur en jeu est coupé | Le joueur en jeu l'abandonne à 100 entrées sans accusé. L'éliminé reçoit `Excluded` par les autres, ou sa garde de file l'arrête à 112. Il voit un message clair, les autres rien (règles A et B) |
| Lien coupé avant que le joueur en jeu ait confirmé l'élimination de l'autre | Il le croit en jeu et l'accuse au plus tard 30 images après le délai de silence. L'éliminé, qui attend 60 images, sort quand même (règle B) |
| Lien coupé pendant qu'un autre départ fige le jeu, l'éliminé n'ayant pas confirmé sa propre élimination | L'abandon à 100 ne joue pas, les accusations peuvent se croiser : les deux sortent, un bot remplace le joueur en jeu. Sûr ; accepté (P) |
| Deux éliminés dont le lien mutuel est coupé | Chacun abandonne l'autre à 100 : les deux perdent le spectacle, la partie ne change pas (P ; alternative : le plus grand emplacement n'abandonne qu'à 115, et seul lui sort) |
| Éliminé qui quitte 0 à 20 images après son élimination, en appuyant encore | Négociation normale sur ses entrées réelles ; pas d'arrêt pour rapports contradictoires ; aucun bot affiché (règle C) |
| Aucun survivant n'a encore confirmé l'élimination quand il part | Négociation normale. Le bot joue l'emplacement tant qu'il est actif ; s'il y survit, il entre dans la liste des bots |
| Sens éliminé vers machine coupé plus de 16 images, moins de 100 | L'accusé répété débloque le décodage, l'éliminé rattrape (règle D). À 100, il est abandonné |
| Éliminé figé plus de 100 images, puis de retour | Il a été abandonné : il reçoit `Excluded` en réponse à son premier message et finit |
| Machine à qui la décision demande de combler plus de 112 images | Sa garde de file l'arrête seule ; les autres continuent (règle A) |

## Tests attendus

- `cargo test -p sb_sim` : critères 17 à 20 et 22 ; bot sur des états construits, une règle par test.
- `cargo test -p sb_net`, debug et release : négociation seule (critères 8, 9, 11, en épuisant les ordres d'arrivée à 3 et 4 machines) ; sessions sur le maillage avec horloge à la main, sur le modèle de `group_disconnect.rs` (critères 1 à 16, « bis » compris).
- Dans l'essai `injection_experiment.rs`, avant le code : critères 12 bis et 14 ter (tâche 1b), 14 bis et 14 quater (tâche 1c), chacun avec son témoin.
- `cargo test -p sb_net --release --test rollback_cost` : critère 21. `cargo test -p sb_replay` : critère 23.
- Godot sans affichage : critère 24.
- **Non couvert par la CI** : Steam réel, coupure d'un vrai réseau, ressenti du bot. Tâche 18.

## Découpage

Une demi-journée au plus par tâche. Les tâches réseau 1, 3, 4, 7, 8 et 9 ont la relecture à 3 (conformité, déterminisme, rollback) ; de même 1b, 1c, 10 et 10b (P). La tâche 1 est **faite** (PR 140, contenue dans la PR 143). Les tâches 1b, 1c et 10b ont été ajoutées le 25 décembre 2026.

| # | Tâche | Agent | Dépend de | Vérification |
| --- | --- | --- | --- | --- |
| 1 | **Verrou. Faite.** Preuve de l'injection, dans un test seulement : sur le maillage, le test joue l'arbitre, gèle `X`, comble jusqu'à `L` et le fait vivre 600 pas. Écarts de 0 à 17, deux départs, lien unique, avance figée. **Échec = arrêt et retour à Tom** | `net-dev` | Tom 1 | critères 1 à 3 et 5 dans l'expérience, debug et release, CI Windows et Linux |
| 1b | **Verrou de l'éliminé, 1.** Dans l'essai seulement, aucun code de production. Garde de file à 112 (règle A) : éliminé coupé d'un seul joueur en jeu. Accusé répété (règle D) : sens éliminé vers machine coupé 30, 45 et 60 tours, puis l'autre sens. Un témoin par règle. **Échec = arrêt et retour à Tom** | `net-dev` | 1 | critères 12 bis et 14 ter dans l'essai, debug et release, CI Windows et Linux |
| 1c | **Verrou de l'éliminé, 2.** Dans l'essai seulement. L'arbitre accepte le départ d'un éliminé : rapports d'entrées réelles (règle C), départ 0 à 20 images après l'élimination ; abandon à 100 qui entre dans `G`, puis un autre départ. Un témoin par règle. **Échec = arrêt et retour à Tom** | `net-dev` | 1 | critères 14 bis et 14 quater dans l'essai (sans le délai, que l'essai ne mesure pas), debug et release, CI Windows et Linux |
| 2 | `bot_input` et `is_active` dans le contrat, valeurs par défaut ; `is_active` de Last Stand | `sim-dev` | Tom 2 | critère 22 ; test « inactif = entrées sans effet » |
| 3 | Les deux marqueurs et leur choix contre la prédiction, table des reprises et entrée vide des inactifs dans `apply_requests` | `net-dev` | 1, 2 | critères 5, 6 ; tests de `rollback.rs` |
| 3b | **Tranche verticale.** 3 vraies `Session`, une manche entière de Last Stand avec un départ, sur le maillage, puis en UDP local. Le plus simple qui marche : un départ, rapports sans perte, canal minimal. Ce qui casse ici change les tâches 4 à 8 | `net-dev` | 3 | critères 1 et 3 sur la manche entière |
| 4 | Négociation en machine à états pure, sans réseau ni horloge : `G`, rapports, décision, adoption. Un rapport ne porte que des entrées réelles (règle C) ; un abandonné entre dans `G` comme un autre | `net-dev` | 1, 1c, 3b | critères 8, 11 et 14 bis par énumération des ordres d'arrivée |
| 5 | Canal de groupe : format, limites, maillage et UDP | `net-dev` | Tom 3, 3b | paquets hostiles jetés et comptés ; ancien format illisible sans panique |
| 6 | Canal de groupe sur Steam | `net-dev` | 5 | compilation et clippy avec la feature `steam` ; essai réel en tâche 18 |
| 7 | Session, première partie : politique de départ (arrêt par défaut, ou bot), `Leave`, silence (aucun message pendant le délai), gel, rapports, `Excluded` envoyé aux joueurs de `G` | `net-dev` | 4, 5 | critères 4, 13 |
| 8 | Session, seconde partie : comblement, pair virtuel, signalements de déconnexion effacés, liste des bots, attente et ping. Pour un joueur de `G` : `DesyncDetected` et `NetworkInterrupted` ignorés. Décodeur borné ; `QualityReply` filtrée (question 9 pour Tom) | `net-dev` | 3, 7 | critères 1 à 3, 7, 12 ; un test qui montre d'abord la panique sur `QualityReply`, puis le filtre |
| 8b | Premier essai Steam à 3 PC : quitter, câble débranché, jeu tué. Sans attendre l'affichage ni le bot final | Tom, `net-dev` | 6, 8 | même pas de reprise sur les 2 PC restants, compteurs relevés |
| 9 | Lien unique coupé : qui accuse et quand (choix 2, règle B), réception d'`Excluded`, retour tardif | `net-dev` | 8, 10 | critères 4 bis, 9, 9 bis, 10 |
| 10 | Éliminé jamais attendu : vrais accusés, abandon à 100 qui entre dans `G`, rattrapage sur le retard local, entrées réelles gardées à part (règle C) | `net-dev` | 3, 8, 1c | critères 14, 14 bis, 14 quater |
| 10b | Garde-fous de l'éliminé : garde de file à 112 (règle A), accusé répété toutes les 8 images (règle D) | `net-dev` | 10, 1b | critères 12 bis, 14 ter |
| 11 | Moins de 2 humains : arrêt et classement | `net-dev` | 8, Hugo 2 à 4 | critères 15, 16 |
| 12 | Bot, survivre : rebord, retour, bord et bande annoncée | `sim-dev` | 2 | critères 17 à 19 |
| 13 | Bot, attaquer : approche, coup, cadence | `sim-dev` | 12, Hugo 5 | critère 20 |
| 14 | Coût et replay avec bots | `net-dev` | 8, 13 | critères 21, 23 |
| 15 | Match complet à 8 sur le maillage avec 3 départs, pertes et délais | `test-runner`, corrections `net-dev` | 9 à 14, 10b | critères 1 à 16 ensemble, « bis » compris, debug et release |
| 16 | Pont : politique de groupe, `Leave` à « Quitter », liste des bots, fin par manque d'humains | `godot-dev` | 8, 11 | `cargo test -p sb_godot` |
| 17 | Affichage : marque, texte, message du joueur exclu et de l'éliminé qui perd le spectacle | `godot-dev` | 16, Hugo 6 et 11 | critère 24, test sans affichage et captures |
| 18 | Essai à la main sur Steam, 3 PC ou plus : quitter, câble débranché, jeu tué | Tom, Hugo | 6, 15, 17 | relevé des compteurs ; ressenti du bot |
| 19 | Mise à jour de la spec 006 (critères 9, 25, 40 ; tâches 7, 21, 25 ; T10) et des ADR 0014 et 0015 | `architecte` | validation | relecture |

Ordre utile : 1, 2, 3, puis **3b avant toute autre tâche réseau** ; 6 assez tôt pour que 8b suive 8 ; 2, 12 et 13 peuvent avancer en parallèle, car elles ne dépendent pas du réseau. La tâche 18 reste l'essai complet. Les tâches 1b et 1c ne touchent que l'essai : elles peuvent avancer en même temps que 2, 3 et 3b. 1c doit être finie avant 4, 1b avant 10b. Si l'une échoue, la règle qu'elle essaie revient à Tom avant tout code.

## Tâche 1 : résultat

- Date : 2026-12-21. Test : `crates/sb_net/tests/injection_experiment.rs`. Aucun code de production touché, aucune version changée.
- **Verdict.** Sur GGRS 0.13.0 tel quel, en mémoire, avec un arbitre fiable joué par le test, l'enveloppe suffit à faire vivre un joueur parti : dans tous les scénarios ci-dessous, les survivants jouent la même partie, égale à celle rejouée d'une traite sans réseau, sans panique, sans pas confirmé rejoué, avec un retour de 7 images au plus. **Ce n'est pas la preuve que la fonction marche** : ni la négociation, ni `Session`, ni un vrai réseau n'ont été essayés.
- Une relecture critique a corrigé une règle fausse (le choix du marqueur) et ajouté trois règles : décision qui porte ses entrées, signalements effacés, vrais accusés d'un éliminé présent.

**Montage.** Le test conduit directement les sessions P2P de GGRS, avec les réglages de `Session`. Une enveloppe du socket décode les entrées du partant, les gèle, puis fabrique ses messages. Le test joue l'arbitre : il attend le rapport de chaque survivant, retient le maximum, et livre la décision à chacun avec son propre retard. Chaque machine comble avec ce qu'elle a reçu et ce que porte la décision, rien d'autre. Sauf mention, le test exige zéro fausse alarme et l'écart de réception annoncé. Le bot est une fonction pure de la somme de l'état : le moindre écart d'état change ses entrées. La référence repart des entrées données par les joueurs, pas de ce que les machines ont relevé. Chaque survivant confirme au moins 600 pas après la dernière reprise.

| Scénario | Joueurs | Résultat |
| --- | --- | --- |
| Écart de réception de 0 à 20 images, étalé entre les survivants, sans délai | 3, 5, 8 | Tient, chaque écart obtenu exactement |
| Écart demandé de 30 | 3 | Tient ; l'écart s'arrête à 20, la borne calculée |
| Retard de 1 à 4 tours, gigue jusqu'à 6, perte jusqu'à 20 %, gel et décision à des tours différents | 3, 5, 8 | Tient |
| Deux départs au même moment, écarts de 0, 7 et 17, ou avec retard, gigue et 5 % de perte | 5, 8 | Tient |
| Second départ 1 à 11 tours après le premier, ou 0 à 30 tours après la décision | 5, 8 | Tient |
| Le seul à avoir la fin des entrées part avant la décision | 5 | Tient, avec une fausse alarme chez chaque survivant (trou 1) |
| Le mieux servi (écart 17) part juste après la décision, les autres l'adoptent | 5 | Tient : les entrées viennent de la décision |
| La seule machine qui a la décision part avec elle | 5 | Tient : nouvelle décision, plus courte ; fausse alarme (trou 1) |
| Rapports contradictoires : `X` a envoyé deux versions de ses entrées | 3, 5, 8 | Arrêt chez tous, erreur nommée |
| Un pair annonce une déconnexion : d'un joueur présent, du partant, de lui-même | 3, 5, 8 | Tient, annonces effacées |
| Un seul lien coupé, le plus grand emplacement remplacé | 3, 5, 8 | Tient ; à 3 joueurs, le remplacé parle encore et ses messages sont jetés |
| Reprise corrigée dans le même appel que l'erreur de prédiction d'un autre joueur | 3, 5, 8 | Tient |
| Partant en retard, avance annoncée figée | 3, 5, 8 | Tient, il ne fait attendre personne |
| Survivant non appelé pendant 30, 60 ou 200 tours | 3, 5, 8 | Tient |
| Partant qui n'a jamais envoyé d'entrée, à personne ou à certains seulement | 3, 5, 8 | Tient ; bot dès le pas 1 si personne n'a rien reçu. Écart de 13 au plus : GGRS ne lit pas la suite tant que son premier message n'est pas accusé |
| Partant qui ne touchait à rien | 3, 5, 8 | Tient |
| Joueur virtuel tenu 1, 8 ou 60 images en avance | 5 | Tient |
| Last Stand au lieu du bac à sable | 3, 8 | Tient |
| Partant qui envoie `BOT`, `BOT \| 1<<4`, `BOT_BIS`, `BOT_BIS \| 1<<4`, ou deux d'entre eux en alternance | 3, 5, 8 | Tient avec la règle du choix 2 ; `predict` vérifié sur les 65 536 entrées |
| Éliminé qui regarde, 5 et 20 % de pertes | 3, 5, 8 | Tient, chez lui aussi |
| Éliminé figé deux fois 70 pas | 3, 5 | Tient, il rattrape |
| Éliminé muet pour de bon | 3, 5, 8 | Tient pour les autres ; sa machine est abandonnée |
| Un autre joueur part pendant que l'éliminé est figé (écart de 61) | 5 | Tient |

**Témoins : une pièce retirée à la fois, tous échouent comme prévu.**

| Pièce retirée | Échec observé |
| --- | --- |
| Tout le mécanisme (`disconnect_player` de GGRS), écarts 4 et 17, ou lien coupé, à 3, 5 et 8 | GGRS panique |
| Image commune (chacun part de sa propre dernière image) | Parties différentes, désynchronisation vue |
| Marqueur (entrée vide à la place), partant inactif | Parties différentes : GGRS avait prédit juste et ne rejoue pas |
| Accusé de réception | GGRS déclare le partant déconnecté après 128 entrées en attente |
| Rapport de qualité neutre | Le partant suffit à faire conseiller l'attente (poids d'au moins 3 images) |
| Référence de compression (entrée vide au lieu de la vraie entrée `L_i`) | Entrées fausses, parties différentes |
| Bon numéro de connexion | Messages ignorés, tout le monde reste bloqué |
| Choix du marqueur (toujours `BOT`) | Parties différentes avec `BOT` et `BOT \| 1<<4` |
| Marqueur comparé à la dernière entrée reçue (première version de cette spec) | Parties différentes avec `BOT \| 1<<4`, à 3, 5 et 8 |
| Entrées dans la décision (elle ne porte que `L`) | Entrée introuvable chez ceux qui l'adoptent |
| Arrêt sur rapports contradictoires (le premier est cru) | Parties différentes |
| Effacement des signalements de déconnexion | Panique, ou joueur sain déconnecté |
| Vrais accusés de l'éliminé présent | Son spectacle se fige, les autres continuent |
| Abandon de l'éliminé muet | GGRS le déclare déconnecté et panique |
| Rattrapage de l'éliminé | GGRS panique chez lui |
| Rapports de 128 entrées (32 à la place), éliminé figé | Entrée introuvable chez lui |

**Trou 1 : la fausse alarme d'un joueur parti.** `Y` a reçu plus d'entrées de `X` que les autres, confirme des pas avec elles, envoie leur somme, puis part avant la décision. Les survivants retiennent un `L` plus petit : ils sont d'accord entre eux, mais GGRS compare leurs sommes à celle de `Y` et annonce une désynchronisation. `Session` arrêterait la partie de tous. Plus petit cas du test : 5 joueurs, `the_checksums_of_a_gone_player_raise_a_false_alarm`. **Correction (P)** : ignorer `DesyncDetected` quand il vise un joueur de `G`. C'est sûr : une décision ne se prend sans `Y` que s'il est déjà dans `G`. À faire en tâche 8.

**Trou 2 : le marqueur envoyé par le partant.** Si GGRS prédit déjà le marqueur pour `X` (joueur hostile, paquet abîmé), le marqueur injecté égale la prédiction, rien n'est rejoué et le bot commence à un pas différent selon les machines. Un joueur pourrait ainsi casser la partie en partant. **Correction (P)** : la règle « Choix du marqueur » du choix 2. À faire en tâche 3. Une machine pourrait aussi choisir seule, contre sa propre prédiction : les marqueurs diffèrent alors sans dommage, car ils sont traduits avant le jeu (essayé à 3 et 5). La règle commune est préférée : une seule valeur à journaliser et à comparer.

**Précisions pour la suite.**

- Une image d'avance suffit au joueur virtuel ; 60 marchent aussi. La file de GGRS en garde 128 : rester loin de cette borne.
- Une grande avance cache le piège de l'avance figée : garder le rapport neutre dans tous les cas.
- Les images 0 et 1 ne sont jamais envoyées par GGRS (délai d'entrée) : le comblement doit les compter vides, pas manquantes.
- L'enveloppe doit décoder les entrées de tous les pairs. `bitfield-rle` n'est pas une dépendance directe de `sb_net` : le test a son propre décodeur (une trentaine de lignes), sans borne contre un message hostile. Celui de production devra en avoir une.

**À régler avant la tâche 4 : réglé sur le papier le 25 décembre 2026.** La seconde relecture du 21 décembre (lecture du code, sans essai) avait trouvé cinq trous dans les règles d'un **éliminé encore connecté**. Chacun a maintenant sa règle, écrite après lecture de GGRS et de l'essai. **Aucune n'a été exécutée** : les tâches 1b et 1c les essaient avant le code.

| Trou | Règle | Où | Critère | Tâches |
| --- | --- | --- | --- | --- |
| A. Éliminé servi par une partie des machines : sa file atteint 128, GGRS panique chez lui | Garde de file à 112 images ; `Excluded` | choix 6 (A), choix 3 | 12 bis | essai 1b, code 10b |
| B. Lien unique coupé entre un éliminé et un joueur en jeu | Un éliminé cède toujours ; ordre des accusations | choix 2, « Un seul lien coupé » | 9 bis, 4 bis | 9 |
| C. Départ juste après l'élimination : rapports qui se contredisent à tort | Un rapport ne porte que des entrées réelles | choix 2, étapes 3 et 5 ; choix 6 (C) | 14 bis | essai 1c, code 4 et 10 |
| D. Rafale de pertes à sens unique : l'éliminé reste figé | Accusé répété toutes les 8 images | choix 6 (D) | 14 ter | essai 1b, code 10b |
| Statut de l'éliminé abandonné | Il entre dans `G` ; personne n'attend son rapport | choix 2, étape 1 ; choix 6 | 14 quater | essai 1c, code 4, 7 et 10 |

Les tâches 4 et 5 dépendent aussi de 3b (tableau du découpage mis à jour).

**`QualityReply` : vue par lecture seulement, jamais exécutée.** Le décodeur borné va avec la tâche 8. Elle filtre aussi une `QualityReply` dont le `pong` vaut 0, ou date de plus de 19,9 heures. D'après le code, GGRS en tire un aller-retour énorme, puis `ping * fps` déborde un `i32` dans `update_local_frame_advantage` (`protocol.rs`), chez celui qui la reçoit. Le dépôt compile avec `overflow-checks = true` en release : ce serait une panique en debug comme en release. Aucun test ne l'a reproduite. Si c'est vrai, c'est vrai aujourd'hui déjà, en duel comme en groupe, sans aucun bot. La sortir de la tâche 8 pour la traiter plus tôt est une décision de Tom (question 9).

**Non couvert.**

- La négociation elle-même (rapports perdus, `G` qui grandit, ordres d'arrivée, deux machines qui décident en même temps) : l'arbitre du test est unique et fiable. Tâche 4.
- Un éliminé qui reste figé pendant que la négociation attend son rapport ; un joueur qui part au pas même de son élimination ; un éliminé sous Last Stand (l'essai vide les entrées dans le bac à sable à un pas fixé, `is_active` n'existe pas encore).
- Les règles du 25 décembre : garde de file, entrées réelles, accusé répété, abandon dans `G` (tâches 1b et 1c) ; l'ordre des accusations sur un lien coupé (tâche 9). Dans l'essai, l'abandon d'un éliminé est local à chaque machine et ne passe pas par l'arbitre.
- `Session`, `apply_requests` et le journal des pas confirmés, pas encore branchés. Tâches 3, 7 et 8.
- La détection (délai de silence de 3 s, `Leave`), les délais des critères 4, UDP, Steam et de vraies machines.
- Trois départs ou plus, le retour du réseau d'un joueur remplacé après une coupure complète, un groupe coupé en deux moitiés.
- Avec des pertes, une fausse alarme est tolérée dans la série des deux départs : selon l'ordre d'arrivée, une somme du partant peut précéder les entrées qu'elle suppose.

**Ce que la CI lance** (`.github/workflows/ci.yml`, relu le 25 décembre 2026). Sous Windows et Linux, l'essai tourne deux fois : en debug (`cargo test --locked --workspace`) et en release (`cargo test --locked -p sb_net -p sb_replay --release`). Aucun cas de l'essai n'est `#[ignore]`. En debug, à 8 joueurs, un cas sur trois des séries longues seulement (`is_spared`) ; tous en release. La CI est verte sous Windows et Linux sur la PR 143 et sur `main`.

## Risques

1. **L'injection repose sur la forme privée des messages de GGRS 0.13.0.** Le couplage existe déjà en lecture ; il devient plus fort. La version est figée ; toute montée devra repasser la tâche 1.
2. **Le mécanisme n'est prouvé que dans un test** (tâche 1) : arbitre joué par le test, réseau en mémoire, `Session` pas encore branchée.
3. **Partition du groupe** : deux résultats possibles pour une même partie, à régler avant un classement en ligne.
4. **Bot différent selon la version du jeu** : désynchronisation détectée, mais partie perdue.
5. **Faux départs** : le délai de silence (3 s, P) suffit à remplacer un joueur définitivement.
6. **Joueur hostile** : il peut arrêter la partie quand il veut, avec deux versions de ses entrées. Ce n'est pas pire qu'aujourd'hui, où un simple départ arrête tout. Un survivant peut aussi mentir sur les dernières entrées du partant sans être vu. Accepté dans le prototype.
7. **Les règles de l'éliminé encore connecté viennent d'une lecture** (25 décembre) : garde de file, entrées réelles, accusé répété, abandon dans `G`, ordre des accusations. Les tâches 1b, 1c et 9 peuvent en renverser une. Les seuils 100, 112, 8, 30 et 60 sont des valeurs de travail.
8. **La tâche 8 est chargée** : elle porte aussi le décodeur borné et le filtre de `QualityReply`. Voir la question 9 pour Tom.

## Questions pour Hugo

1. Après combien de secondes sans nouvelles un joueur est-il remplacé, sachant qu'il ne peut pas revenir et que la partie est figée pendant l'attente ? (P : 3 s. 10 s pardonnerait plus de coupures, mais figerait les autres d'autant.) Ce qui se passe pendant l'attente est au choix 2, « Pendant le délai de silence ». Seule contrainte technique : pas moins de 1,7 s.
2. « Moins de 2 humains » : compte-t-on les joueurs connectés, éliminés compris, ou seulement ceux encore en jeu ? (P : connectés.)
3. Le dernier humain gagne-t-il même s'il était déjà éliminé ? (P : oui.)
4. « Ordre de sortie » des autres : l'ordre des départs, celui des éliminations, ou un mélange ? (P : bots encore en jeu d'abord, dernier parti devant, puis éliminés, dernier éliminé devant.)
5. Niveau du bot : te convient-il qu'il revienne sur la plateforme et donne des coups normaux, sans charger ni parer ? (P : oui, à régler en test.)
6. Marque « BOT » près du nom et texte « J3 est parti, un bot le remplace » : d'accord ? (P : oui.)
7. Un joueur remplacé doit-il pouvoir revenir dans la même partie, comme le laisse entendre le GDD p. 3 ? Si non, à quoi sert la pause votée ? (P : pas de retour en V1 ; la pause ne sert qu'à attendre un joueur encore connecté.)
8. Un seul lien coupé entre deux joueurs : lequel est remplacé ? (P : le plus grand emplacement, règle arbitraire mais identique partout.) Et entre un joueur en jeu et un éliminé qui regarde ? (P : l'éliminé cède toujours ; il perd le spectacle, le joueur en jeu continue, aucun bot. Sinon le joueur en jeu peut être remplacé par un bot à cause d'un spectateur.)
9. Dans un match en plusieurs manches, le bot joue-t-il aussi les manches suivantes ? (P : oui, jusqu'à la fin du match.)
10. **Pour Hugo et Tom.** Un joueur dont le câble est débranché voit tous les autres « partir » : il reste seul humain chez lui et la règle n° 26 le déclare vainqueur, pendant que la vraie partie continue sans lui. Que doit-il voir ? (P : quand tous les autres se taisent en même temps sans avoir quitté, « Connexion perdue », sans vainqueur ni classement. À 2 humains, rien ne distingue la panne de l'autre de la sienne.)
11. Un éliminé qui regarde peut perdre le spectacle : sa machine ne répond plus depuis 1,7 s, un joueur en jeu ne peut plus la joindre, ou elle a trop de retard. Que lit-il ? (P : le même message que le joueur exclu, tâche 17. Alternative : un texte à part, qui dit que la partie continue sans lui.)
12. Deux éliminés dont le lien mutuel est coupé perdent tous les deux le spectacle. D'accord ? (P : oui, la partie ne change pas. Alternative : seul le plus grand emplacement le perd, au prix d'un seuil de plus.)

## Questions pour Tom

1. Fabriquer des messages de GGRS dans l'enveloppe du socket, plutôt qu'une copie corrigée de GGRS : d'accord ? (P : oui, si la tâche 1 réussit.)
2. Ajouter `bot_input` et `is_active` au contrat `MiniGame` (ADR 0006), ce qui remplace la (P) « non » de T10 ? (P : oui, avec valeurs par défaut.)
3. Ajouter un canal de groupe aux trois transports ? (P : oui, il servira aussi au vote de pause.)
4. Partition en deux moitiés : laisser chaque moitié continuer ? (P : oui dans le prototype ; à revoir avant tout classement. Exiger une majorité contredirait « on continue à 2 humains ».)
5. Le replay doit-il dire qui était un bot, et depuis quand ? (P : non en V1, pour garder le format 1.)
6. Comment refuser une partie entre deux versions dont le bot diffère ? (P : même version du jeu exigée par le lobby, jalon 6 ; d'ici là, même build pour tous.)
7. La partie de groupe commencée à 2 garde-t-elle l'arrêt actuel ? (P : oui.)
8. Un éliminé figé au moment où un autre joueur part : accepter que les autres attendent son rapport, 3 s au plus ? (P : oui. Décider sans lui couperait son spectacle s'il avait reçu plus d'entrées que les autres.)
9. `QualityReply` avec un `pong` nul ou trop vieux : d'après le code, elle fait paniquer GGRS chez celui qui la reçoit, aujourd'hui déjà, en duel aussi. Lu, jamais exécuté. Faut-il sortir ce filtre de la tâche 8 et le traiter tout de suite ? (P : oui, une petite tâche à part avant 3b : un test qui montre d'abord la panique, puis le filtre dans l'enveloppe du socket. Si le test ne la montre pas, on le note et on ferme.)
10. L'éliminé abandonné entre dans `G` comme un joueur muet, et personne n'attend plus son rapport : d'accord ? Et les seuils 100 (abandon), 112 (garde de file), 8 (accusé répété) ? (P : oui. L'abandon local, hors de `G`, demande deux listes de survivants et laisse un éliminé à moitié servi.)
11. Sur un lien coupé, celui qui doit céder attend avant d'accuser : 30 images entre joueurs de même état, 60 pour un éliminé face à un joueur en jeu. Le jeu reste figé 0,5 s de plus quand le muet a le plus petit emplacement (critère 4 bis). D'accord ? (P : oui. Sans cette attente, sur un seul lien coupé les deux joueurs s'accusent et sont remplacés tous les deux, contre le critère 9.)
12. Deux tâches d'essai de plus avant le code (1b et 1c, une demi-journée chacune), avec la relecture à 3 pour 1b, 1c, 10 et 10b : d'accord ? (P : oui. Les règles ajoutées viennent d'une lecture ; l'essai de la tâche 1 a déjà montré fausse la première règle du marqueur, écrite ainsi.)
