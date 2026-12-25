# 013 — Le bot reprend le stickman d'un joueur parti

> **Statut** : **Validé par le producteur à la place de Tom (25/12/2026), à relire par Hugo à son retour. Points (P) à confirmer par Hugo. Règles encore « à prouver » : la règle B (tâche 9) d'abord.** Tom a délégué cette validation au producteur et confirmé la délégation le 25/12 (relayé par le producteur) ; il n'a pas relu la spec lui-même. Écrite le 21 décembre 2026, complétée puis corrigée après relecture le 25 décembre 2026. La tâche 1 (PR 140, contenue dans la PR 143) et la tâche 1b (`exp/013-1b-elimine-garde`, `8d09248`, 25/12) sont faites, la tâche 1c (`exp/013-1c-elimine-depart`, 26/12) l'est **sauf ses preuves finales, pas encore rejouées** (liste dans « Tâche 1c : résultat ») : ce sont des essais, sans code de production. La tâche 2 (contrat `bot_input` et `is_active`, PR 163) est codée, sans rien changer au jeu. Le mécanisme réseau, venu d'une lecture du code, y a été **exécuté**, en mémoire et avec un arbitre joué par le test : il tient, avec les règles corrigées ci-dessous. La négociation entre machines, `Session` et Steam restent à prouver (section « Tâche 1 : résultat »). Les règles de l'éliminé encore connecté, ajoutées le 25 décembre, viennent d'une lecture de GGRS et de l'essai. La tâche 1b a exécuté les règles A et D en mémoire (D : sans perte, à 4 passages), la tâche 1c la règle C et l'abandon dans `G`, avec un arbitre joué par le test ; la règle B (tâche 9) **reste à prouver**. Remplit la tâche 25 de la spec 006. Décision technique : ADR 0021 (accepté par le producteur à la place de Tom).

## But

Dans un jeu de groupe, quand un joueur quitte ou perd sa connexion, un bot simple reprend son stickman et la manche continue pour les autres, sans désynchronisation ni panique. Aujourd'hui, un départ arrête la partie de tout le monde.

## Sources

- Réponses de Hugo du 20/12 (`docs/questions/2026-12-20-reponses-hugo.md`) : n° 22, 23, 24, 33, 57, 59. 2e série (`docs/questions/2026-12-20-reponses-hugo-serie2.md`) : n° 26, 39.
- Les deux PDF de Hugo, **lus le 25 décembre 2026** dans `docs/gdd/`. `Fiches du prototype.pdf` : p. 6 (duel : pause automatique, forfait après 60 s) et p. 7 (bot « jusqu'à la fin du jeu », vote de pause, éliminés qui regardent la fin de la manche). `Stickman Battle - Game Design Document.pdf` : p. 3 (joueur déconnecté, « pause jusqu'à son retour »), p. 4 (menu Échap, pause en partie privée), p. 20 (Last Stand : 3 manches), p. 26 (l'éliminé regarde, 60 s d'attente au plus).
- `docs/specs/006-groupe-a-8.md` (critères 9, 25, 40 ; tâches 6, 7, 21, 25 ; T10), `docs/specs/006-experience-deconnexion.md`.
- ADR 0002, 0006, 0007, 0008, 0010, 0014, 0015, 0016, 0017.
- Code lu sur `feat/006-last-stand-display` (bc63d95) : `sb_sim` (`lib.rs`, `games/last_stand.rs`), `sb_net` (`session.rs`, `rollback.rs`, `input.rs`, `counters.rs`, `transport/`), et GGRS **0.13.0**, la version figée du dépôt.
- Relecture du 25 décembre 2026, sur `main` (d6d7481), lecture seule, rien n'a été lancé : GGRS 0.13.0 dans le registre cargo local (`network/protocol.rs`, `input_queue.rs`, `sync_layer.rs`, `sessions/p2p_session.rs`), l'essai `crates/sb_net/tests/injection_experiment.rs`, `.github/workflows/ci.yml`.

**Marques.** **(Hugo, n° N)** : décidé par Hugo. **(P)** : proposition de cette spec, à confirmer. **(H)** : valeur de travail, à régler en test. **[code]** : constaté en lisant le code. **À prouver** : règle tirée d'une lecture, jamais exécutée ; la tâche qui la prouve est nommée. Le reste est de la conception. Les (P) qui touchent le joueur sont triées en fin de document, en trois tas : **question ouverte** pour Hugo, sans réponse ; **prise par le producteur**, à confirmer par Hugo à son retour ; **provisoire**, détail pris et à corriger par lui. Dans le texte, « n° N pour Hugo » renvoie à ces tas.

**Pas et images.** L'image GGRS `f` porte les entrées qui font passer le jeu du pas `f` au pas `f + 1`. « Le bot reprend à l'image `f` » veut dire : le pas `f + 1` est le premier joué par le bot. Les seuils sont en images, 60 par seconde, sauf celui de l'accusé répété, compté en passages de l'enveloppe : un éliminé bloqué ne joue plus d'images (choix 6, règle D).

**Vocabulaire.** `X` : le joueur parti. `G` : l'ensemble des joueurs partis, tel qu'une machine le connaît. **Survivants** : les machines encore reliées, donc hors de `G`, éliminés compris. **Entrée réelle** : entrée décodée dans un message de la machine du joueur, jamais fabriquée par une enveloppe. `L_i` : la dernière image dont la machine `i` a reçu l'entrée réelle de `X`. **Éliminé confirmé** chez une machine : `is_active` est faux pour lui et `ranking()` est vide dans le dernier état confirmé de cette machine. **Délai de silence** : 3 s (P), soit 180 images. **Départ établi** chez une machine : elle a reçu le `Leave` du joueur, ou n'a reçu aucun message de lui pendant tout le délai de silence.

## Ce que Hugo a décidé

