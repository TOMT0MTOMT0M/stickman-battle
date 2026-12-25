# 014 — Un faux paquet de mesure n'arrête plus la partie

## But

Aujourd'hui, un joueur de la partie peut arrêter le jeu d'un autre avec **un seul paquet** : la réponse au ping de GGRS (`QualityReply`), avec une heure fausse. Il peut aussi le figer avec un seul rapport d'avance faux (`QualityReport`). Après cette tâche, `sb_net` corrige ou jette ces paquets, et la partie continue.

**Ce que risque le joueur.** La partie en ligne s'arrête net pour lui. Le programme ne se ferme pas : le pont attrape la panique (`online_loop.rs`) et supprime la session, mais plus rien ne repart (« relancez le jeu », `host.rs`). Les autres le voient muet, puis déconnecté au bout de 60 s, et la partie finit pour tout le groupe. Figé par une fausse avance, il passe aussi pour celui qui a quitté.

**Qui peut le faire.** Il faut un programme modifié : un joueur normal n'envoie jamais ces paquets. Par Steam, seul un joueur de la partie le peut, car les autres expéditeurs sont jetés (`transport::wire`). En UDP, réservé à la boucle locale, un programme du même PC le pourrait en imitant l'adresse.

**Origine.** Le filtre de `QualityReply` vient de la tâche 8 de la spec 013. Le producteur l'en a sorti le 25 décembre 2026 (spec 013 mise à jour, PR 154, « Pris, réversible », n° 9), car la panique existe déjà en duel.

## La panique, montrée

GGRS 0.13.0, `network/protocol.rs`. `on_quality_reply` (l. 783) calcule l'aller-retour : heure de la machine moins `pong`, l'heure que l'autre renvoie. `update_local_frame_advantage` (l. 297) multiplie ensuite la moitié de cet aller-retour par 60, dans un `i32`. Au-delà de 71 582 790 ms (19,9 h), le produit déborde. Le dépôt compile avec `overflow-checks = true` (ADR 0002), donc GGRS panique en release aussi.

Essai jetable du 25 décembre 2026, hors du dépôt : vraies `Session` de `sb_net`, transport en mémoire, un joueur qui ajoute des paquets faux.