| Règle | Réponse |
| --- | --- |
| Le bot reprend le stickman tout de suite, la manche continue | n° 22, 24 ; GDD p. 3 |
| Le bot reste « jusqu'à la fin du jeu ». Un jeu compte ses manches : Last Stand se joue en 3 manches, points cumulés | fiche p. 7 ; GDD p. 20 |
| Le bot n'est là que « le temps du jeu ». Les autres choisissent « de faire une pause jusqu'à son retour ou de continuer sans lui » | GDD p. 3. **Cette spec ne fait pas le retour : écart avec le GDD, à confirmer (question 7)** |
| Les points gagnés par le bot comptent pour le joueur parti | n° 22 |
| Aucune pénalité pour celui qui part | n° 24 |
| On n'attend pas un joueur déjà éliminé | n° 22 |
| Moins de 2 humains : la manche s'arrête, le dernier humain gagne, les autres sont classés dans l'ordre de sortie | série 2, n° 26 |
| « Quitter » : départ immédiat après confirmation, bot en groupe | n° 59 |
| Un éliminé regarde la fin de la manche ; jamais plus de 60 s d'attente | fiche p. 7 ; GDD p. 26 |
| Duel : pause automatique, forfait si le joueur ne revient pas après 60 s, forfait immédiat s'il quitte ; jamais de bot (« l'exception à la règle du bot ») | fiche p. 6 ; n° 33, 59 |
| Après une déconnexion, les autres peuvent voter une pause, 60 s au plus | n° 22 ; fiche p. 7 (sans mention de partie privée) |
| Menu Échap : « Demander une pause » en partie privée, vote à la majorité, 60 s au plus | n° 57 ; GDD p. 4 |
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
/// Faux quand les entrées de cet emplacement ne changent plus rien, pour toujours.
fn is_active(&self, slot: usize) -> bool { true }
```

**`is_active` de Last Stand, sans rien deviner** [code, `last_stand.rs`, lu le 25 décembre 2026] : `over_at == 0 && eliminated_at == 0` pour cet emplacement.

- **Vrai** pour un joueur projeté ou en parade ratée, dont le déplacement est pourtant ignoré un moment (`:918-943`), et pour un joueur accroché, où seul le saut agit (`:964-978`) : ses entrées compteront de nouveau.
- **Faux pour tous, vainqueur compris, dès la fin de la manche** : après elle, `advance` ne lit plus aucune entrée (`:898-903`). Une fois faux, il le reste : aucun des deux champs ne revient à 0.
- `slot` hors bornes : panique, comme `contender_view`. Les valeurs par défaut du contrat ne vérifient rien.
- « Faux pour tous à la fin » change plusieurs règles du réseau : voir le choix 6, « Éliminé et manche finie ».

`sb_net` appelle `bot_input` juste avant `advance`, sur l'état d'avant le pas, et donne le résultat au jeu à la place de l'entrée de `X`.

| Sujet | Effet |
| --- | --- |
| Déterminisme | Le bot suit les garde-fous de `sb_sim` (entiers, pas de hasard, pas d'horloge). Même état, donc même entrée ; un rollback la recalcule |
| État | Aucun champ ajouté, aucun tirage consommé : la taille et les sommes ne changent pas |
| `SIM_VERSION` | Reste à 9 : les règles et les fichiers figés ne bougent pas |
| Contrat | Le jeu ne sait pas quels emplacements sont des bots (ADR 0015, point 12, respecté). Bac à sable et Sabre gardent les valeurs par défaut |
| Replay | Il garde les entrées que le bot a jouées : format inchangé, et un replay reste juste si le bot est réglé plus tard |

Ce qu'on accepte : le replay ne dit pas quand le bot a pris la main, et deux versions du jeu dont le bot diffère se désynchronisent (« Pris, réversible », n° 6).

**Alternative sérieuse : le bot dans l'état et dans `advance`.** On perd en la rejetant un bot doté d'une mémoire et un replay qui montre la reprise. Elle coûterait un champ « bot » par emplacement, une information réseau dans la simulation, `SIM_VERSION` 10, et des replays cassés à chaque réglage du bot.

**Autre alternative : une seule machine joue le bot et envoie ses entrées.** On perd la tolérance à des versions différentes. Elle coûterait une élection, un trajet réseau de plus et une nouvelle panne si cette machine part.

### 2. À quel pas : la dernière image reçue par au moins un survivant (P)

**Règle.** `L` est le **maximum** des `L_i` des survivants. Toutes les machines jouent les vraies entrées de `X` jusqu'à l'image `L`, puis le bot **à partir de l'image `L + 1`, soit au pas `L + 2`**.

Pourquoi le maximum : une machine n'avance jamais de plus de 8 images après `L_i`, et `L ≥ L_i`. L'entrée qui lui manque est donc toujours dans sa fenêtre de retour, et aucun pas déjà confirmé n'est rejoué. Le minimum, celui de GGRS, oblige au contraire les mieux servis à revenir sur des pas confirmés : c'est la panique observée.

**GGRS n'apprend jamais le départ.** `sb_net` enveloppe déjà le socket donné à GGRS et lit déjà la forme de ses messages (`counters.rs`) [code]. La même enveloppe fait vivre `X` pour GGRS. Étapes, sur chaque survivant :

1. **Détection.** `X` entre dans `G` pour l'une de ces trois raisons. Il envoie `Leave` parce qu'il quitte (répété quelques fois). Ou il se tait pendant le délai de silence, 3 s (P) : aucun message de lui, de quelque sorte que ce soit ; certaines machines attendent alors 30 ou 60 images de plus avant de l'accuser (« Un seul lien coupé », plus bas). Ou, s'il est un éliminé confirmé, il laisse 100 de nos entrées sans accusé (choix 6). Les délais de déconnexion de GGRS sont mis hors d'atteinte dans une partie à bot. Le silence se mesure sur l'horloge réelle, mais il ne décide que du **moment** de la négociation, jamais du pas de reprise.
2. **Gel.** L'enveloppe jette tout nouveau message de `X`, rapports compris, et les envois vers lui. `L_i` ne bouge plus. Seul `Excluded` part encore vers lui (choix 3). Deux choses restent relevées chez un joueur gelé : son `Leave`, et l'heure de son dernier message. Elles servent à établir son départ (choix 5).
3. **Rapport.** La machine envoie à chaque survivant, par un canal à nous (choix 3), et renvoie jusqu'à réponse : l'ensemble `G` des partis, et pour chacun `L_i`, les 128 dernières entrées reçues, et la décision entière si elle est déjà prise. **Un rapport ne porte que des entrées réelles** (règle C, P) : ni comblement, ni marqueur, ni entrées vides mises à la place d'un éliminé (choix 6).
4. **Décision.** Quand elle a un rapport de tous les survivants **avec le même `G`**, elle calcule `L`. **La décision porte `L` et les entrées de `X`**, depuis la dernière image de la machine la moins servie jusqu'à `L`. Sans elles, une machine qui adopte la décision après le départ du mieux servi n'aurait nulle part où les trouver. Si deux rapports donnent une entrée différente pour la même image, `X` a envoyé deux versions : chaque GGRS garde la sienne pour de bon, aucun choix ne rattrape l'autre. La session s'arrête pour tous avec une erreur nommée.
5. **Comblement.** L'enveloppe donne à GGRS un message d'entrées « venu de `X` » avec les images `L_i + 1` à `L`, prises dans la décision. Elle ne lui donne jamais une image qu'il a déjà : si elle avait remplacé `X` éliminé, ces images portent déjà l'entrée vide, et le jeu les ignore (choix 6, règle C).
6. **Pair virtuel.** Ensuite, avant chaque passage au réseau, elle fournit pour `X` un **marqueur** (bit 12 de `NetInput`, ou bit 13, aujourd'hui invalides ; le même pour toute la reprise), assez loin pour que le jeu n'attende jamais `X`, et accuse réception de nos entrées à sa place.
7. **Traduction.** `apply_requests` remplace le marqueur par `game.bot_input(slot)`, seulement si l'emplacement est dans la table des reprises et que l'image est ≥ `L + 1`. Un marqueur reçu dans tout autre cas se lit comme l'entrée vide : un joueur ne peut pas demander à être joué par le bot.

Le marqueur est nécessaire, une entrée vide ne suffirait pas : si `X` ne touchait à rien, GGRS aurait déjà prédit une entrée vide, n'y verrait aucune erreur et ne rejouerait pas ces pas avec le bot. Après la reprise, `HeldPredictor` garde le marqueur tel quel [code].

**Choix du marqueur.** Il doit différer de ce que GGRS a **prédit**, donc de `HeldPredictor::predict(entrée de l'image L)`, ou de l'entrée vide si `L = -1`. Le comparer à la dernière entrée reçue ne suffit pas : `HeldPredictor` efface les bits 4, 6, 8 et 10, donc `BOT | 1<<4` fait prédire `BOT`. Deux marqueurs suffisent, puisqu'il n'y a qu'une prédiction à éviter. L'entrée de l'image `L` est dans la décision : toutes les machines choisissent le même marqueur, même si elles n'avaient pas reçu la même dernière entrée. Une machine qui avait prédit autre chose a de toute façon une erreur à corriger avant `L + 1`, et rejoue.

**Pendant le délai de silence (3 s, valeur de travail ; question 1 pour Hugo).**

- Un seul message remet le compte à zéro. Une machine vivante en envoie au moins un toutes les 200 ms, même sans entrée (`KEEP_ALIVE_INTERVAL` et rapports de qualité de GGRS) [code]. Le silence veut donc dire : réseau coupé, jeu tué ou jeu figé.
- Si `X` est encore en jeu, chaque machine avance de 8 images au plus après sa dernière entrée, puis le jeu se fige pour tous [code]. Les éliminés qui regardent se figent avec lui. Le texte d'attente actuel s'affiche (choix 7) ; aujourd'hui la session signale l'interruption après 1 s (`DISCONNECT_NOTIFY_DELAY`) [code].
- Si `X` reparle avant la fin du délai, le jeu reprend et personne n'est remplacé. La correction ne dépasse pas 8 images.
- À la fin du délai, `X` entre dans `G` et ne revient plus (question 7 pour Hugo). Le jeu reste figé jusqu'à la décision : 500 ms de plus au pire (H, critère 4), après 30 ou 60 images d'attente en plus dans les cas du critère 4 bis.
- Si `X` est un éliminé confirmé, personne ne l'attend : rien ne se fige (choix 6).
- Alternative : 10 s. On pardonne plus de coupures courtes, mais les autres restent figés d'autant.

**Un seul lien coupé : qui accuse, et quand (P, à prouver, tâche 9).** Une machine `A` n'entend plus `Y`, et entend encore au moins un autre joueur. Elle ne sait pas si `Y` est mort ou si seul leur lien est coupé : la règle vaut donc pour tout silence. Elle lit son dernier état confirmé. Après le délai de silence, elle met `Y` dans `G` :

| `A` | `Y` | Quand |
| --- | --- | --- |
| en jeu | éliminé | Tout de suite. Si le jeu avance, plus tôt : dès 100 entrées sans accusé (choix 6) |
| en jeu, plus petit emplacement | en jeu | Tout de suite |
| en jeu, plus grand emplacement | en jeu | 30 images plus tard (H) |
| éliminée | en jeu | 60 images plus tard (H) |
| éliminée | éliminé | Si le jeu avance : dès 100 entrées sans accusé, chacune de son côté (choix 6), donc avant ce tableau. Si le jeu est figé : le plus petit emplacement tout de suite, le plus grand 30 images plus tard (H) |

Si `A` n'entend plus personne, il n'y a rien à arbitrer : c'est le câble débranché (« Connexion perdue », choix 5 ; n° 10 pour Hugo). Pendant cette attente, `A` écoute les autres. Si `Y` entre dans un `G` reçu, `Y` était mort pour tous : elle l'adopte. Si elle reçoit `Excluded`, seul le lien était coupé, et c'est elle qui sort (choix 3). Trois issues, pour un lien coupé **dans les deux sens** :

- **Un éliminé cède toujours à un joueur en jeu** (règle B). Limite : la fenêtre de l'élimination, plus bas.
- Entre deux joueurs en jeu, le plus grand emplacement cède, et un seul des deux sort (P, pris par le producteur ; n° 8 pour Hugo).
- Entre deux éliminés, **les deux sortent** quand le jeu avance : chacun abandonne l'autre à 100, avant tout arbitrage. C'est ce que donnent les règles sans rien ajouter ; la question 12 pour Hugo reste ouverte. S'ils étaient les deux seuls autres humains, il n'en reste qu'un : la manche s'arrête et le joueur en jeu gagne (n° 13 pour Hugo). Un seul sort, le plus grand emplacement, quand le jeu est figé par un autre départ : l'abandon à 100 ne joue pas, le tableau s'applique.

Précisions :

- Les 30 et 60 images laissent à `Excluded` le temps de deux trajets, par un tiers. Si elles sont trop courtes, les accusations se croisent et les deux sortent : sûr avant d'être doux.
- **Ce que voit un joueur.** Le muet est en jeu, donc le jeu est figé. S'il a un plus petit emplacement que tous les survivants **en jeu**, le gel dure 30 images de plus (0,5 s) : les éliminés, eux, attendent 60 images et n'accusent pas avant. S'il ne reste **aucun survivant en jeu**, seuls des éliminés accusent : 60 images de plus (1 s). Critère 4 bis ; question 1 pour Hugo ; « Pris, réversible », n° 11.
- **Coupure à sens unique.** L'ordre des emplacements ne vaut que si le lien est coupé dans les deux sens. Si un seul sens est coupé, seul celui qui n'entend plus l'autre accuse. L'autre reçoit encore un message toutes les 200 ms au moins [code] : pour lui, il n'y a pas de silence. **C'est donc celui qu'on n'entend plus qui sort, même s'il a le plus petit emplacement** ; il sort alors 30 images plus tard. Entre un éliminé et un joueur en jeu, **si le jeu avance**, l'éliminé sort dans les deux cas : ses accusés n'arrivent plus, ou n'avancent plus, et il est abandonné à 100. **Si le jeu est figé par un autre départ**, l'abandon ne joue pas : quand c'est l'éliminé qui n'entend plus le joueur en jeu, il l'accuse après le délai de silence plus 60 images (3 s + 1 s), et le joueur en jeu sort. Accepté (P) : cas limite. Critère 9 ter. Alternative : celui qu'on entend encore voit que ses accusés n'avancent plus, et accuse lui aussi ; le plus grand emplacement céderait alors toujours, au prix d'un second détecteur à prouver.
- **Chaque machine juge sur son propre état confirmé.** Trois cas quand le lien tombe près de l'élimination de `E`, face à `B` en jeu :
  - `E` l'a confirmée, `B` non. `B` croit `E` en jeu et l'accuse au plus tard après 30 images, avant les 60 de `E`. `E` sort.
  - `B` l'a confirmée, `E` non. `B` n'attend plus `E` et l'abandonne à 100, avant toute accusation. `E` sort. Si le jeu est figé par un autre départ, l'abandon ne joue pas : les accusations peuvent se croiser et les deux sortent (cas limite, accepté).
  - **Aucun des deux ne l'a confirmée.** Le lien est tombé pendant que les dernières entrées d'avant l'élimination étaient en route : quelques images. Les deux se croient en jeu et le jeu se fige. Si `E` a le plus petit emplacement, il accuse le premier : **`B`, en jeu, est remplacé par un bot, et `E`, éliminé, reste.** La règle B ne tient pas dans cette fenêtre. Accepté (P) ; critère 9 quinquies ; n° 8 pour Hugo. Alternative : un tiers qui a confirmé l'élimination refuse l'accusation ; mais `G` ne grandirait plus par simple union, et l'unicité de la décision serait à reprouver.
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

**Trois pièges trouvés en lisant GGRS**, couverts par la tâche 1, un témoin chacun (« Tâche 1 : résultat ») :

- L'avance annoncée par `X` reste figée à sa dernière valeur, et GGRS prend le maximum des pairs : un `X` qui était en retard ferait ralentir les survivants pour toujours. L'enveloppe envoie donc aussi un rapport de qualité neutre « venu de `X` ».
- Les entrées sont codées par différence avec l'image précédente : la première image injectée doit être codée sur la vraie entrée `L_i`, ou sur l'entrée vide si rien n'a été reçu.
- Chaque message porte un numéro propre à la connexion : l'enveloppe doit l'avoir relevé dans un vrai message de `X`.

**Unicité de la décision.** Trois règles la garantissent :

- `G` ne fait que grandir, par union avec les `G` reçus. S'il grandit, les anciens rapports ne permettent plus de décider : chacun en refait un.
- Le rapport d'une machine pour un `G` donné ne change plus une fois envoyé, sauf pour y ajouter une décision prise avant lui.
- Une décision déjà prise est recopiée dans tous les rapports suivants et adoptée telle quelle par qui la lit.

**Alternative sérieuse : une copie corrigée de GGRS** (option 1 de l'ADR 0016). On perd en la rejetant un traitement propre, sans message fabriqué. Elle coûterait une dépendance à maintenir, et demanderait quand même un accord sur l'image. C'était la solution de repli si la tâche 1 échouait. Elle a réussi ; le repli redevient utile si la négociation ou `Session` montrent un défaut de l'injection.

**Autre alternative : l'hôte décide** (plan B de l'ADR 0016). Plus simple à raisonner ; mais tout le réseau change et le départ de l'hôte devient le cas difficile.

### 3. Un canal de groupe à côté de GGRS (P)

Les messages `Leave`, `Report` et `Excluded` passent par les mêmes transports (mémoire, UDP, Steam), non fiables, renvoyés jusqu'à réponse. Leur en-tête porte un numéro de sorte que GGRS n'utilise pas (il en utilise 0 à 7) : une version sans canal les jette comme illisibles, sans panique. Mêmes limites que `transport::wire` : 4 096 octets au plus, expéditeur connu seulement.

**`Excluded` (P).** Toute machine qui a `Y` dans son `G` le lui dit : 3 fois quand `Y` y entre, puis en réponse à ses messages, une fois toutes les 30 images au plus (H). C'est le seul envoi vers un joueur gelé. La machine qui reçoit `Excluded` envoie `Leave` aux autres, puis finit sa session avec une erreur nommée ; son joueur voit un message clair (tâche 17, provisoire n° 11 pour Hugo). La réception se code avec l'envoi, avant tout ce qui s'en sert (tâche 7b). C'est ainsi qu'apprennent leur sort : le joueur remplacé dont le réseau revient (critère 10), celui qui cède sur un lien coupé (choix 2), l'éliminé abandonné (choix 6). Un pair hostile peut donc faire sortir un joueur : ce n'est pas pire que le risque 6.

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
- **Humain** = joueur encore connecté, éliminé compris (P, pris par le producteur ; n° 2 pour Hugo). La session continue tant qu'il en reste 2.
- **Un joueur de `G` ne sort du compte des humains que quand son départ est établi** (P, technique) : `Leave` reçu de lui, ou aucun message de lui pendant tout le délai de silence. Pour un joueur muet, c'est déjà le cas quand il entre dans `G`. Pour un éliminé abandonné à 100 entrées (choix 6), non : l'abandon seul ne finit aucune manche et ne désigne aucun vainqueur (critère 16 bis).
- **Moins de 2 humains** (Hugo, série 2, n° 26) : la manche s'arrête. Qui gagne dépend du dernier départ (point suivant). Si c'est un `Leave`, le dernier humain gagne, même s'il était déjà éliminé (P, producteur ; n° 3 pour Hugo), et même si le dernier autre humain était un éliminé qui a perdu le spectacle sans l'avoir voulu (P, producteur ; n° 13). Il n'y a plus qu'une machine, donc aucun accord à trouver ; `sb_net` calcule ce classement hors du jeu. Ordre des autres (P, producteur ; n° 4) : ceux encore en jeu (bot, ou joueur qui vient de partir), le dernier parti devant ; puis les éliminés, le dernier éliminé devant ; à égalité, l'ordre des emplacements.
- **Le dernier départ** (P, producteur ; écart avec la réponse n° 26 de Hugo ; n° 10 pour Hugo). Quand on passe de 2 humains à 1, seul ce dernier départ établi compte. Par `Leave` : le joueur restant gagne. Par silence, sans avoir quitté : « Connexion perdue », sans vainqueur ni classement. Raison : on ne peut pas savoir lequel des deux est en panne. Alternative : la victoire au joueur restant dans les deux cas.
- Les départs d'avant ne comptent pas, `Leave` ou silence. Si deux départs sont établis au même passage et que l'un est un silence, c'est le silence qui compte (P, technique). Cette règle ne joue que pendant la manche : une fois le classement acquis, plus aucun départ ne le change (choix 6, « Éliminé et manche finie »).
- **Ces règles de fin sont prises par le producteur, à confirmer par Hugo** (n° 2, 3, 4, 10 et 13). La tâche 11 se code sans l'attendre : chaque choix y tient dans une fonction ou une constante à part, pour se changer seul.
- **Avant la tâche 11** (P, technique) : quand il reste moins de 2 humains, la session finit avec une erreur nommée, sans vainqueur ni classement, comme l'arrêt d'aujourd'hui (tâche 7b). Cet arrêt reste utile : les tâches 7b, 8, 9 et 10 sont fusionnées avant la 11, et une session ne doit pas continuer seule entre-temps. La tâche 11 le remplace.
- Un groupe commencé à 2 joueurs n'a jamais de bot.

### 6. Le joueur déjà éliminé (P sur le moyen, Hugo n° 22 sur la règle)

Dès que l'élimination de `X` est **confirmée**, chaque machine fournit elle-même des entrées vides à sa place et ne lit plus les siennes. Aucun accord n'est nécessaire pour cesser de l'attendre : ces entrées ne changent plus l'état. `apply_requests` remplace par l'entrée vide toute entrée d'un emplacement inactif, pour que journaux et replays restent identiques. Cela vaut jusqu'à la fin de la session : si les manches s'enchaînent un jour dans une même session, il faudra rendre la main au début de chaque manche.

**Éliminé et manche finie : deux états à ne pas confondre** (P, technique, à prouver : tâches 10 et 11). `is_active` est faux dans les deux. Dans cette spec, « éliminé confirmé » ne désigne que le premier.

| | Éliminé confirmé | Manche finie |
| --- | --- | --- |
| Ce que lit la machine, à un pas confirmé | `is_active(slot)` faux, `ranking()` vide | `ranking()` non vide |
| Qui | Cet emplacement | Tous, vainqueur compris |
| Entrées vides fournies sur place, plus d'attente, aucun bot | Oui | Oui, pour tous : la machine avance seule |
| Abandon à 100, `G`, `Excluded`, règle B | Oui | Le même geste, pour ne pas laisser GGRS déclarer un muet déconnecté à la 129e entrée |
| Effet sur ce que voit le joueur | L'abandonné perd le spectacle | **Aucun sur le classement, qui est acquis** |

« Faux pour tous à la fin », règle par règle (lu dans `last_stand.rs`, non exécuté) :

- **Plus personne n'attend personne : tient.** Le jeu ne lit plus les entrées. Le retard se lit par sa seconde définition (aucune vraie machine en jeu).
- **Abandon à 100 : casse sans règle en plus.** Après la fin, une machine figée 1,67 s (écran de résultat qui charge, fenêtre déplacée) serait abandonnée, exclue, et finirait sur une erreur au lieu du classement. Son départ ferait aussi baisser le compte des humains : la règle du dernier départ remplacerait ou jetterait un classement déjà joué.
- **Règle B : casse de même.** Après la fin, tous sont inactifs : deux joueurs dont le lien tombe s'abandonnent l'un l'autre et sortent tous les deux.
- **« Éliminé confirmé » : le mot devient faux** pour le vainqueur. D'où le tableau.
- **Résultat retenu (16 ter) : tient.** C'est l'état « manche finie », avant l'annonce.
- **`X` part après la fin : tient.** Aucun bot, son emplacement est inactif.

**Règle : le classement acquis.** Il l'est quand la fin de manche est confirmée sur la machine et que le résultat n'est plus retenu (16 ter). Ensuite, ni `Excluded` reçu, ni la garde de file, ni un départ, ni « moins de 2 humains », ni la règle du dernier départ ne le changent ou ne l'effacent. La session finit comme aujourd'hui après une manche : le classement reste, avec le bandeau du pont [code, `after_round_banner` : « J2 est parti. La manche est finie, le classement reste. »]. Le geste technique ne change pas : la machine abandonne à 100, fabrique les accusés, répond encore aux rapports des machines en retard, et envoie `Leave` si elle reçoit `Excluded`.

**Cas accepté** (P). Un joueur encore en jeu au pas de fin (le vainqueur, le dernier tombé), dont la machine se fige plus de 1,67 s avant d'avoir elle-même confirmé la fin. Les autres l'ont confirmée, ne l'attendent plus et l'abandonnent à 100 : il reçoit `Excluded` et finit sans voir le classement. Chez les autres, sa place est la bonne. Un pas plus tôt, on l'aurait attendu 3 s.

**Alternative : `is_active` reste vrai après la fin pour ceux qui étaient en jeu** (`eliminated_at == 0` seul). Ce cas accepté disparaît. On perd le sens simple du contrat (faux = entrées sans effet), et un vainqueur qui part après la fin fait attendre les autres 3 s sur une scène finie, où la simulation n'avance plus que son numéro de pas (`:898-903`) ; ce que l'affichage anime encore à ce moment n'est pas vérifié. Le bot inutile s'évite par une condition (aucune reprise si `ranking()` n'est pas vide). Le coût est donc faible : le producteur garde le premier choix (P), qui se change dans un terme de `is_active` et ses tests de fin de manche.

**Manches suivantes (question 14 pour Hugo).** Aujourd'hui une session joue une seule manche ; l'enchaînement des 3 manches n'est pas codé (spec 006, hors périmètre, jalon 6). La règle écrite est celle de Hugo : le bot joue « jusqu'à la fin du jeu » (fiche p. 7), donc aussi les manches suivantes. Un joueur de `G` a fini sa session : aux manches suivantes du même jeu, un bot joue son emplacement dès le premier pas, et les points vont au joueur (n° 22). **À la lettre, cela vaut aussi pour l'éliminé abandonné** (P), qui n'a pourtant pas choisi de partir : c'est la question 14. Un éliminé resté connecté rejoue lui-même la manche suivante. Aucune tâche de cette spec n'en dépend : à spécifier avec l'enchaînement.

**Tant que sa machine répond, ses accusés de réception sont les siens.** Les fabriquer ferait oublier à GGRS des entrées qu'elle n'a pas reçues : au premier paquet perdu, son spectacle se fige (vu dans l'essai). Règles (P) :

- L'enveloppe ne garde de ses messages d'entrées que l'accusé, et met à 0 l'avance de ses rapports de qualité. Elle ne fabrique **aucun** rapport de qualité tant que la machine est là : GGRS y répondrait à la vraie machine, qui paniquerait sur un aller-retour absurde (cette panique a été montrée en duel par `dir-reseau` ; le filtre est dans la spec 014).
- À 100 de nos entrées sans accusé (H, 1,67 s), sa machine est abandonnée : gel, puis accusés fabriqués. GGRS la déclarerait déconnectée à la 129e. Son spectacle s'arrête ; elle doit voir un message clair, et les autres ne remarquent rien. Son statut est fixé plus bas (« Abandon = départ »).
- Sa machine joue deux pas par passage tant qu'elle a plus de 4 pas de retard. Sans cela, des pauses répétées débordent ses propres files et GGRS panique chez elle. **Retard** (P, à prouver, tâche 10) : la plus petite des dernières images reçues d'une vraie machine **en jeu**, moins l'image courante. Les joueurs de `G` et les éliminés déjà remplacés ne comptent pas : leurs entrées sont fabriquées sur place. L'essai lisait le retard sur une autre machine, ce qu'une vraie session ne peut pas faire.
- **S'il ne reste aucune vraie machine en jeu** (des bots en jeu, 2 éliminés ou plus qui regardent), ce minimum n'existe pas : chaque machine fabrique toutes les entrées et avance seule. Le retard est alors (P, à prouver, tâche 10) : la **plus grande** des dernières images d'entrée vues dans les messages des autres survivants, moins l'image courante. Ces messages ne sont plus lus pour le jeu, mais l'enveloppe relève quand même leur dernière image. Le plus avancé donne le rythme, les autres le rejoignent (critère 14 quinquies). Un survivant qui annoncerait une image absurde ferait seulement jouer deux pas par passage : le jeu ne change pas.

**Reste une attente.** Un éliminé encore connecté est un survivant : si un autre joueur part, la décision attend aussi son rapport. S'il est figé à ce moment-là, les autres attendent son retour ou la fin de son délai de silence (3 s, P) : c'est l'exception du critère 4. L'abandon à 100 ne joue pas ici : plus aucune entrée ne s'ajoute une fois le jeu bloqué [code]. Non essayé ; « Pris, réversible », n° 8.

#### Règles de l'éliminé encore connecté (25 décembre 2026)

Toutes sont techniques, (P), prises par le producteur, tirées d'une lecture de GGRS et de l'essai. **Essayées en mémoire par la tâche 1b** : la règle A tient, la règle D tient sans perte. La règle D y a été exécutée à 4 passages, sans perte, à 3, 5 et 8 joueurs. Avec pertes : mesure à la main, à 3 et 5 joueurs. **Essayés de même par la tâche 1c** : la règle C et l'abandon dans `G` tiennent, à 3, 5 et 8 joueurs, sans le délai de 500 ms ni `Excluded`. **À prouver** : la règle B (tâche 9). La règle B est au choix 2 (« Un seul lien coupé »), `Excluded` au choix 3.

**Seuils.**

| Seuil | Valeur | Pourquoi cette valeur |
| --- | --- | --- |
| Abandon d'un éliminé confirmé | 100 de nos entrées sans accusé (H) | Sous la 129e, où GGRS le déclare déconnecté : 28 images de marge. Le compte monte d'une image par passage, de deux quand la machine qui compte est elle-même en rattrapage : il ne peut pas sauter de 99 à 129. Au-dessus des 70 pas de pause que l'essai rattrape, et des 60 tours de coupure que la règle D doit tenir, sans perte |
| Garde de file (règle A) | écart de 112 images (H) | Sous 127, où la file de GGRS panique. Relu après `advance_frame`, l'écart vaut 126 à la panique (exécuté, tâche 1b) : 13 images de marge. Au-dessus de 100 : après **un seul** silence, l'abandon passe d'abord, avec 12 images (0,2 s) pour le trajet d'`Excluded` sur un lien à 150 ms. Mais les deux seuils ne comptent pas la même chose. L'abandon compte nos entrées sans accusé, et l'accusé part dès la réception. La garde compte le retard du jeu de l'éliminé sur ce qu'il a reçu, donc sur l'image jouée. **La garde peut donc se déclencher sans aucun abandon** : deux pauses de 70 pas à 26 passages d'écart ou moins, à 3 joueurs, dépassent 112 (exécuté : arrêt à 26, rattrapage à 27), alors qu'aucune machine n'a compté 100 |
| Rapport | 128 entrées réelles | Plus que la garde : une machine encore en vie n'a jamais plus de 112 images à combler |
| Accusé répété (règle D) | 4 passages sans accusé parti (P, producteur, 25/12) | Le quart des 16 images de référence de GGRS ; plus court que sa relance de 200 ms. À 8, avec des pertes, 8 parties simulées sur 600 abandonnaient l'éliminé à tort (critère 14 ter) |

**Abandon = départ (statut de l'abandonné).** L'éliminé abandonné **entre dans `G`**, comme un joueur muet (choix 2, étape 1). La suite est le chemin commun : gel, rapport, `Excluded`. Les accusés fabriqués commencent tout de suite, sans attendre la décision : ses entrées sont déjà remplacées. `G` se répand par union : toutes les machines l'abandonnent, et il n'est plus un survivant. **Personne n'attend son rapport**, ni pour lui, ni pour un autre départ.

- Pourquoi `G` : la machine qui l'abandonne jette ses messages, rapports compris. Si elle attendait encore son rapport, elle ne déciderait plus jamais. Et une décision demande le même `G` partout (choix 2, étape 4).
- La négociation ouverte pour lui est celle de tout départ. Là où son élimination est confirmée, elle ne fige rien et ne change rien au jeu. Elle sert aux machines en retard, qui reçoivent par la décision ses dernières entrées réelles.
- **Ce que voit un joueur.** L'éliminé perd le spectacle sur toutes les machines, même si un seul lien était mauvais. Il l'aurait perdu de toute façon : sans les entrées d'un joueur en jeu, sa partie n'avance plus (le relais est hors périmètre). Les autres ne voient rien, tant qu'il reste 2 humains sans lui ; sinon la manche s'arrête (n° 13 pour Hugo).
- Alternative : l'abandon reste local, hors de `G`. Deux éliminés dont le lien mutuel est coupé garderaient le spectacle. Mais il faudrait deux listes de survivants, et l'éliminé à moitié servi panique (point A).

**Abandon et fin de manche (P, technique ; n° 13 pour Hugo ; n° 10 tranché à la place de Tom).** L'abandon met l'éliminé dans `G`, mais ne l'ôte pas du compte des humains : il faut un départ établi (choix 5). Sans cela, l'abandon à 100 images finirait une manche avant les 3 s du délai de silence.

- Attendre les 3 s avant d'abandonner n'est pas possible : GGRS déclare l'éliminé déconnecté à la 129e entrée sans accusé, soit 2,1 s.
- **Ce que devient l'éliminé entre l'abandon et le départ établi.** Il est gelé : ses messages sont jetés, sauf `Leave`, et l'heure du dernier est gardée. Ses accusés sont fabriqués. `Excluded` part vers lui. Si sa machine vit, elle répond `Leave` : le départ est établi en un aller-retour. Sinon, il l'est à la fin du délai de silence.
- **Ce que ça coûte.** Un éliminé perd le spectacle après 1,67 s sans répondre, un joueur en jeu n'est remplacé qu'après 3 s. Et c'est sans retour : une fois ses accusés fabriqués, GGRS a oublié les entrées qu'il n'a pas reçues (témoin « vrais accusés » de la tâche 1).
- **Cas 1.** `X` est un bot, `B` joue, `E` regarde et se fige 1,7 s. `B` l'abandonne à 100. Aucune fin avant 3 s de silence de `E`, ou son `Leave`. À son retour, `E` reçoit `Excluded` et répond `Leave` : il reste 1 humain. La manche s'arrête et `B` gagne (P, producteur ; n° 13 pour Hugo ; tâche 11).
- **Cas 2.** `B` joue seul contre des bots devant 2 éliminés, et débranche son câble. Il les abandonne à 100, mais aucune fin faute d'humains ne tombe avant 3 s. À 3 s, le dernier départ établi est un silence : « Connexion perdue » (règle du dernier départ, choix 5).
- **Cas 2, suite : la manche finit seule chez `B`.** Chez lui, toutes les entrées des autres sont fabriquées : son jeu avance sans personne, et la manche peut finir normalement, avec un classement, avant les 3 s. Pendant ce temps, les autres remplacent `B` par un bot et jouent une autre fin : **deux vainqueurs**. Il suffit pour cela que le sens `B` vers les autres soit coupé : `B` reçoit encore leurs messages.
- **Règle du résultat retenu** (P, à prouver, tâche 11). À la fin d'une manche, la machine **retient le résultat** tant qu'aucun autre humain n'a accusé ses entrées jusqu'au pas de fin. L'accusé est celui de GGRS (`ack_frame`), que `acked_frame` sait lire ; `sb_net` ne le relève aujourd'hui que sur les messages envoyés (`counters.rs:113-116`), il faudra le relever aussi sur les messages reçus (tâche 11) [code]. Si nous étions en jeu, il prouve que cet humain a nos vraies entrées jusqu'à la fin (éliminés, nos entrées ne changent rien) : aucun bot ne nous a remplacés avant. Le résultat sort au premier de ces accusés. Il sort aussi quand il ne reste aucun autre humain et que le dernier est parti par `Leave` : notre résultat est alors le seul. Ce `Leave` libère le classement de la manche, il ne le remplace pas par la règle n° 26. Le résultat est jeté dans deux cas : le dernier autre humain part par silence (« Connexion perdue »), ou `Excluded` arrive (les autres nous ont remplacés). Dans une partie saine, l'attente est d'un aller-retour. Critère 16 ter.
- Reste possible, accepté : l'humain qui a accusé part à son tour avant d'avoir transmis nos entrées aux autres (cas limite « le seul à avoir reçu la fin des entrées de `X` part aussi »).
- Alternative 1 : fabriquer les accusés sans mettre l'éliminé dans `G` avant le délai de silence. Son sort est le même, il ne rattrape plus. Mais si un autre joueur part entre-temps, les autres attendent son rapport jusqu'à 1,3 s de plus, et il faut un état de plus par pair.
- Alternative 2 : l'enveloppe garde nos entrées et les renvoie elle-même à l'éliminé, au-delà des 128 de GGRS. Il tiendrait 3 s, comme un joueur en jeu. Coût : un message fabriqué de plus, à débit borné par la garde de file ; une tâche d'essai et une tâche de code.

**A. Garde de file.** Dans toute session, avant de donner à GGRS un message d'entrées, vrai ou fabriqué, l'enveloppe calcule l'écart : la dernière image que GGRS **saura décoder** dans ce message (pas la dernière écrite : après une pause, il n'en décode qu'une partie), moins `c` (choix 2, « Constantes »), relevé après le dernier `advance_frame`. Si l'écart dépasse 112, le message n'est pas donné. La machine envoie `Leave` (dans une partie à bot), puis finit sa session avec une erreur nommée ; son joueur voit un message clair. Posée dès la tâche 3b, la garde sert aussi hors des parties à bot, contre un paquet truqué qui ferait déborder la file (P, lu dans GGRS, non exécuté).

- Pourquoi : un éliminé qu'un joueur en jeu ne sert plus reste bloqué, mais reçoit encore les autres. Leur file atteint 128 en 2,1 s et GGRS panique chez lui [code]. Le plus souvent `Excluded` l'arrête avant ; la garde est le filet, quand `Excluded` ne passe pas.
- Elle vaut pour toute machine, mais seul un éliminé l'atteint : entre machines honnêtes qui s'attendent, l'écart ne dépasse pas 20.
- Elle se déclenche aussi sans abandon, sur un retard accumulé (tableau des seuils). **Ce que voit un joueur** : un éliminé dont la machine se fige deux fois plus d'une seconde, coup sur coup, perd le spectacle.
- Si `Excluded` arrive, il arrête l'éliminé avant la garde. Un test de la garde doit donc bloquer `Excluded` (critère 12 bis).
- **Note pour `net-dev`.** GGRS calcule `c` avant d'avancer l'image courante [code : `set_last_confirmed_frame` puis `advance_frame`, `p2p_session.rs`]. Relu par l'API après `advance_frame`, `c` peut valoir 1 de plus que la valeur dont GGRS s'est servi : l'écart calculé est alors trop petit de 1. C'est le cas d'un éliminé en retard, donc le cas de la garde. La panique arrive donc à un écart relu de 126 (exécuté, tâche 1b), et la marge est de 13 images ; ne pas réduire la marge sans en tenir compte.
- Alternative : laisser le pont attraper la panique, comme il le fait déjà pour tout appel à la session (ADR 0002 et 0011). Rien à calculer ; mais l'erreur ne serait plus nommée, et le critère 12 exclut la panique.

**C. Entrées réelles gardées à part.** L'enveloppe garde, pour chaque pair, ses 128 dernières entrées réelles, à côté de ce que GGRS a reçu. Quand elle remplace un éliminé, elle cesse de lire ses entrées : son `L_i` reste la dernière image réelle lue. Les entrées vides qu'elle fabrique n'entrent dans aucun rapport.

- Pourquoi : l'essai de la tâche 1 tirait ses rapports de ce que GGRS a reçu, fabriqué compris [code]. Si l'éliminé part juste après son élimination, la machine qui l'a déjà remplacé rapporterait des entrées vides, et une machine en retard ses vraies entrées. Les rapports se contrediraient et la partie s'arrêterait à tort pour tous (exécuté, tâche 1c).
- Pourquoi c'est sûr : une machine ne fabrique qu'après avoir confirmé l'élimination. Ces images sont donc ignorées par le jeu, et `apply_requests` écrit l'entrée vide dans le journal de toutes les machines.
- Pour un emplacement inactif, l'entrée vide l'emporte aussi sur le marqueur : aucun bot ne joue, et l'emplacement n'entre pas dans la liste des bots (critère 14).

**D. Accusé répété.** Dans une partie à bot, si aucun message portant un accusé (entrées, ou accusé seul) n'est parti vers un pair depuis 4 passages (P), l'enveloppe lui envoie un accusé seul : la dernière image que GGRS a décodée de ce pair. Le compte est en passages, pas en images de la session, qui n'avancent plus chez un éliminé bloqué. L'horloge exacte (lecture du réseau ou 1/60 s) se choisit en tâche 10b. La répétition se place dans l'enveloppe, pour partir aussi quand la partie n'avance pas.

- Pourquoi : GGRS n'accuse qu'en décodant, ou en envoyant ses propres entrées [code]. Entre machines qui s'attendent, l'avance sur le dernier accusé reçu ne dépasse pas la vingtaine d'images des « Bornes » (choix 2). Elle peut donc passer les 16 images de référence, mais le blocage se défait seul : le pair renvoie ses propres entrées toutes les 200 ms, et elles portent son accusé (lu, non exécuté). Personne n'attend l'éliminé : une machine en jeu peut le devancer de bien plus, et lui n'a plus d'entrées à renvoyer.
- Si le sens éliminé vers machine se coupe plus de 16 images, l'éliminé a jeté la référence qu'il lui faut pour décoder. Il ignore les messages suivants et n'accuse plus rien. Ses propres entrées sont déjà accusées par la machine, qui en tient de fabriquées en avance : GGRS n'a rien à lui renvoyer. Il reste figé jusqu'à l'abandon [code ; exécuté, tâche 1b].
- L'accusé répété donne à la machine une référence que l'éliminé a encore. Un accusé répété ou ancien ne retire rien de plus (`pop_pending_output`) [code].
- L'autre sens (machine vers éliminé) se répare seul : l'éliminé n'a rien reçu, sa référence est intacte.
- Alternative : abandonner l'éliminé dès 16 images sans accusé. Rien à fabriquer ; mais 16 images font 0,27 s, et la moindre gigue lui couperait le spectacle.

Alternative à tout le choix 6 : le même délai pour tous (P de T10, spec 006). Rien à ajouter au contrat, mais un éliminé qui part fige les autres, contre la réponse n° 22.

### 7. Affichage

La session expose la liste des bots (emplacement, pas de reprise). Godot la lit et la dessine : couleur du joueur gardée, marque « BOT » près du nom, texte court et neutre « J3 est parti, un bot le remplace ». Ni rouge-orangé ni jaune (ADR 0005). Pendant la négociation, le texte d'attente actuel suffit.

## Hors périmètre

- **Vote de pause.** Hugo en décrit deux, à ne pas confondre. Après une déconnexion, « les autres peuvent voter une pause », 60 s au plus (fiche p. 7, n° 22), sans mention de partie privée. Et le menu Échap offre « Demander une pause » en partie privée (GDD p. 4, n° 57). Le canal de groupe pourra porter les deux, et une pause est simple pour le rollback (tout le monde cesse d'avancer). Le vote, la majorité, la notion de partie privée et l'écran attendent les lobbies (jalon 6).
- **Retour d'un joueur parti : écart avec le GDD.** Le GDD p. 3 dit : « les autres choisissent de faire une pause jusqu'à son retour ou de continuer sans lui ». Cette spec ne fait pas le retour. Revenir dans le jeu en cours demande d'envoyer l'état complet, qui n'a pas de format d'octets (ADR 0007). À confirmer par Hugo, puis à spécifier à part (question 7).
- **Le jeu suivant.** Le bot n'est là que « le temps du jeu » (GDD p. 3). Ce que devient l'emplacement au jeu suivant n'est pas écrit : retour du joueur, ou place vide (question 7). Techniquement, si le jeu suivant ouvre une nouvelle session, comme aujourd'hui où une session joue une seule manche, un retour à ce moment ne demande pas d'envoyer l'état. À spécifier avec la soirée (jalon 6).
- Bots d'entraînement, remplissage d'une partie incomplète, bots du Sabre et des autres jeux, niveaux de difficulté.
- Relais des entrées par un tiers quand un seul lien est coupé.
- Départ pendant la mise en relation : l'échec actuel (30 s) ne change pas.

## Critères de réussite

**Reprise**

1. À 3, 5 et 8 joueurs, quand `X` part en pleine partie, tous les survivants annoncent le même pas de reprise, continuent au moins 600 pas, et ont les mêmes sommes et les mêmes journaux de pas confirmés.
2. Le critère 1 tient quand les survivants ont reçu un nombre différent de pas de `X`, écart de 0 à 17 pas : aucune panique, aucun pas confirmé rejoué, retour de 8 images au plus.
3. Les entrées de `X` jouées avant la reprise sont celles qu'il a envoyées, y compris sur les machines qui ne les avaient pas reçues.
4. « Quitter » : le bot joue au plus 500 ms après `Leave` avec 150 ms de ping (H), sans attendre le délai de silence. Coupure : au plus le délai de silence (3 s, P) plus 500 ms (H). Exception aux deux bornes : si un survivant est muet à ce moment, par exemple l'éliminé figé du choix 6 (« Reste une attente »), la décision attend son retour ou la fin de son propre délai de silence, puis 500 ms.

   4 bis. Coupure d'un joueur en jeu. S'il a un plus petit emplacement que tous les survivants **en jeu** : 30 images de plus que la borne du critère 4. S'il ne reste **aucun survivant en jeu** : 60 images de plus. Jamais davantage (H ; choix 2, « Un seul lien coupé »). Cas à tester : emplacement 0 éliminé, 1 en jeu et coupé, 2 à 4 en jeu, soit 30 images de plus, alors que le muet n'a pas le plus petit emplacement de tous.
5. Si `X` n'envoyait aucune entrée avant de partir, le bot joue quand même dès le pas convenu, sur toutes les machines.
6. Un marqueur `BOT` reçu d'un joueur non remplacé se lit comme l'entrée vide, à l'identique partout.
7. Après la reprise, `X` ne figure plus dans `waiting_for`, ne fait ni attendre ni ralentir personne, et son dernier ping n'est plus affiché.

**Pannes**

8. Deux départs, au même moment ou à 1 à 30 pas d'écart, pendant ou après la négociation du premier : un seul pas de reprise par joueur parti, le même partout.
9. Un seul lien coupé, dans les deux sens, entre deux joueurs **en jeu** : un seul des deux est remplacé, celui que l'ordre retenu désigne (le plus grand emplacement : P, producteur ; n° 8 pour Hugo). L'autre continue ; le remplacé voit un message clair.

   9 bis. (Règle B.) Lien coupé entre un joueur en jeu et un éliminé dont l'élimination est confirmée chez les deux, à 3, 5 et 8 joueurs, l'éliminé ayant le plus petit puis le plus grand emplacement : l'éliminé sort avec un message clair, le joueur en jeu n'est jamais remplacé, aucun bot n'apparaît, et les autres ne s'arrêtent pas (il reste au moins 2 humains sans lui).

   9 ter. (Sens unique.) Un seul sens du lien coupé entre deux joueurs en jeu, à 3, 5 et 8 joueurs, chaque sens à son tour : seul celui qui n'entend plus l'autre accuse, et **celui qu'on n'entend plus** est remplacé, même au plus petit emplacement (30 images plus tard dans ce cas). Jamais les deux.

   9 quater. (Deux éliminés.) Lien coupé entre deux éliminés confirmés. Le jeu avance : les deux perdent le spectacle avec un message clair (question 12 pour Hugo, ouverte), et aucun bot n'apparaît. S'il reste au moins 2 humains sans eux, les autres ne s'arrêtent pas. S'ils étaient les deux seuls autres humains (`X` est un bot, `B` joue), `B` reste seul humain après leurs deux `Leave` : la manche s'arrête et `B` gagne (n° 13 pour Hugo). Le jeu est figé par un autre départ : seul le plus grand emplacement sort.

   9 quinquies. (Fenêtre de l'élimination, cas accepté.) Le lien tombe avant que `B`, en jeu, et `E` aient confirmé l'élimination de `E`, et `E` a le plus petit emplacement : `B` est remplacé par un bot, `E` reste. Une seule partie, mêmes sommes et mêmes journaux partout, aucune panique. Le test écrit ce cas pour qu'il soit vu, pas pour le défendre.
10. Un joueur remplacé dont le réseau revient ne perturbe personne : ses messages sont jetés et sa session finit avec un message clair.
11. Avec 20 % de messages perdus sur le canal de groupe, la négociation aboutit ; tant qu'elle n'aboutit pas, le jeu attend et ne diverge pas.
12. Toute désynchronisation ou entrée introuvable arrête la session avec une erreur nommée, jamais une panique ni une suite silencieuse.

    12 bis. (Règle A.) Un éliminé qu'un joueur en jeu ne sert plus, pendant que les autres le servent encore, finit sa session avec une erreur nommée, sans panique : aucun message portant un écart de plus de 112 images n'arrive à son GGRS. Témoin sans la garde : GGRS panique chez lui (`input_queue.rs`, file de 128). **Le test bloque `Excluded` vers lui** : sinon `Excluded` l'arrête avant la garde, et la garde n'est pas essayée. Second cas, sans aucun abandon : un éliminé figé deux fois 70 pas, à 10 passages d'écart, finit de même ; à 70 passages d'écart (le cas de la tâche 1), la garde ne se déclenche pas et il rattrape.
13. Le duel ne change pas : après 60 s sans l'autre joueur, la session s'arrête, sans bot. Les tests de session du duel passent sans modification. Seul un paquet truqué y change la fin : la garde de file (règle A) arrête la session avec une erreur nommée, sans panique. **Cet arrêt n'est pas encore la règle de Hugo** (fiche p. 6 ; n° 33) : pause automatique, puis forfait du joueur qui ne revient pas. L'arrêt d'aujourd'hui ne désigne aucun perdant. Le forfait est hors de cette spec (spec 003, question « déconnexion »).

**Règles**

14. Un éliminé qui se tait ou quitte ne fait attendre personne une fois son élimination confirmée, sauf pendant une négociation (choix 6), et aucun bot n'apparaît à sa place. S'il reste connecté, il voit la même partie que les autres jusqu'au bout, avec 20 % de pertes.

    14 bis. (Règle C.) Un éliminé qui appuie encore sur ses boutons quitte 0 à 20 images après le pas de son élimination, alors que seule une partie des survivants l'a confirmée : aucun arrêt pour rapports contradictoires, mêmes sommes et mêmes journaux partout, aucun bot dans la liste. Témoin avec des rapports tirés de ce que GGRS a reçu : arrêt à tort.

    14 ter. (Règle D.) Le sens éliminé vers une machine en jeu est coupé 30, 45 et 60 tours, à 3, 5 et 8 joueurs : aucune machine n'abandonne l'éliminé, il rattrape et voit la même partie jusqu'au bout. Témoin sans l'accusé répété : il reste figé, puis il est abandonné. L'autre sens, coupé de même, tient sans la règle. **Garanti sans perte.** Avec des pertes : mesuré, risque faible. Mesure **simulée**, pas sur un vrai réseau : coupure de 60 tours, 5 tours de retard, 3 de gigue, 20 % de pertes, 600 parties par cas. Accusé toutes les 4 : 0 abandon à tort sur 600 à 3 et à 5 joueurs, au plus 97 entrées sans accusé pour un abandon à 100. Toutes les 8 : 8 sur 600 à 3 joueurs, 0 sur 600 à 5.

    14 quater. (Abandon.) Un éliminé qu'une machine abandonne à 100 entrées sans accusé est dans le `G` de tous les survivants au plus 500 ms après, avec 150 ms de ping (H). Une négociation ouverte ensuite pour un autre joueur aboutit sans son rapport. Il reçoit `Excluded` et finit avec un message clair.

    14 quinquies. (Rattrapage sans joueur en jeu.) Il ne reste que des bots en jeu et 2 éliminés connectés. L'un se fige 70 pas : il rejoint l'autre à 4 pas près en moins de 100 passages (H), et les deux finissent la manche avec les mêmes sommes.
15. Poussées et place obtenues par le bot sont celles de l'emplacement de `X` dans `ranking()`.
16. Quand il reste 1 humain connecté et que le dernier départ est un `Leave`, la manche s'arrête, il est premier, même s'il était déjà éliminé, et les autres suivent l'ordre du choix 5. Cela vaut aussi quand le dernier autre humain est un éliminé qui a perdu le spectacle. Si le dernier départ est un silence : « Connexion perdue » (critère 16 bis). Règles prises par le producteur (P), à confirmer par Hugo (n° 2, 3, 4 et 13) : le test nomme la fonction ou la constante qui porte chacune.

    16 bis. (Départ établi.) L'abandon d'un éliminé ne finit aucune manche à lui seul. `X` est un bot, `B` joue, `E` regarde et se fige 105 images : chez `B`, la session compte encore 2 humains tant que `E` n'a pas envoyé `Leave` ni gardé le silence tout le délai. `B` joue seul contre des bots devant 2 éliminés, tous ses liens coupés : chez `B`, 3 humains comptés, et aucune fin faute d'humains avant la fin du délai de silence. À la fin du délai : « Connexion perdue », sans vainqueur ni classement (règle du dernier départ, choix 5). Seul le dernier départ compte : un des deux éliminés a quitté par `Leave` plus tôt, puis le câble est débranché, et c'est encore « Connexion perdue » ; le premier se tait, puis le second quitte par `Leave`, et `B` gagne.

    16 ter. (Résultat retenu.) Même montage, et la manche finit d'elle-même chez `B` avant la fin du délai de silence : `B` n'annonce ni classement ni vainqueur tant qu'aucun autre humain n'a accusé ses entrées jusqu'au pas de fin. Au bout du délai : « Connexion perdue », et le résultat retenu est jeté. Seul le sens `B` vers les autres est coupé : aucun accusé n'arrive, `B` reçoit `Excluded` et finit sans résultat ; jamais deux vainqueurs. Le dernier autre humain quitte par `Leave` après le pas de fin : le classement de la manche sort tel quel. Dans une partie saine, le résultat sort au plus 500 ms après le pas de fin, avec 150 ms de ping (H).

    16 quater. (Manche finie.) Après la fin confirmée et le résultat sorti, à 3, 5 et 8 joueurs : une machine figée 105 images, un lien coupé entre deux joueurs, un `Excluded` reçu, un départ qui laisse 1 humain. Dans chaque cas, la machine qui avait le classement le garde tel quel, sans « Connexion perdue » ni vainqueur de remplacement, et aucun bot n'apparaît. Cas accepté, écrit pour être vu : le vainqueur se fige 105 images avant d'avoir confirmé la fin ; il finit exclu, et les autres gardent le classement où il est premier.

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
| Deux joueurs en jeu s'accusent (lien coupé dans les deux sens) | (P) Si un tiers entend encore les deux, celui au plus grand emplacement sort : il attend 30 images avant d'accuser et reçoit `Excluded` (choix 2, « Un seul lien coupé » ; n° 8 pour Hugo). Si les accusations se croisent, les deux sont remplacés : sûr avant d'être doux |
| Lien coupé dans un seul sens entre deux joueurs en jeu | Seul celui qui n'entend plus l'autre accuse : celui qu'on n'entend plus sort, même au plus petit emplacement (critère 9 ter) |
| Les rapports se contredisent sur une entrée de `X` | Arrêt pour tous, erreur nommée ; jamais de choix entre les deux |
| Le mieux servi part juste après la décision | Les autres adoptent la décision, qui porte les entrées |
| La seule machine qui avait la décision part avec elle | Les survivants décident à nouveau, sur ce qu'ils ont |
| Joueur dont le câble est débranché | Chez lui, tous les autres se taisent en même temps. Il abandonne les éliminés à 100 images, mais aucun départ n'est établi avant la fin du délai de silence : jusque-là, aucune fin faute d'humains (critère 16 bis). Ensuite, le dernier départ est un silence : « Connexion perdue », sans vainqueur ni classement (règle du dernier départ, choix 5) |
| Câble débranché, et la manche finit d'elle-même chez lui avant la fin du délai | Chez lui le jeu avance seul et peut donner un classement, pendant que les autres jouent une autre fin avec un bot à sa place : deux vainqueurs. (P) Il retient le résultat tant qu'aucun autre humain n'a accusé ses entrées jusqu'au pas de fin ; sans accusé à la fin du délai, « Connexion perdue » (critère 16 ter, tâche 11) |
| Seul le sens du joueur vers les autres est coupé, et la manche finit chez lui | Il reçoit encore leurs messages, mais aucun accusé de ses dernières entrées : le résultat reste retenu. Les autres le remplacent par un bot et lui envoient `Excluded` : il finit sans résultat (critère 16 ter) |
| Un joueur se fige 1,7 s après la fin de la manche, résultat sorti | Les autres l'abandonnent à 100, il reçoit `Excluded`. Chacun garde son classement : il est acquis (choix 6, « Éliminé et manche finie » ; critère 16 quater) |
| Le vainqueur, ou le dernier tombé, se fige plus de 1,67 s avant d'avoir confirmé la fin | Les autres ont confirmé la fin et ne l'attendent plus : abandon à 100, `Excluded`, il finit sans voir le classement. Chez les autres, sa place est la bonne. Accepté (P) ; un pas plus tôt, on l'aurait attendu 3 s |
| Dernier autre humain : un éliminé qui se fige 1,7 s (`X` est un bot, `B` joue) | `B` l'abandonne à 100, sans fin de manche. Au retour de l'éliminé : `Excluded`, puis son `Leave`, et il reste 1 humain : la manche s'arrête et `B` gagne (P, producteur ; n° 13 pour Hugo). Si l'éliminé ne revient jamais, le dernier départ est un silence : « Connexion perdue » (règle du dernier départ). Avant la tâche 11, arrêt nommé sans vainqueur |
| Le groupe se coupe en deux moitiés | Chaque moitié d'au moins 2 humains continue avec des bots : deux résultats. Sans serveur, rien ne peut trancher. Accepté dans le prototype (n° 4, tranché à la place de Tom) |
| Machine figée plus longtemps que le délai de silence (3 s, P : fenêtre déplacée, chargement) | Joueur remplacé, sans retour possible (question 1 pour Hugo ; question 7 pour le retour) |
| `X` part avant d'avoir envoyé une entrée | `L_i = -1` ; le bot joue dès la première image non reçue |
| `X` part au pas où il est éliminé | Négociation normale ; le bot n'a rien à faire |
| `X` part accroché, projeté ou en plein coup | Le bot hérite de l'état tel quel ; l'action en cours finit selon les règles |
| `X` part après la fin de la manche | Pas de bot. Le classement est acquis une fois annoncé (critère 16 ter) : aucun départ ne le change plus. Tant qu'il est retenu, un `Leave` du dernier autre humain le libère ; il ne le remplace pas par la règle n° 26 |
| Il ne reste que des bots en jeu et 2 humains éliminés | La manche va à son terme entre bots (P, producteur ; n° 2 pour Hugo) |
| Dernier humain déjà éliminé | Si le dernier départ est un `Leave`, il gagne quand même, à la lettre de la réponse n° 26 (P, producteur ; n° 3 pour Hugo). Si c'est un silence : « Connexion perdue » (critère 16 bis) |
| Éliminé dont le lien avec un seul joueur en jeu est coupé | Le joueur en jeu l'abandonne à 100 entrées sans accusé. L'éliminé reçoit `Excluded` par les autres, ou sa garde de file l'arrête à 112. Il voit un message clair, les autres rien (règles A et B) |
| Lien coupé avant que le joueur en jeu ait confirmé l'élimination de l'autre, l'éliminé l'ayant confirmée | Il le croit en jeu et l'accuse au plus tard 30 images après le délai de silence. L'éliminé, qui attend 60 images, sort quand même (règle B) |
| Lien coupé avant que l'un ou l'autre ait confirmé l'élimination | Les deux se croient en jeu. Si l'éliminé a le plus petit emplacement, il accuse le premier : le joueur en jeu devient un bot, l'éliminé reste. Accepté (P) ; critère 9 quinquies ; n° 8 pour Hugo |
| Lien coupé pendant qu'un autre départ fige le jeu, l'éliminé n'ayant pas confirmé sa propre élimination | L'abandon à 100 ne joue pas, les accusations peuvent se croiser : les deux sortent, un bot remplace le joueur en jeu. Sûr ; accepté (P) |
| Un seul sens coupé entre un éliminé et un joueur en jeu, pendant qu'un autre départ fige le jeu | L'abandon à 100 ne joue pas. Si c'est l'éliminé qui n'entend plus le joueur en jeu, il l'accuse à 3 s + 1 s : le joueur en jeu sort, un bot le remplace, l'éliminé reste. Accepté (P) |
| Deux éliminés dont le lien mutuel est coupé | Le jeu avance : chacun abandonne l'autre à 100, les deux perdent le spectacle (question 12 pour Hugo ; l'autre option : le plus grand emplacement n'abandonne qu'à 115, et seul lui sort). La partie des autres ne change pas s'il reste 2 humains sans eux. S'ils étaient les deux seuls autres humains, il ne reste que le joueur en jeu : la manche s'arrête et il gagne (n° 13 pour Hugo). Le jeu est figé par un autre départ : seul le plus grand emplacement sort (critère 9 quater) |
| Éliminé qui quitte 0 à 20 images après son élimination, en appuyant encore | Négociation normale sur ses entrées réelles ; pas d'arrêt pour rapports contradictoires ; aucun bot affiché (règle C) |
| Aucun survivant n'a encore confirmé l'élimination quand il part | Négociation normale. Le bot joue l'emplacement tant qu'il est actif ; s'il y survit, il entre dans la liste des bots |
| Sens éliminé vers machine coupé plus de 16 images, moins de 100 | L'accusé répété débloque le décodage, l'éliminé rattrape (règle D). À 100, il est abandonné |
| Éliminé figé plus de 100 images, puis de retour | Il a été abandonné : il reçoit `Excluded` en réponse à son premier message et finit |
| Machine à qui la décision demande de combler plus de 112 images | Sa garde de file l'arrête seule ; les autres continuent (règle A) |
| Éliminé figé deux fois 70 pas, à 26 passages d'écart ou moins (3 joueurs) | Aucune machine ne l'abandonne (70 < 100), mais son retard dépasse 112 : sa garde de file l'arrête, erreur nommée, message clair (règle A, critère 12 bis) |
| Un joueur quitte pendant qu'un éliminé est figé | La décision attend le rapport de l'éliminé : son retour, ou la fin de son délai de silence (critère 4, exception) |
| Il ne reste que des bots en jeu et 2 éliminés ; l'un prend du retard | Il rattrape sur l'image la plus avancée vue chez l'autre (critère 14 quinquies) |
| Éliminé abandonné, manche suivante du même jeu | À la lettre de la fiche p. 7, un bot joue son emplacement (question 14 pour Hugo). L'enchaînement des manches n'est pas codé |

## Tests attendus

- `cargo test -p sb_sim` : critères 17 à 20 et 22 ; bot sur des états construits, une règle par test.
- `cargo test -p sb_net`, debug et release : négociation seule (critères 8, 9, 11, en épuisant les ordres d'arrivée à 3 et 4 machines) ; sessions sur le maillage avec horloge à la main, sur le modèle de `group_disconnect.rs` (critères 1 à 16, suffixes compris). Coupures à sens unique avec `set_link_cut` du maillage (critère 9 ter).
- Dans l'essai `injection_experiment.rs`, avant le code : critères 12 bis, avec ses deux cas, et 14 ter (tâche 1b), 14 bis et 14 quater (tâche 1c), chacun avec son témoin.
- `cargo test -p sb_net --release --test rollback_cost` : critère 21. `cargo test -p sb_replay` : critère 23.
- Godot sans affichage : critère 24.
- **Non couvert par la CI** : Steam réel, coupure d'un vrai réseau, ressenti du bot. Tâche 18.

## Découpage

Une demi-journée au plus par tâche. Les tâches réseau 1, 3, 4, 7, 8 et 9 ont la relecture à 3 (conformité, déterminisme, rollback) ; de même 1b, 1c, 3a, 3b, 7b, 10 et 10b (P). La tâche 1 est **faite** (PR 140, contenue dans la PR 143). Les tâches 1b, 1c, 3a, 7b et 10b ont été ajoutées le 25 décembre 2026. « Tom 1 » est le n° 1 de la section « Tranché par le producteur à la place de Tom », qui réunit les anciennes questions 1, 2 et 3 : il est tranché, ce n'est plus une attente. **Aucune tâche n'attend plus Hugo, sauf l'essai à la main 18** : les n° 2, 3, 4, 8, 10 et 13 sont pris par le producteur (P), et les tâches 9, 11 et 16 gardent chacun de ces choix dans une fonction ou une constante à part, pour qu'il se change seul au retour de Hugo. Aucune question restée ouverte (1, 7, 12, 14) ne bloque une tâche.

**Tâche 2 : deux enveloppes de jeu à ne pas oublier.** `Game` (`crates/sb_replay/src/game.rs`) et `Logged` (`crates/sb_net/tests/common/duel.rs`) enveloppent un jeu et implémentent `MiniGame` pour lui [code]. Elles doivent transmettre `bot_input` et `is_active` au jeu enveloppé. Sinon elles prennent les valeurs par défaut, **sans erreur** : le bot ne joue rien et aucun éliminé n'est reconnu, dans les replays comme dans les tests de session. La tâche 2 les met à jour. `Logged` : les deux méthodes sont testées en tâche 2, avec un jeu factice qui ne rend pas les valeurs par défaut. `Game` : `is_active` est testé en tâche 2, sur Last Stand ; `bot_input` ne peut l'être qu'en tâche 12, car jusque-là tous les jeux rendent la valeur par défaut.

| # | Tâche | Agent | Dépend de | Vérification |
| --- | --- | --- | --- | --- |
| 1 | **Verrou. Faite.** Preuve de l'injection, dans un test seulement : sur le maillage, le test joue l'arbitre, gèle `X`, comble jusqu'à `L` et le fait vivre 600 pas. Écarts de 0 à 17, deux départs, lien unique, avance figée. **Échec = arrêt et retour à Tom** | `net-dev` | Tom 1 | critères 1 à 3 et 5 dans l'expérience, debug et release, CI Windows et Linux |
| 1b | **Verrou de l'éliminé, 1.** Dans l'essai seulement, aucun code de production. Garde de file à 112 (règle A) : éliminé coupé d'un seul joueur en jeu. Accusé répété (règle D) : sens éliminé vers machine coupé 30, 45 et 60 tours, puis l'autre sens. Garde sans abandon : deux pauses de 70 pas à 10 passages d'écart (la garde arrête), puis à 70 (elle ne se déclenche pas). Un témoin par règle. **Échec = arrêt et retour à Tom** | `net-dev` | 1 | critères 12 bis (ses deux cas) et 14 ter dans l'essai, debug et release, CI Windows et Linux |
| 1c | **Verrou de l'éliminé, 2.** Dans l'essai seulement. L'arbitre accepte le départ d'un éliminé : rapports d'entrées réelles (règle C), départ 0 à 20 images après l'élimination ; abandon à 100 qui entre dans `G`, puis un autre départ. Un témoin par règle. **Échec = arrêt et retour à Tom** | `net-dev` | 1 | critères 14 bis et 14 quater dans l'essai (sans le délai ni `Excluded`, que l'essai n'a pas), debug et release, CI Windows et Linux |
| 2 | `bot_input` et `is_active` dans le contrat, valeurs par défaut ; `is_active` de Last Stand : `over_at == 0 && eliminated_at == 0`, panique si `slot` est hors bornes (choix 1) ; les enveloppes `Game` (`sb_replay`) et `Logged` (tests de `sb_net`) transmettent les deux méthodes | `sim-dev` | Tom 1 | critère 22 ; test « inactif = entrées sans effet », pour un éliminé et pour tous après la fin ; vrai pour un joueur projeté, accroché ou en parade ratée ; une fois faux, le reste ; `Logged` : les deux méthodes, avec un jeu factice ; `Game` : `is_active` sur Last Stand |
| 3a | **Décodeur borné** des entrées de GGRS, en production dans `sb_net` (l'essai a le sien, sans borne) : longueur, nombre d'images et taille sortie bornés ; un message hostile est jeté et compté, jamais de panique ni d'allocation sans limite | `net-dev` | 1 | tests de messages hostiles (tronqué, longueur fausse, répétition géante) ; mêmes entrées décodées que l'essai sur des messages sains |
| 3 | Les deux marqueurs et leur choix contre la prédiction, table des reprises et entrée vide des inactifs dans `apply_requests` | `net-dev` | 1, 2 | critères 5, 6 ; tests de `rollback.rs` |
| 3b | **Tranche verticale.** 3 vraies `Session`, une manche entière de Last Stand avec un départ, sur le maillage, puis en UDP local. Le plus simple qui marche : un départ, rapports sans perte, canal minimal. L'enveloppe y lit le réseau pour la première fois en production : elle se sert du décodeur borné de la tâche 3a. L'enveloppe compte les messages refusés. Elle exige `INPUT_DELAY` comme première image du premier message d'un pair, puis une image `start_frame - 1` déjà reçue. Elle applique dès ici la garde de file à 112 (règle A), cumulée par pair, et l'effacement des signalements de déconnexion. Elle borne `ack_frame` à notre dernière image envoyée. Ce qui casse ici change les tâches 4 à 8 | `net-dev` | 1b, 3, 3a | critères 1 et 3 sur la manche entière ; un test par famille de paquets truqués (file débordée, fausse déconnexion, premier `start_frame` lointain), vu échouer d'abord sans la règle ; un départ pendant le premier aller-retour |
| 4 | Négociation en machine à états pure, sans réseau ni horloge : `G`, rapports, décision, adoption. Un rapport ne porte que des entrées réelles (règle C) ; un abandonné entre dans `G` comme un autre | `net-dev` | 1, 1c, 3b | critères 8, 11 et 14 bis par énumération des ordres d'arrivée |
| 5 | Canal de groupe : format, limites, maillage et UDP | `net-dev` | Tom 1, 3b | paquets hostiles jetés et comptés ; ancien format illisible sans panique |
| 6 | Canal de groupe sur Steam | `net-dev` | 5 | compilation et clippy avec la feature `steam` ; essai réel en tâche 18 |
| 7 | Session, première partie : politique de départ (arrêt par défaut, ou bot), `Leave`, silence (aucun message pendant le délai), gel, rapports, `Excluded` envoyé aux joueurs de `G` | `net-dev` | 4, 5 | le délai de décision du critère 4 (la décision tombe dans ses bornes ; le bot ne joue qu'en tâche 8) ; critère 13 |
| 7b | `Excluded` **reçu** : la machine envoie `Leave`, puis finit avec une erreur nommée. Départ établi : `Leave` et heure du dernier message relevés chez un joueur gelé ; compte des humains exposé. Moins de 2 humains : arrêt nommé, sans vainqueur ni classement, jusqu'à la tâche 11 | `net-dev` | 7 | test de session : `Excluded` reçu donne `Leave` puis la fin nommée ; le compte des humains ne baisse qu'au départ établi |
| 8 | Session, seconde partie : comblement, pair virtuel, signalements de déconnexion déjà effacés en 3b, liste des bots, attente et ping. Pour un joueur de `G` : `DesyncDetected` et `NetworkInterrupted` ignorés. Le décodeur borné est en tâche 3a ; le filtre de `QualityReply` est sorti de cette spec (spec 014) | `net-dev` | 3, 7 | critères 1 à 4, 7, 12 |
| 8b | Premier essai Steam à 3 PC : quitter, câble débranché, jeu tué. Sans attendre l'affichage ni le bot final | Tom, `net-dev` | 6, 8 | même pas de reprise sur les 2 PC restants, compteurs relevés |
| 9 | Lien unique coupé : qui accuse et quand (choix 2, règle B), dans les deux sens puis dans un seul, retour tardif. L'ordre entre deux joueurs en jeu tient dans une fonction (P, producteur ; n° 8 pour Hugo) | `net-dev` | 7b, 8, 10 | critères 4 bis, 9, 9 bis, 9 ter, 9 quater, 9 quinquies, 10 |
| 10 | Éliminé jamais attendu : vrais accusés, abandon à 100 qui entre dans `G` sans sortir du compte des humains, rattrapage sur le retard local (ses deux définitions), entrées réelles gardées à part (règle C). **Point ouvert** : refaire la mesure de l'accusé répété sur deux PC avant de figer les seuils 4, 100 et 112. La session distingue « éliminé confirmé » et « manche finie » par `ranking()` (choix 6) | `net-dev` | 3, 7b, 8, 1c | critères 14, 14 bis, 14 quater, 14 quinquies, 16 bis |
| 10b | Garde-fous de l'éliminé : garde de file à 112 (règle A, posée en 3b) : cas de l'éliminé et erreur nommée ; accusé répété tous les 4 passages (règle D), dont l'horloge est à choisir et à écrire. Le test de la garde bloque `Excluded` | `net-dev` | 10, 1b, 3a | critères 12 bis, 14 ter ; garde déclenchée par un message fabriqué |
| 11 | Moins de 2 humains : arrêt et classement, règle du dernier départ (« Connexion perdue »), résultat retenu à la fin d'une manche tant qu'aucun autre humain n'a accusé nos entrées jusqu'au pas de fin, classement acquis ensuite. Remplace l'arrêt nommé de la tâche 7b. Une fonction ou une constante par choix du producteur (n° 2, 3, 4, 10, 13 pour Hugo) | `net-dev` | 7b, 8, 10 | critères 16, 16 bis (la fin), 16 ter, 16 quater |
| 12 | Bot, survivre : rebord, retour, bord et bande annoncée | `sim-dev` | 2 | critères 17 à 19 ; `Game` (`sb_replay`) rend le `bot_input` de Last Stand, pas la valeur par défaut (reste de la tâche 2) |
| 13 | Bot, attaquer : approche, coup, cadence (provisoire n° 5 pour Hugo) | `sim-dev` | 12 | critère 20 |
| 14 | Coût et replay avec bots ; poussées et place d'un bot qui attaque | `net-dev` | 8, 13 | critères 15, 21, 23 |
| 15 | Match complet à 8 sur le maillage avec 3 départs, pertes et délais | `test-runner`, corrections `net-dev` | 9 à 14, 10b | critères 1 à 16 ensemble, suffixes compris, debug et release |
| 16 | Pont : politique de groupe, `Leave` à « Quitter », liste des bots, fin par manque d'humains, « Connexion perdue » | `godot-dev` | 8, 11 | `cargo test -p sb_godot` |
| 17 | Affichage : marque, texte, message du joueur exclu et de l'éliminé qui perd le spectacle (provisoires n° 6 et 11 pour Hugo) | `godot-dev` | 16 | critère 24, test sans affichage et captures |
| 18 | Essai à la main sur Steam, 3 PC ou plus : quitter, câble débranché, jeu tué | Tom, Hugo | 6, 15, 17 | relevé des compteurs ; ressenti du bot |
| 19 | Mise à jour de la spec 006 (critères 9, 25, 40 ; tâches 7, 21, 25 ; T10) et des ADR 0014 et 0015 | `architecte` | validation | relecture |

Ordre utile : 1, 1b, 2, 3 et 3a, puis **3b avant toute autre tâche réseau** ; 3a est à part parce que 3b, avec ses 3 sessions et ses deux transports, remplit déjà sa demi-journée ; 6 assez tôt pour que 8b suive 8 ; 2, 12 et 13 peuvent avancer en parallèle, car elles ne dépendent pas du réseau. La tâche 18 reste l'essai complet. Les tâches 1b et 1c ne touchent que l'essai : elles peuvent avancer en même temps que 2, 3 et 3a. 1b doit être finie avant 3b (donc avant 10b), 1c avant 4. Si l'une échoue, la règle qu'elle essaie revient à Tom avant tout code. 7b suit 7 et précède 9 et 10 : la réception d'`Excluded` existe avant tout critère qui la vérifie (14 quater, 9 bis, 10).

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
- L'enveloppe doit décoder les entrées de tous les pairs. `bitfield-rle` n'est pas une dépendance directe de `sb_net` : le test a son propre décodeur (une trentaine de lignes), sans borne contre un message hostile. Celui de production en a une : tâche 3a, avant la tranche verticale.

**À régler avant la tâche 4 : réglé sur le papier le 25 décembre 2026.** La seconde relecture du 21 décembre (lecture du code, sans essai) avait trouvé cinq trous dans les règles d'un **éliminé encore connecté**. Chacun a maintenant sa règle, écrite après lecture de GGRS et de l'essai. Les règles A et D ont été exécutées en mémoire par la tâche 1b (D : sans perte). La règle C et l'abandon dans `G` l'ont été par la tâche 1c. La règle B attend la tâche 9.

| Trou | Règle | Où | Critère | Tâches |
| --- | --- | --- | --- | --- |
| A. Éliminé servi par une partie des machines : sa file atteint 128, GGRS panique chez lui | Garde de file à 112 images ; `Excluded` | choix 6 (A), choix 3 | 12 bis | essai 1b, code 3b et 10b |
| B. Lien unique coupé entre un éliminé et un joueur en jeu | Un éliminé cède toujours ; ordre des accusations | choix 2, « Un seul lien coupé » | 9 bis, 4 bis | 9 |
| C. Départ juste après l'élimination : rapports qui se contredisent à tort | Un rapport ne porte que des entrées réelles | choix 2, étapes 3 et 5 ; choix 6 (C) | 14 bis | essai 1c, code 4 et 10 |
| D. Rafale de pertes à sens unique : l'éliminé reste figé | Accusé répété tous les 4 passages | choix 6 (D) | 14 ter | essai 1b, code 10b |
| Statut de l'éliminé abandonné | Il entre dans `G` ; personne n'attend son rapport | choix 2, étape 1 ; choix 6 | 14 quater | essai 1c, code 4, 7, 7b et 10 |

Les tâches 4 et 5 dépendent aussi de 3b (tableau du découpage mis à jour).

**Seconde passe du 25 décembre, après relecture.** Lue elle aussi, jamais exécutée, sauf la garde sans abandon (tâche 1b) :

| Point | Règle | Critère | Tâches |
| --- | --- | --- | --- |
| L'abandon à 100 finissait une manche avant les 3 s | Départ établi : `Leave`, ou silence complet (choix 5 et 6) | 16 bis | 7b, 10 ; la fin elle-même en 11 |
| Coupure à sens unique | Celui qu'on n'entend plus sort, même au plus petit emplacement | 9 ter | 9 |
| Deux éliminés coupés l'un de l'autre | Les deux sortent si le jeu avance, un seul s'il est figé. S'ils étaient les deux seuls autres humains, il n'en reste qu'un, et la manche s'arrête | 9 quater | 9 |
| Câble débranché, ou un seul sens coupé, manche qui finit seule : deux vainqueurs | Résultat retenu jusqu'à l'accusé d'un autre humain sur nos entrées du pas de fin | 16 ter | 11 |
| `is_active` faux pour tous à la fin : abandon à 100 et règle B après la manche | « Éliminé confirmé » et « manche finie » distingués par `ranking()` ; classement acquis | 16 quater | 10, 11 |
| « Connexion perdue » donnait deux résultats selon le texte | Règle du dernier départ, une seule formulation (choix 5) | 16, 16 bis | 11 |
| Sens unique entre un éliminé et un joueur en jeu, jeu figé | Accepté : le joueur en jeu peut sortir | cas limite | 9 |
| Lien coupé avant toute confirmation de l'élimination | Accepté : le joueur en jeu peut devenir un bot | 9 quinquies | 9 |
| Garde de file sans abandon (deux pauses rapprochées) | Même fin nommée | 12 bis, second cas | essai 1b, code 3b et 10b |
| Retard quand aucune vraie machine n'est en jeu | Image la plus avancée vue chez un autre survivant | 14 quinquies | 10 |
| Étalement des accusations | 30 images si le muet est plus petit que tous les survivants en jeu, 60 s'il n'en reste aucun | 4 bis | 9 |
| `Excluded` reçu, vérifié par une tâche qui en dépendait | Tâche 7b, avant 9 et 10 | 14 quater | 7b |

**`QualityReply` : sortie de cette spec, vers la spec 014** (décision du producteur ; spec en cours d'écriture le 25 décembre 2026). Ce que cette spec en avait lu : une `QualityReply` dont le `pong` vaut 0, ou date de plus de 19,9 heures, donne à GGRS un aller-retour énorme, puis `ping * fps` déborde un `i32` dans `update_local_frame_advantage` (`protocol.rs`), chez celui qui la reçoit ; le dépôt compile avec `overflow-checks = true` en release. **Ce n'est plus une simple lecture : `dir-reseau` a montré la panique en duel, en debug et en release (`protocol.rs:303`), et confirmé la borne de 19,9 h en debug (71 582 790 ms). C'est leur mesure, pas celle de cette spec, qui n'a rien exécuté.** Elle existe donc aujourd'hui, sans aucun bot. Le filtre et son test sont dans la spec 014. Ce qui reste ici : l'enveloppe ne fabrique aucun rapport de qualité à la place d'une machine encore là (choix 6). Le décodeur borné, lui, passe de la tâche 8 à la tâche 3a.

**Non couvert.**

- La négociation elle-même (rapports perdus, `G` qui grandit, ordres d'arrivée, deux machines qui décident en même temps) : l'arbitre du test est unique et fiable. Tâche 4.
- Un éliminé qui reste figé pendant que la négociation attend son rapport ; un joueur qui part au pas même de son élimination ; un éliminé sous Last Stand (l'essai vide les entrées dans le bac à sable à un pas fixé, `is_active` n'existe pas encore).
- Les règles du 25 décembre, que la tâche 1 n'a pas couvertes : garde de file, entrées réelles, accusé répété, abandon dans `G` (tâches 1b et 1c) ; l'ordre des accusations sur un lien coupé, dans les deux sens ou dans un seul (tâche 9) ; le départ établi et le retard sans joueur en jeu (tâches 7b et 10). Dans les scénarios de la tâche 1, l'abandon d'un éliminé est local à chaque machine et ne passe pas par l'arbitre ; la tâche 1c l'y fait passer.
- `Session`, `apply_requests` et le journal des pas confirmés, pas encore branchés. Tâches 3, 7 et 8.
- La détection (délai de silence de 3 s, `Leave`), les délais des critères 4, UDP, Steam et de vraies machines.
- Trois départs ou plus, le retour du réseau d'un joueur remplacé après une coupure complète, un groupe coupé en deux moitiés.
- Avec des pertes, une fausse alarme est tolérée dans la série des deux départs : selon l'ordre d'arrivée, une somme du partant peut précéder les entrées qu'elle suppose.

**Ce que la CI lance** (`.github/workflows/ci.yml`, relu le 25 décembre 2026). Sous Windows et Linux, l'essai tourne deux fois : en debug (`cargo test --locked --workspace`) et en release (`cargo test --locked -p sb_net -p sb_replay --release`). Aucun cas de l'essai n'est `#[ignore]`. En debug, à 8 joueurs, un cas sur trois des séries longues seulement (`is_spared`) ; tous en release. La CI est verte sous Windows et Linux sur la PR 143 et sur `main`.

## Tâche 1b : résultat

- Date : 2026-12-25. Test : `crates/sb_net/tests/injection_experiment.rs`, dernière partie. Aucun code de production touché, aucune version changée. Les règles sont actives dans les nouveaux scénarios seulement (`guarded`) ; ceux de la tâche 1 gardent leurs résultats.
- **Verdict.** En mémoire, avec GGRS 0.13.0, garde à 112 et accusé répété toutes les 4 : la règle A tient ; **la règle D n'est prouvée que sans perte**. Avec une coupure de 60 tours, 5 tours de retard, 3 de gigue et 20 % de pertes, aucune partie sur 1 200 n'abandonne l'éliminé à tort (mesuré à la main, à 3 et 5 joueurs), mais le maximum est à 97 pour un seuil de 100 (« Marge de la règle D », plus bas). Chaque témoin échoue comme prévu.
- **Tranché le 25 décembre par le producteur (P) : accusé répété tous les 4 passages, seuils 100 et 112 inchangés.** L'essai jouait 8 d'abord ; il joue 4.
- **Une précision est nécessaire pour D** : l'intervalle de 4 se compte en **passages**, pas en images de la session. Compté en images de la session, il ne s'écoule jamais : un éliminé bloqué n'en joue plus.
- **La garde est essayée seule** : l'essai n'a ni `Excluded` ni `Leave`. La machine s'arrête avec une erreur nommée ; toutes les autres l'abandonnent à 100 (vérifié) et continuent.

**Montage.** Celui de la tâche 1. L'éliminé est à l'emplacement 1, éliminé au pas 80 ; coupures et pauses commencent au pas 150. L'enveloppe lit les entrées de tous les pairs. L'écart de la règle A se calcule sur la dernière image que GGRS **saura décoder** : le reste ne lui apporte rien. « Rattrape » veut dire : mêmes pas que la référence jusqu'au bout, 4 pas de retard au plus quand les autres finissent, abandonné par personne. Sauf mention, le lien est sans délai ni perte. Les nombres du premier tableau sont affirmés par les tests, sauf un, marqué « relevé » (« Horloge réelle », plus bas).

| Cas | Joueurs | Résultat |
| --- | --- | --- |
| Un joueur en jeu ne sert plus l'éliminé, pour de bon : ce sens seul, ou les deux | 3, 5, 8 | La garde refuse un écart de 113 et l'arrête, 13 passages (un sens) ou 14 (les deux) après l'abandon par ce joueur. Les autres ne l'avaient pas encore abandonné |
| Éliminé figé deux fois 70 pas, à 10 passages d'écart | 3, 5, 8 | La garde l'arrête ; aucune machine n'avait compté 100 |
| Les mêmes pauses, à 26 puis 27 passages d'écart | 3 | À 26 la garde l'arrête encore ; à 27 il rattrape (écart de 112) |
| Les mêmes pauses, à 70 passages d'écart | 3, 5, 8 | La garde ne se déclenche pas (écart de 73), il rattrape |
| Sens éliminé vers machine coupé 30, 45, 60 tours | 3, 5, 8 | Il rattrape ; au plus 35, 51 et 63 entrées sans accusé |
| Sens machine vers éliminé coupé 30, 45, 60 tours, avec puis sans la règle D | 3, 5, 8 | Il rattrape dans les deux cas ; au plus 33, 48 et 63 entrées sans accusé |
| Coupure de 60 tours sur un lien à 5 tours de retard, chaque sens | 3 | Il rattrape. Sens machine vers éliminé : au plus 78 entrées sans accusé. L'autre sens : 78 à 81, relevé ; le test affirme une plage, au moins 60 et moins de 100 |
| Les deux règles, retard de 2 tours, gigue de 3, 20 % de pertes, sans coupure | 3, 5 | Tient, aucune des deux ne gêne |

Le nombre d'entrées sans accusé n'est jamais plus petit que la durée de la coupure : elle a mordu, et la machine coupée a continué à jouer. Avec un accusé répété tous les 8 passages (à la main, sans perte, sens éliminé vers machine) : 35, 51 et 67 ; 80 à 85 avec 5 tours de retard. Les autres nombres étaient les mêmes.

**Horloge réelle.** GGRS relance ses entrées, avec un accusé, 200 ms réelles après la dernière entrée lue, s'il en a en attente. Cas et témoins rejoués à la main en release à 3, 5 et 8 joueurs, chaque tour ralenti de 0, 1, 3, 6, 12, 20 puis 210 ms (à 210, GGRS relance à chaque tour s'il le peut). Un seul nombre bouge : l'éliminé coupé sur un lien à 5 tours de retard. Pendant quelques tours après son blocage, il attend encore l'accusé de ses dernières entrées ; une relance à ce moment décale l'accusé répété. Sans délai, dans ce sens, la machine coupée a déjà accusé ces entrées d'avance : rien à relancer. Aucun témoin ne réussit à tort, même à 210 ms.

**Témoins.** Une seule combinaison par nombre de joueurs.

| Pièce retirée | Joué | Échec observé |
| --- | --- | --- |
| Garde de file, éliminé plus servi | 3 et 8 : le sens machine vers éliminé seul ; 5 : les deux sens | GGRS panique chez lui (`self.length <= INPUT_QUEUE_LENGTH`), les autres continuent |
| Garde de file, deux pauses à 10 passages d'écart | 3 | Même panique |
| Accusé répété, sens éliminé vers machine | 3 : 30 tours ; 5 : 45 tours ; 8 : 60 tours | Il reste figé, la machine coupée l'abandonne à 100, seule ; puis sa garde l'arrête, faute d'`Excluded` |
| Accusé répété compté en images de la session, même sens | 3 : 30 tours | Aucun accusé répété ne part, même échec |

**Marge de la règle D, avec des pertes.** Mesuré à la main en release, non gardé en test ; c'est ce qui justifie le 4. Sens éliminé vers machine coupé 60 tours, 5 tours de retard, 3 de gigue, 20 % de pertes, 600 graines par ligne. « À tort » : une machine compte 100 entrées sans accusé alors que l'éliminé est là.

| Joueurs | Accusé répété toutes les | Médiane | 99e centile | Maximum | Abandons à tort |
| --- | --- | --- | --- | --- | --- |
| 3 | 8 | 81 | 100 | 100 | **8 sur 600** |
| 3 | 4 | 80 | 91 | 97 | 0 sur 600 |
| 5 | 8 | 77 | 93 | 96 | 0 sur 600 |
| 5 | 4 | 76 | 84 | 90 | 0 sur 600 |

Répéter toutes les 4 réduit le risque, sans l'annuler. Aucune partie n'a échoué autrement.

**Appris, pour les tâches 10 et 10b.**

- **« Passage » reste à définir en production.** L'essai compte les tours du maillage : une horloge commune, qui continue pendant un gel. En production, `online_loop.rs` fait un `poll` par image affichée, plus un par pas (`advance` lit d'abord le réseau) [code] : leur nombre dépend de l'écran. La tâche 10b choisit l'horloge et l'écrit. La répétition se place dans l'enveloppe, pour partir aussi sur un simple `poll`.
- **`c` se relève juste après `advance_frame`, jamais après `poll`** : `poll` fait monter l'image confirmée, mais GGRS ne vide ses files que dans `advance_frame`. L'écart serait trop petit.
- `c` relu vaut bien 1 de trop chez un éliminé en retard : GGRS panique à un écart calculé de 126, pas 127 (deux pauses à 13 passages d'écart ; à 14, écart de 125, il survit). La marge de la garde est donc de 13 images. Gardé en test.
- **La garde lit ce que GGRS saura décoder, donc 10b dépend de 3a.** Après une pause, GGRS ne décode qu'une partie de la rafale (16 images de référence). Avec la dernière image écrite dans le message, la garde arrête l'éliminé un peu plus tôt : jusqu'à 28 passages d'écart entre les pauses au lieu de 26 (à la main). La spec annonçait « moins de 28 ».
- Pour savoir ce que GGRS décodera, l'enveloppe refait ses filtres : numéro de connexion (`magic`), nombre d'états, image de départ négative, données illisibles. Elle les applique au message **déjà réécrit**, celui que GGRS lira. L'essai vérifie ce miroir par une assertion ; en production, un écart donne une erreur nommée.
- La règle D n'a pas besoin du décodeur : GGRS accuse dès qu'il décode, donc la dernière image décodée est celle du dernier accusé envoyé. Le message fabriqué porte **notre** numéro de connexion vers ce pair, relevé dans un message envoyé, pas le numéro du pair.
- Le gel d'un pair bloque la répétition vers lui, et précède la première image fabriquée à sa place.
- Règles actives dans tous les scénarios de la tâche 1 (à la main) : tous ceux qui doivent tenir tiennent. Deux témoins changent : sans rattrapage, la garde arrête l'éliminé avant la panique ; sans le mécanisme, les signalements de tous les pairs sont effacés, et les parties diffèrent au lieu de paniquer.

**Non couvert.**

- `Excluded` et `Leave` (tâche 7b), le message au joueur, `Session`, UDP, Steam et de vraies machines. Rien ici ne prouve qu'`Excluded` arrive avant la garde.
- La garde déclenchée par un message **fabriqué** (combler plus de 112 images) : à tester en 10b.
- Un `poll` seul, puis `advance`, comme en production : pendant la partie, l'essai ne fait que des `advance`.
- Le conseil d'attente de GGRS, que l'essai ignore.
- La règle B (tâche 9). La règle C et l'abandon qui entre dans `G` : ici l'abandon reste local ; voir « Tâche 1c : résultat ».
- Une coupure de plus de 60 tours, plusieurs liens coupés à la fois, deux éliminés, un départ pendant la coupure, Last Stand.
- Une coupure avec des pertes : mesurée à la main, pas gardée en test.
- Linux et la CI : tout a tourné sur une seule machine Windows.

**Durée de l'essai**, sur la machine de Tom : environ 23 s en debug et 10 s en release pour 52 tests (58 s en debug pendant une compilation complète, sans échec), contre 21,0 s et 7,9 s pour les 42 de la tâche 1. Tout est joué en release. En debug, à 8 joueurs, deux séries sont réduites : les coupures (60 tours seulement) et « ne sert plus » (un sens seulement).

## Tâche 1c : résultat

- Date : 2026-12-26. Test : `crates/sb_net/tests/injection_experiment.rs`, dernière partie (11 tests de plus). Aucun code de production touché, aucune version changée.
- **Pas encore rejoué** (travail mis en pause) : la suite entière en debug avec le test corrigé ; les tours ralentis de 6 et 12 ms ; Clippy et les tests de `sb_net` et `sb_replay` sur la version finale. Ce qui suit a tourné en release, sauf mention.
- **Verdict.** En mémoire, avec GGRS 0.13.0 et un arbitre fiable joué par le test, à 3, 5 et 8 joueurs : **la règle C tient, l'abandon dans `G` tient**. Aucune des deux n'est renversée. Chaque témoin échoue pour la raison attendue.
- **Ce n'est pas tout le critère 14 quater** : l'essai n'a ni le délai de 500 ms, ni `Excluded`, ni le message au joueur. Il n'a pas non plus de négociation : `G` passe d'une machine à l'autre par l'arbitre.

**Montage.** Celui de la tâche 1b, règles A et D actives, accusé répété tous les 4 passages. Le joueur est éliminé au pas 80.

- **Règle C.** L'enveloppe garde à part les 128 dernières entrées réelles de chaque pair ; les rapports ne lisent qu'elles. L'éliminé tient le bouton de saut sans jamais le lâcher : aucune de ses entrées n'est vide. Pour qu'une partie seulement des survivants confirme l'élimination, le test retient chez les autres les entrées d'un joueur : celles d'un survivant à jour, ou celles de l'éliminé lui-même. L'éliminé, le groupe en retard et le moment changent d'un cas à l'autre.
- **Abandon.** Au pas 150, l'éliminé se fige pour de bon, ou bien son lien avec un seul joueur est coupé dans les deux sens. Une machine compte 100 entrées sans accusé et l'abandonne ; l'arbitre le met dans `G`, et chaque autre machine le gèle 0 à 6 passages plus tard. Un second joueur part 1 ou 12 passages après l'abandon. Une machine n'entend plus celui qu'elle a gelé : une décision qui attendrait son rapport ne se prendrait jamais.

**Affirmé par les tests.** Vu en release : 63 tests sur 63. En debug, pas encore rejoué : le seul passage, avant une correction du test, a donné 60 sur 63. Les 3 échecs venaient d'une attente fausse du test (« tous ont gelé l'abandonné un passage après l'abandon »), pas d'une règle. « Tient » veut dire : mêmes pas, mêmes entrées journalisées et mêmes sommes que la partie rejouée d'une traite, aucun arrêt, aucune fausse alarme.

| Cas | Joueurs | Résultat |
| --- | --- | --- |
| L'éliminé part 0 à 20 passages après le pas de son élimination, sans perte (42 cas par nombre de joueurs) | 3, 5, 8 | Tient, aucun bot. Dans chaque cas, un survivant au moins a confirmé l'élimination au moment du départ, et ceux du groupe en retard ne l'ont toujours pas confirmée quand les rapports sont pris |
| Le même départ, 4 réglages de lien : retard de 2 à 4 tours, gigue jusqu'à 6, pertes jusqu'à 20 % (12 cas par nombre de joueurs) | 3, 5, 8 | Tient, aucun bot. Même situation vérifiée |
| Éliminé abandonné, puis un second départ : lien sans défaut, puis avec retard et gigue, puis avec 10 % de pertes (12 cas par nombre de joueurs) | 3, 5, 8 | Tient. L'abandon tombe à 100 entrées sans accusé, jamais plus. La décision sur le second se prend sans le rapport de l'abandonné, et seul le second devient un bot. À 3 joueurs il ne reste qu'un survivant, comparé à la seule partie de référence. 12 passages après l'abandon, tous les autres l'ont gelé ; 1 passage après, seulement ceux qui ont compté 100 eux-mêmes |

**« 0 à 20 images » se lit en passages.** Le critère 14 bis demande un départ jusqu'à 20 images après l'élimination alors qu'un survivant ne l'a pas confirmée. L'éliminé ne joue alors que quelques pas de plus : il attend lui-même la machine en retard. Sans perte, le test affirme 17 au plus, et 16 est le plus grand vu. Avec 20 % de pertes, 16 aussi (à la main, 3 joueurs). Un départ plus tardif, avec un survivant encore en retard, n'a jamais été vu.

**Témoins.**

| Pièce retirée | Joué | Échec observé |
| --- | --- | --- |
| Règle C : rapports tirés de ce que GGRS a reçu, fabriqué compris | 3, 5, 8 ; départ 1, 10 et 20 passages après l'élimination | Rapports contradictoires, tous les survivants s'arrêtent. La première image en cause est après l'élimination : une machine y rapporte l'entrée vide qu'elle a fabriquée, une autre la vraie. **À tort** : les mêmes parties tiennent avec la règle |
| Abandon hors de `G` : chaque machine le garde pour elle | 3, 5, 8 ; les quatre cas d'abandon, sans perte | Tous les survivants restent bloqués : la décision sur le second départ attend le rapport de l'abandonné, et de lui seul |

**Mesuré à la main**, en release, non gardé en test. Tirages au hasard à graine : éliminé, groupe en retard, moment du départ. Lien : 4 tours de retard, 6 de gigue, 20 % de pertes dans chaque sens.

| Mesure | 3 joueurs | 5 joueurs | 8 joueurs |
| --- | --- | --- | --- |
| Règle C : parties qui tiennent | 1 000 sur 1 000 | 1 000 sur 1 000 | 1 000 sur 1 000 |
| dont la situation du critère 14 bis a bien eu lieu | 841 | 754 | 689 |
| Sans la règle C : arrêts à tort | 288 sur 600 | 572 sur 600 | 600 sur 600 |
| Abandon puis second départ, 1 à 30 passages après : parties qui tiennent | 1 000 sur 1 000 | 1 000 sur 1 000 | 1 000 sur 1 000 |
| dont le second départ avant que tous aient gelé l'abandonné | 15 | 133 | 189 |

- Sans la règle C, l'arrêt survient exactement dans les parties où une image fabriquée ici est vraie et différente ailleurs, jamais dans les autres (1 800 parties sur 1 800). Une des 600 parties à 5 joueurs s'est bloquée sans rapports contradictoires : l'essai juge un témoin bloqué après 0,7 s sans progrès. Série rejouée avec 10 s de patience : 577 arrêts, 23 parties qui tiennent, aucune bloquée.
- Le témoin de l'abandon hors de `G` n'a pas été joué avec des pertes.
- Les réglages mêmes du test à pertes, avec 600 autres graines chacun : la situation a eu lieu et tout a tenu 600 fois sur 600, à 3, 5 et 8 joueurs avec gigue sans perte, à 3 et 5 joueurs avec 20 % de pertes. Pas mesuré : 10 % de pertes, et 20 % à 8 joueurs.
- Aucune fausse alarme et aucun bot de trop sur ces 6 000 parties avec les règles. Une graine ne rejoue pas exactement la même partie : les relances de GGRS suivent l'horloge réelle.
- Ces chiffres ne disent rien du risque d'abandonner **à tort** un éliminé encore là : c'est la marge de la règle D (tâche 1b).

**Horloge réelle.** Tous les cas et témoins du fichier, en release, à 3, 5 et 8 joueurs : 63 sur 63 à vitesse normale, 63 sur 63 avec chaque tour ralenti de 3 ms. **6 et 12 ms : pas encore rejoué** avec l'accusé à 4 passages.

**Appris, pour les tâches 4 et 10.**

- **Les machines n'abandonnent pas toutes au même passage.** Quand l'éliminé se fige, chacune compte depuis le dernier accusé qu'elle a reçu : les abandons s'étalent alors sur plusieurs passages, avec gigue ou pertes (6 au plus à la main, mais c'est la borne du montage : l'arbitre a gelé l'éliminé partout à ce moment-là). Pendant ce temps, un autre joueur peut partir alors que certains comptent encore l'abandonné parmi les survivants. La tâche 4 doit jouer ce cas : `G` qui grandit pendant une négociation.
- La seule machine qui a abandonné l'éliminé peut être celle qui part juste après. Les autres l'abandonnent alors d'elles-mêmes, ou l'apprennent par `G` si elle a eu le temps de l'envoyer. L'arbitre de l'essai, lui, le sait toujours.
- Le comblement ne remplace jamais une image déjà donnée à GGRS. Chez une machine qui a déjà fabriqué des entrées vides, la décision en porte de vraies pour les mêmes images : elles sont laissées de côté, sans effet sur le jeu.

**Non prouvé.**

- Le délai de 500 ms, `Excluded`, `Leave` et le message clair (tâches 4, 7b et 10). La machine de l'abandonné n'est pas jugée dans ces cas : faute d'`Excluded`, rien ne l'arrête proprement.
- La négociation : rapports perdus, `G` qui grandit, deux machines qui décident en même temps (tâche 4). L'arbitre est unique et fiable.
- Un abandon pendant qu'une négociation est déjà ouverte pour un autre joueur, un abandon alors qu'un survivant n'a pas encore confirmé l'élimination, deux éliminés, un éliminé qui revient après son abandon.
- La règle B (tâche 9).
- Last Stand : l'essai joue le bac à sable et vide les entrées à un pas fixé.
- `Session`, UDP, Steam et de vraies machines. Linux et la CI : tout a tourné sur une seule machine Windows.
- Les seuils sur un vrai réseau : à mesurer sur deux PC en tâche 10.

**Durée de l'essai**, sur la machine de Tom : 21 s en release pour 63 tests. En debug : pas encore mesurée sur la version finale. Tout est joué en release. En debug, à 3, 5 et 8 joueurs, chaque survivant de la tâche 1c ne confirme que 150 pas au lieu de 600. À 8 joueurs, les séries sont en plus réduites : 7 cas sur 42, 2 sur 12, 3 sur 12, et 1 sur 4 pour le témoin de l'abandon.

## Risques

1. **L'injection repose sur la forme privée des messages de GGRS 0.13.0.** Le couplage existe déjà en lecture ; il devient plus fort. La version est figée ; toute montée devra repasser la tâche 1.
2. **Le mécanisme n'est prouvé que dans un test** (tâche 1) : arbitre joué par le test, réseau en mémoire, `Session` pas encore branchée.
3. **Partition du groupe** : deux résultats possibles pour une même partie, à régler avant un classement en ligne.
4. **Bot différent selon la version du jeu** : désynchronisation détectée, mais partie perdue.
5. **Faux départs** : le délai de silence (3 s, P) suffit à remplacer un joueur définitivement.
6. **Joueur hostile** : il peut arrêter la partie quand il veut, avec deux versions de ses entrées. Ce n'est pas pire qu'aujourd'hui, où un simple départ arrête tout. Un survivant peut aussi mentir sur les dernières entrées du partant sans être vu. Accepté dans le prototype.
7. **Les règles de l'éliminé encore connecté viennent d'une lecture** (25 décembre) : garde de file, entrées réelles, accusé répété, abandon dans `G`, ordre des accusations. La garde de file et l'accusé répété tiennent en mémoire (tâche 1b ; l'accusé, sans perte, à 4 passages), les entrées réelles et l'abandon dans `G` aussi (tâche 1c, avec un arbitre). La tâche 9 peut encore renverser l'ordre des accusations. Les seuils 100, 112, 4, 30 et 60 sont des valeurs de travail.
8. **La tâche 8 reste chargée**, même allégée : le décodeur borné est passé en tâche 3a, et le filtre de `QualityReply` dans la spec 014. Tant que la spec 014 n'est pas faite, un pair peut faire paniquer GGRS chez un autre avec une `QualityReply` absurde, en duel comme en groupe (mesure de `dir-reseau`).
9. **Un éliminé qui regarde tient 1,67 s sans répondre, un joueur en jeu 3 s.** C'est le prix de « on n'attend pas un éliminé » avec les 128 entrées de GGRS. Accepté à la place de Tom (n° 10) ; voir aussi le n° 13 pour Hugo. **Cela vaut pour tous dès la fin de la manche**, où `is_active` devient faux partout : un vainqueur figé plus de 1,67 s avant d'avoir confirmé la fin finit exclu (choix 6, « Éliminé et manche finie »). Lu, non exécuté.
10. **Les règles de fin sont prises par le producteur, pas par Hugo.** Il peut les renverser à son retour, en janvier 2027 : chaque choix tient dans une fonction ou une constante à part (tâches 9, 11, 16). Le plus visible : deux spectateurs dont le lien mutuel tombe peuvent arrêter la manche du dernier joueur (n° 12 et 13).
11. **Tom n'a pas relu la spec lui-même.** Le producteur l'a validée à sa place, sur sa délégation (25/12/2026). Hugo la relit à son retour.

## Questions pour Hugo

Hugo est absent jusqu'au début de janvier 2027 : rien ici n'a d'échéance plus tôt. Les numéros d'origine sont gardés. Trois tas. Quatre questions restent ouvertes, sans réponse. Six ont été prises par le producteur le 25 décembre 2026, option (a) à chaque fois, à confirmer par Hugo à son retour. Trois détails à régler en jouant sont pris en provisoire. Tout ce qui est pris est copié dans `docs/decisions-jour.md` avec son alternative.

**Question 9, retirée : Hugo y a déjà répondu.** Le bot joue aussi les manches suivantes. La fiche p. 7 dit : « un bot simple reprend le stickman jusqu'à la fin du jeu ». Et un jeu compte ses manches : « En soirée, 3 manches avec les points cumulés » (GDD p. 20, Last Stand).

### Change les règles ou le ressenti (questions ouvertes)

Aucune réponse n'est prise, et aucune de ces questions ne bloque une tâche.

1. **Combien de temps attend-on un joueur muet avant de le remplacer pour de bon ?** Hugo a dit que le bot reprend « tout de suite » (n° 22). Mais une coupure courte ne doit pas coûter sa place à un joueur, et pendant l'attente le jeu est figé pour tous. (a) Court, 3 s : le gel dure 3 à 4,5 s selon les cas (3 s, plus 0,5 s ou 1 s d'arbitrage, plus 0,5 s au pire pour la décision), puis le remplacement est définitif. (b) Long, 10 s : plus de coupures pardonnées, les autres figés d'autant. Seule contrainte technique : pas moins de 1,7 s. Ne bloque rien : 3 s est la valeur de travail du code, une constante.
7. **Le retour du joueur : deux textes à départager.** La fiche p. 7 dit : « un bot simple reprend le stickman jusqu'à la fin du jeu, comme le veut la règle générale. Les autres peuvent voter une pause. » Le GDD p. 3 dit : « remplacé par un bot le temps du jeu, et les autres choisissent de faire une pause jusqu'à son retour ou de continuer sans lui. » Lequel l'emporte ? (a) La fiche : pas de retour dans le jeu en cours ; la pause votée n'attend qu'un joueur encore connecté. (b) Le GDD : le joueur peut revenir dans le jeu en cours ; il faut alors envoyer l'état complet, qui n'a pas de format aujourd'hui (ADR 0007), dans une spec à part. Et au jeu suivant, où le bot n'est plus là : le joueur revient-il, ou sa place reste-t-elle vide ? Cette spec est écrite sans retour : c'est un écart avec le GDD tant que la question est ouverte. Ne bloque aucune tâche de cette spec.
12. **Deux spectateurs éliminés dont le lien mutuel tombe.** Aucun des deux n'a besoin de l'autre pour regarder, mais chacun cesse de répondre à l'autre. (a) Les deux perdent le spectacle : c'est ce que donnent les règles sans rien ajouter. (b) Seul celui au plus grand emplacement le perd, au prix d'un seuil de plus (il n'abandonne l'autre qu'à 115 images au lieu de 100). **À savoir, depuis le choix du n° 13** : s'ils étaient les deux seuls autres humains, avec (a) le joueur en jeu reste seul et sa manche s'arrête sur une victoire ; avec (b) il reste 2 humains et la manche continue. Ne bloque rien : (a) est ce que fait le code sans règle en plus, et (b) est un seuil à ajouter.
14. **L'éliminé qui a perdu le spectacle sans l'avoir voulu, aux manches suivantes.** (a) Un bot joue à sa place jusqu'à la fin du jeu, et les points sont pour lui : la fiche p. 7 à la lettre. (b) Il reprend sa place au début de la manche suivante : c'est un retour entre deux manches, lié à la question 7. Ne bloque aucune tâche : l'enchaînement des manches est au jalon 6.

### Pris par le producteur (P), à confirmer par Hugo à son retour

Pris le 25 décembre 2026, option (a) à chaque fois. Dans le code, chaque choix tient dans une fonction ou une constante à part (tâches 9, 11, 16) : Hugo peut en renverser un sans toucher aux autres.

| n° | Sujet | Pris (P) | Alternative |
| --- | --- | --- | --- |
| 2 | « Moins de 2 humains » : qui compte | Les joueurs connectés, éliminés compris. Deux éliminés qui regardent suffisent : la manche va à son terme entre bots | Seulement ceux encore en jeu : la manche s'arrête dès qu'il reste un seul humain en jeu |
| 3 | Le dernier humain était déjà éliminé | Il gagne quand même, à la lettre de la réponse n° 26, si le dernier départ est un `Leave` (n° 10) | Il garde sa place d'éliminé |
| 4 | « Ordre de sortie » des autres | Ceux encore en jeu (bot, ou joueur qui vient de partir) d'abord, le dernier parti devant ; puis les éliminés, le dernier éliminé devant | Le seul ordre des éliminations, un bot encore en jeu comptant comme sorti au moment de l'arrêt |
| 8 | Un seul lien coupé : qui sort | Entre deux joueurs en jeu, le plus grand emplacement : arbitraire, mais calculé pareil partout. Entre un joueur en jeu et un éliminé, l'éliminé cède : il perd le spectacle, aucun bot | Une règle tirée du jeu (le moins bien placé) : plus juste, mais les deux machines ne voient pas toujours le même état, et les deux sortiraient plus souvent. Ou la seule règle des emplacements : un joueur en jeu peut devenir un bot à cause d'un spectateur |
| 10 | Le dernier départ : ce que voit le joueur resté seul (câble débranché, ou dernier adversaire en panne) | **Écart avec la réponse n° 26.** Quand on passe de 2 humains à 1, seul ce dernier départ établi compte. Par `Leave` : le joueur restant gagne. Par silence, sans avoir quitté : « Connexion perdue », sans vainqueur ni classement. Raison : on ne peut pas savoir lequel des deux est en panne | La victoire au joueur restant dans les deux cas : un joueur dont le câble est débranché se voit vainqueur, pendant que la vraie partie continue sans lui |
| 13 | Le dernier autre humain est un éliminé qui perd le spectacle sans l'avoir voulu (machine figée 1,7 s, un lien tombé) | La manche s'arrête et le joueur restant gagne, à la lettre de la réponse n° 26 | La manche va à son terme contre les bots |

Quatre choses à savoir sur ces choix.

- **N° 8, deux limites.** Si le lien tombe dans les quelques images où ni l'un ni l'autre n'a encore confirmé l'élimination, l'éliminé au plus petit emplacement accuse le premier, et le joueur en jeu devient un bot (accepté, critère 9 quinquies). Si un seul sens du lien est coupé, c'est celui qu'on n'entend plus qui sort, quel que soit son emplacement (critère 9 ter).
- **N° 13 et les deux spectateurs (n° 12).** `X` est un bot, `B` joue, `E1` et `E2` regardent, et leur lien mutuel tombe. Chacun abandonne l'autre, les deux sortent, `B` reste seul humain : **la manche de `B` s'arrête et il gagne, pour un lien qui ne le concernait pas.** Seule l'option (b) du n° 12 l'évite.
- **N° 13 et n° 10 ensemble.** Si l'éliminé revient et envoie `Leave`, le joueur restant gagne (n° 13). Si sa machine meurt sans rien dire, le dernier départ est un silence : « Connexion perdue » (n° 10).
- **N° 10, ce que l'écart coûte.** Si le dernier adversaire plante vraiment, le joueur restant n'a pas de victoire : il lit « Connexion perdue ». Et une manche qui finit pendant ce silence est retenue, puis jetée (critère 16 ter) : il a peut-être gagné contre les bots, et ne le voit pas.

### Pris en provisoire, à corriger par Hugo

Détails à régler en jouant. Chaque choix est marqué (P) dans le texte.

| n° | Sujet | Pris (P) | Alternative |
| --- | --- | --- | --- |
| 5 | Niveau du bot | Il revient sur la plateforme et donne des coups normaux ; il ne charge pas et ne pare pas | Un bot qui pare et charge : partie plus intéressante, mais des points donnés à un absent |
| 6 | Marque et texte du remplacement | Marque « BOT » près du nom ; texte « J3 est parti, un bot le remplace » | Un autre texte, ou une autre marque |
| 11 | Ce que lit l'éliminé qui perd le spectacle (machine muette 1,7 s, joueur en jeu injoignable, ou trop de retard) | Le même message que le joueur exclu (tâche 17) | Un texte à part, qui dit que la partie continue sans lui |

## Tranché par le producteur à la place de Tom (25/12/2026)

Trois décisions : ce qui est difficile à défaire, ou change ce que vit un joueur. Le producteur les a prises à la place de Tom, qui lui a délégué ces réponses et confirmé la délégation le 25 décembre (relayé par le producteur). Tom ne les a pas relues lui-même. Les numéros d'origine sont gardés.

1. **Le mécanisme réseau, en bloc : oui** (anciennes questions 1, 2 et 3). Trois pièces qui ne vont pas l'une sans l'autre : des messages de GGRS fabriqués dans l'enveloppe du socket ; un canal de groupe sur les trois transports ; `bot_input` et `is_active` ajoutés au contrat `MiniGame` (ADR 0006), à la place du « non » de T10. La tâche 1 a réussi dans l'essai, et le canal servira au vote de pause. Difficile à défaire : les tâches 3 à 10 reposent dessus. **Alternative écartée : une copie corrigée de GGRS.** Coût : une dépendance à maintenir, l'accord sur l'image à écrire quand même, et l'essai des tâches 1, 1b et 1c à refaire sur la copie.
4. **Partition en deux moitiés : oui dans le prototype, à revoir avant tout classement en ligne.** Chaque moitié d'au moins 2 humains continue avec des bots : deux résultats pour une même partie. **Alternative écartée : exiger une majorité.** Coût : elle contredit « on continue à 2 humains » (n° 26), une coupure à 4 contre 4 arrête tout le monde, et sans serveur chaque moitié doit encore savoir combien elle est.
10. **Un éliminé qui regarde tient 1,67 s, un joueur en jeu 3 s : oui.** Personne n'attend un éliminé. À 100 entrées sans accusé il est abandonné : il entre dans `G` et perd le spectacle pour de bon, même si un seul lien est en cause. S'il était le dernier autre humain, la manche s'arrête (n° 13 pour Hugo). Aux manches suivantes, un bot jouera peut-être à sa place : c'est la question 14 pour Hugo, ouverte. C'est le prix des 128 entrées de GGRS. **Alternative écartée : l'enveloppe renvoie elle-même nos entrées au-delà de 128**, et l'éliminé tient 3 s. Coût : un chemin de messages fabriqués de plus, une tâche d'essai et une tâche de code. Autre alternative : le même délai pour tous ; un éliminé qui part fige alors les autres, contre la réponse n° 22.

### Pris, réversible

Une ligne chacun. Pris en bloc par le producteur à la place de Tom ; chaque ligne se change ensuite sans toucher aux autres. Les numéros 5 à 12 sont ceux des anciennes questions.

| n° | Pris | Sinon |
| --- | --- | --- |
| 5 | Le replay ne dit pas qui était un bot : format 1 gardé | Un champ de plus, format 2 |
| 6 | Deux versions dont le bot diffère : même build pour tous, puis version exigée par le lobby (jalon 6) | Une poignée de main de version dans `sb_net` |
| 7 | Un groupe commencé à 2 garde l'arrêt actuel, sans bot | Bot aussi à 2 : la règle n° 26 arrête la manche aussitôt |
| 8 | Éliminé figé quand un autre joueur part : les autres attendent son rapport, 3 s au plus | Décider sans lui, au risque de lui couper le spectacle |
| 9 | Filtre de `QualityReply` : **sorti de cette spec, vers la spec 014** (décision du producteur). Le décodeur borné passe en tâche 3a | Le garder dans la tâche 8 : la panique, montrée en duel par `dir-reseau`, attendrait le bot |
| 11 | Étalement des accusations : 30 images entre joueurs en jeu, 60 pour un éliminé (H) | Aucun : sur un lien coupé, les deux joueurs sortent |
| 12 | Tâches d'essai 1b et 1c avant le code ; relecture à 3 pour 1b, 1c, 3a, 3b, 7b, 10 et 10b | Coder d'abord, au risque de coder une règle fausse |
| 13 | Seuils 100 (abandon), 112 (garde de file), 4 (accusé répété) : valeurs de travail | 100, 112 et 4 essayés en tâche 1b, 100 aussi en tâche 1c ; à mesurer sur deux PC en tâche 10 avant d'être figés |
| 14 | Garde de file (règle A) : fin nommée avant la panique de GGRS | Laisser le pont attraper la panique : erreur sans nom |
| 15 | Rapports d'entrées réelles seulement (règle C) | Rapports tirés de GGRS, comme dans l'essai de la tâche 1 : arrêt à tort (vu en tâche 1c) |
| 16 | Accusé répété tous les 4 passages (règle D) | Toutes les 8 : 8 abandons à tort sur 600 à 3 joueurs, simulé. Ou abandon dès 16 images sans accusé |
| 17 | Départ établi : `Leave` ou silence complet avant de retirer un humain du compte | Accusés fabriqués sans `G` jusqu'au délai de silence : un état de plus, rapport attendu 1,3 s de plus |
| 18 | Avant la tâche 11 : arrêt nommé, sans vainqueur, à moins de 2 humains | Rien : la session continue seule |
| 19 | Retard d'un éliminé : sur les vraies machines en jeu ; s'il n'y en a plus, sur l'image la plus avancée vue chez un autre survivant | Aucun rattrapage dans ce second cas : les éliminés ne finissent pas au même moment |
| 20 | Coupure à sens unique : celui qu'on n'entend plus sort | Un second détecteur (accusés qui n'avancent plus), pour que le plus grand emplacement cède toujours |
| 21 | Lien coupé avant toute confirmation de l'élimination : accepté qu'un joueur en jeu devienne un bot | Un tiers refuse l'accusation : `G` ne grandit plus par simple union |
| 22 | Une machine à qui il manque une entrée s'arrête seule ; les autres continuent | Arrêt pour tous |
| 23 | `Excluded` : 3 envois, puis un toutes les 30 images au plus (H) ; reçu en tâche 7b | Aucun message : le joueur exclu attend sans savoir |
| 24 | Tâche 7b ajoutée, pour que 7 tienne en une demi-journée | Tout dans la tâche 7 |
| 25 | `is_active` de Last Stand faux pour tous dès la fin de la manche ; le classement est acquis une fois sorti, et plus rien ne le change (choix 6) | `is_active` vrai après la fin pour ceux encore en jeu : un vainqueur parti fige 3 s une scène finie, mais un vainqueur figé 1,7 s n'est plus exclu |
| 26 | Résultat retenu jusqu'à l'accusé d'un autre humain sur nos entrées du pas de fin | Jusqu'à un simple message reçu : deux vainqueurs quand un seul sens est coupé |
| 27 | Deux départs établis au même passage, dont un silence : le silence compte | Le `Leave` compte : une victoire donnée dans le doute |
| 28 | Tâche 3a ajoutée pour le décodeur borné | Dans 3b : plus d'une demi-journée |