| Cas | Debug | Release |
| --- | --- | --- |
| Témoin, aucun paquet faux, 2 et 3 joueurs | la partie avance | la partie avance |
| Un `pong = 0` en jeu, duel | **panique**, `protocol.rs:303`, « attempt to multiply with overflow » ; l'autre voit une interruption | **même panique** |
| `pong` vieux de 19,9 h (la borne calculée), duel | **panique** | **même panique** |
| Un `pong` 500 ms sous cette borne, duel | pas de panique ; la partie avance, ping affiché de 71 582 307 ms | pas de panique, mais **la partie se fige presque** : environ 130 pas joués au lieu de 411 |
| Un seul `pong` vieux de 10 s, duel | la partie avance, ping affiché faux | 3 à 4 pas sautés, ping affiché faux |
| Des `pong` vieux de 10 s pendant 5 s, duel | la partie se fige presque (255 et 246 pas au lieu d'environ 530) | pareil (249 et 240 pas) |
| Un `pong` de 10 min dans le futur, duel | la partie avance | la partie avance |
| `pong = 0` pendant la poignée de main, duel | **panique au pas 1** | **même panique** |
| `pong = 0` à 3 et 4 joueurs, envoyé à un seul | **le joueur visé panique** ; les autres restent bloqués, puis le déclarent déconnecté | pareil |
| `pong = 0` à 3 joueurs, envoyé aux deux autres | **les deux paniquent** ; l'envoyeur finit seul, déconnecté | pareil |
| Un `QualityReport` avec une avance de 32 767, duel | pas de panique ; la victime est **figée jusqu'à la fin de l'essai** (299 pas sautés, environ 5 s) | pareil |

L'écart entre debug et release sous la borne vient sans doute du moment où part le rapport suivant, pas du mode de compilation (supposé, non vérifié).

GGRS a corrigé la multiplication sur sa branche principale ([PR 126](https://github.com/gschup/ggrs/pull/126), 30 novembre 2026), dans aucune version publiée à ce jour. Notre version est figée, et l'avance n'y est toujours pas bornée : le filtre reste utile.

**Somme de contrôle fausse, vue par lecture puis montrée par la tâche 1.** `on_checksum_report` (l. 803 à 806) calcule « image annoncée moins 310 » dès que 32 sommes d'un pair sont en attente. Plus de 32 rapports d'images distinctes que GGRS garde en attente, puis un rapport de l'image `i32::MIN`, font déborder la soustraction : même arrêt que `pong = 0` (`protocol.rs:805`, « attempt to subtract with overflow », en debug et en release). L'essai ne l'a pas montré, car il renvoyait toujours la même image.

**Sommes d'images lointaines, vues par lecture (relecture de la tâche 1).** Au même endroit, GGRS ne jette que les images plus anciennes que « image annoncée moins 310 ». Des images lointaines en ordre décroissant (`i32::MAX`, puis `i32::MAX − 1`…) restent donc toutes, et GGRS reparcourt sa table à chaque rapport et à chaque pas : la mémoire grossit et la partie ralentit. Le ralentissement n'a pas été mesuré.

**Horloge qui recule, sans tricheur, vue par lecture et jamais exécutée.** `network_stats` (l. 308 à 314) soustrait l'heure de création de la session à l'heure courante, dans un entier sans signe. Si l'horloge du PC **recule** avant cette heure (réglage à la main, remise à l'heure), la soustraction déborde et GGRS panique. `Session` appelle cette fonction à trois endroits : `ping_ms`, `peers` et `sample_pings`, ce dernier à chaque image. Le cas est rare, surtout possible en début de partie.

## La règle

Les trois premières règles s'appliquent entre le transport et GGRS, dans l'enveloppe du socket que `Session` pose déjà pour ses compteurs (`counters::Counted`), aux messages des pairs de la session. Elles couvrent ainsi les trois transports (mémoire, UDP, Steam). Dans `transport/wire.rs`, elles ne couvriraient pas le maillage en mémoire, donc pas les tests de session.

1. **Réponse au ping** (`QualityReply`). Le `pong` est **ramené** entre `maintenant − 2 s` et `maintenant`. « Maintenant » est l'horloge que lit GGRS (`SystemTime`), lue à la réception.
2. **Rapport d'avance** (`QualityReport`). L'avance est **ramenée** entre −20 et 20 images. Le reste du message ne change pas : GGRS y répond, et l'autre garde sa mesure de ping.
3. **Somme de contrôle** (`ChecksumReport`). `S` est la première image du dernier message d'entrées que **nous** avons envoyé à ce pair (`start_frame`). Le message est gardé si son image est entre `S − 512` et `S + 128`, bornes comprises, et **jeté** sinon. Il est jeté aussi si l'image est négative, ou si aucun message d'entrées n'est encore parti vers ce pair. (P)
4. **Horloge qui recule.** Les trois appels à `network_stats` passent par une seule garde de `Session` : tant que l'horloge est avant l'heure de création de la session, GGRS n'est pas interrogé et le ping est absent, comme pendant la première seconde. Cette heure est lue **après** `start_p2p_session`, sinon elle pourrait précéder celle de GGRS.

**Ramener plutôt que jeter.** Avec les règles 1 et 2, un joueur honnête n'est jamais privé d'un message. Avec un aller-retour de plus de 2 s, son ping s'affiche à 2 s et l'alerte de ping élevé vient quand même ; jeté, il resterait à 0.

**Pourquoi 2 s.** Une partie dont l'aller-retour dure 2 s est déjà bloquée (fenêtre de 8 images, délai d'entrée de 2). L'erreur sur l'avance ne dépasse pas 60 images, jusqu'à la mesure suivante (200 ms).

**Pourquoi 20 images.** L'avance honnête vaut environ la moitié de l'aller-retour en images, plus ou moins 10. À 300 ms, elle atteint 19. GGRS fait sauter à la machine en avance la moitié de l'écart, au plus une fois toutes les 60 images. Une avance fausse, répétée sans arrêt, coûte donc au pire 10 à 14 pas tous les 60 (calculé, non mesuré). À 60 images, ce serait une trentaine, et la victime paraîtrait responsable du ralentissement.

**Pourquoi cette fenêtre d'images.** Lu dans GGRS 0.13.0. En haut : un pair n'annonce qu'une image confirmée, donc dont il a reçu notre entrée ; un message d'entrées en porte 129 au plus, et sa première image ne recule jamais. En bas : un pair annonce une image dès qu'elle est confirmée, et GGRS ne garde nos propres sommes que sur 310 images environ. Un rapport honnête n'est donc jeté que s'il arrive avec plus de 7 s de retard, et il ne serait comparé à rien. La borne vient de ce que nous envoyons, pas de l'image que le pair dit avoir reçue (`ack_frame`) : un tricheur la choisit. N'accepter que des images croissantes jetterait un rapport honnête arrivé dans le désordre.

## Hors périmètre

- **Le décodage des entrées de GGRS** (`bitfield-rle`), qui peut aussi faire tomber le jeu de l'autre (ADR 0012, risque noté). Dans la même fonction, le numéro de la première image n'est pas borné non plus (`protocol.rs:732`). C'est un autre message et un autre correctif, à faire avant toute sortie publique ; la tâche 3a de la spec 013 en écrit le décodeur borné.
- **Un joueur qui fait attendre** en retardant ou en n'envoyant plus ses entrées : les autres savent qui les bloque ; à revoir avec le classement.
- **Une somme de contrôle fausse pour une vraie image** : elle fait annoncer une désynchronisation et arrête la partie pour tous. Rien ne la distingue ici d'une vraie.
- Exclure ou signaler le tricheur, changer la version de GGRS ou la copier, changer `sb_sim`, un replay ou l'affichage.

## Critères de réussite

Dans les tests de session, l'injecteur reprend le `magic` relevé dans un vrai message du tricheur, sinon GGRS ignore le faux paquet et le test ne prouve rien. Les tours suivent une cadence réelle d'environ 60 par seconde, car GGRS cadence ses rapports sur l'horloge (200 ms), et chaque test vérifie qu'un ping non nul a été mesuré. Le harnais obéit à `Session::skip_frames`, comme `online_loop.rs`.

1. Une `Session` qui reçoit `pong = 0` d'un pair en jeu ne panique pas et continue au moins 600 pas ; les deux machines ont les mêmes sommes. Le même test, sans le filtre, échoue sur la panique de `protocol.rs:303` ; la PR en donne la sortie.
2. Le critère 1 tient à 3 joueurs, et quand le paquet arrive pendant la poignée de main.
3. Une `Session` qui reçoit une seule avance de 32 767 saute au plus 10 pas, à 2 et 3 joueurs. Le même test échoue sans le filtre.
4. Une `Session` qui reçoit plus de 32 sommes d'images distinctes, dans la fenêtre et que GGRS garde en attente, puis une somme de l'image `i32::MIN` ne panique pas et continue. Sans la règle 3, le même test échoue à chaque fois sur la panique de `protocol.rs:805`. Une rafale de sommes d'images lointaines, en ordre décroissant, est jetée en entier : GGRS n'en reçoit aucune, et la partie continue. Une vraie désynchronisation reste détectée.
5. Aux bornes : un `pong` égal à maintenant ou vieux de 2 s exactement ne change pas ; 1 ms de plus d'un côté ou de l'autre est ramené à la borne ; 0 et la plus grande valeur d'un `u128` aussi, sans débordement. Une avance de −20 ou 20 ne change pas ; −21, 21 et les deux extrêmes d'un `i16` sont ramenés. Une somme de l'image `S − 512` ou `S + 128` passe ; une image de plus d'un côté ou de l'autre est jetée, comme −1, `i32::MIN` et toute image avant notre premier message d'entrées. Aucun calcul ne déborde aux extrêmes d'un `i32`.
6. Tout autre message, et tout message dans les bornes, arrive à GGRS **octet pour octet** identique.
7. Sans paquet faux, sur 600 pas, rien n'est ramené ni jeté, sans délai puis avec 150 ms d'aller-retour et 5 % de pertes. La PR donne la plus grande avance vue.
8. `SessionCounters` compte par emplacement les messages ramenés (`corrected`) et jetés (`dropped`), et son relevé en texte les écrit. Ils restent comptés comme reçus. Le test du relevé change de nombre de lignes pour cette raison.
9. Une horloge avant l'heure de création donne un ping absent ; une fois l'heure repassée, le ping revient. La décision est une fonction pure, testée ; que les trois appels passent par elle se vérifie à la relecture.
10. Les tests de session du duel et du groupe passent sans changer ce qu'ils vérifient. `Cargo.lock` et `SIM_VERSION` ne changent pas.

## Cas limites

| Cas | Comportement attendu |
| --- | --- |
| Lien honnête à plus de 2 s d'aller-retour | Ping affiché : 2 s |
| Lien honnête à plus de 300 ms environ | L'avance peut être ramenée à 20 : la synchronisation des vitesses est un peu moins juste, la partie continue. Au-delà de 700 ms environ, la machine en avance peut ne plus recevoir de conseil d'attente ; la partie est déjà bloquée à ce ping |
| L'horloge du PC avance d'un coup entre la question et la réponse | Ping de 2 s jusqu'à la mesure suivante ; sans le filtre, un saut de plus de 19,9 h ferait paniquer sans tricheur |
| L'horloge recule de quelques millisecondes | Une réponse partie avant le recul est ramenée à maintenant : ping de 0 jusqu'à la mesure suivante |
| Horloge avant 1970 | GGRS panique de lui-même (`expect`) : non couvert |
| Rafale de faux paquets | Tous ramenés ou jetés, et comptés. `MAX_PACKETS_PER_RECEIVE` borne chaque réception (UDP, Steam), pas le travail d'une image affichée : le pont fait un `poll`, puis un `advance` par pas dû, et chacun reçoit. GGRS reparcourt en plus sa table de sommes à chaque rapport une fois 32 sommes en attente ; la règle 3 borne cette table à moins de 1 000 images par pair |
| Somme honnête en retard de plus de 7 s environ | Jetée et comptée ; GGRS n'aurait plus rien à quoi la comparer |
| Machine honnête qui se fige un instant | Des mesures peuvent être ramenées, chez elle et chez les autres : `corrected` n'est pas une preuve de triche |
| Mesures fausses mais dans les bornes, répétées | La partie peut ralentir, au pire de 10 à 14 pas tous les 60. À revoir avec le classement |
| Expéditeur hors de la partie | Jeté plus bas (`wire.rs` par Steam, `udp.rs` en UDP) ou ignoré par GGRS en mémoire ; ni ramené ni compté ici |

## Tests attendus

- **Unitaires**, à côté du filtre : critères 5 et 6, l'heure étant un argument. Les octets viennent de la forme `bincode` des messages, comme dans `counters.rs`. Un test vérifie les numéros des types `QualityReport` (4), `QualityReply` (5) et `ChecksumReport` (6) contre des messages produits par GGRS.
- **Session, sur le maillage en mémoire** : critères 1 à 4, 7 et 8, en debug et en release (la CI lance les deux). Rester court : quelques cas de 10 s, pas une série.
- **Horloge** : critère 9. Le recul de l'horloge du PC n'est pas essayé en vrai.
- **Déterminisme et replays** : rien de nouveau ; `cargo test -p sb_net -p sb_replay` reste vert.
- **Non couvert** : un vrai paquet faux par Steam. Le filtre est au-dessus du transport, le même code sert partout.

## Découpage

| # | Tâche | Agent | Dépend de | Taille | Vérification |
| --- | --- | --- | --- | --- | --- |
| 1 | Les trois règles de l'enveloppe, compteurs, tests | `net-dev` | cette spec fusionnée | 1/2 j | critères 1 à 8 et 10 ; les tests 1, 3 et 4 échouent d'abord sans le filtre ; relecture à trois |
| 2 | Horloge qui recule | `net-dev` | 1 (même crate, mêmes tests) | 1/4 j | critères 9 et 10 ; relecture à trois |

La tâche 1 passe avant la tâche 3b de la spec 013, dont l'enveloppe se pose au même endroit. La tâche 8 de la 013 n'a plus ce filtre à faire.

## Pris, réversible

| # | Point | Pris | Alternative |
| --- | --- | --- | --- |
| 1 | Aller-retour maximal cru | 2 s | 10 s : des réponses fausses en rafale figent alors presque la partie (essai) |
| 2 | Mesure hors bornes | La ramener à la borne | Jeter le message : plus simple, mais un joueur honnête à fort ping perd ses mesures |
| 3 | Comment reconnaître une vraie réponse | Son âge, sans mémoire | Garder les heures envoyées et n'accepter qu'elles : plus strict, mais un état par pair, et rien contre un saut d'horloge |
| 4 | Plus grande avance crue | 20 images (H) | 60 : ne touche aucun joueur honnête sous 1,7 s, mais laisse un tricheur ralentir la partie d'un tiers ou plus |
| 5 | Que faire du tricheur | Corriger et compter | Arrêter la partie avec une erreur nommée |
| 6 | Images crues d'une somme de contrôle | De `S − 512` à `S + 128`, autour de nos propres envois | Rejeter seulement les images négatives : la table de GGRS peut alors grossir sans fin |

## Questions pour Hugo

Aucune : aucune règle de jeu ne change.

## Questions pour Tom

Aucune.
