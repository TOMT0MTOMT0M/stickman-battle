# 014 — Un faux paquet de mesure n'arrête plus la partie

## But

Aujourd'hui, un joueur de la partie peut arrêter le jeu d'un autre avec **un seul paquet** : la réponse au ping de GGRS (`QualityReply`), avec une heure fausse. Il peut aussi le figer avec un seul rapport d'avance faux (`QualityReport`). Après cette tâche, `sb_net` jette ces paquets et la partie continue.

**Ce que risque le joueur.** La partie en ligne s'arrête net pour lui. Le programme ne se ferme pas : le pont attrape la panique (`online_loop.rs`) et supprime la session, mais plus rien ne repart (« relancez le jeu », `host.rs`). Les autres le voient muet, puis déconnecté au bout de 60 s, et la partie finit pour tout le groupe. Figé par une fausse avance, il passe aussi pour celui qui a quitté.

**Qui peut le faire.** Il faut un programme modifié : un joueur normal n'envoie jamais ces paquets. Par Steam, seul un joueur de la partie le peut, car les autres expéditeurs sont jetés (`transport::wire`). En UDP, réservé à la boucle locale, un programme du même PC le pourrait en imitant l'adresse.

**Origine.** La spec 013 range ce filtre dans sa tâche 8 et note l'alternative « une petite tâche à part avant 3b » (« Pris, réversible », n° 9). C'est cette alternative qui est retenue, car la panique existe déjà en duel.

## La panique, montrée

GGRS 0.13.0, `network/protocol.rs`. `on_quality_reply` (l. 783) calcule l'aller-retour : heure de la machine moins `pong`, l'heure que l'autre renvoie. `update_local_frame_advantage` (l. 297) multiplie ensuite la moitié de cet aller-retour par 60, dans un `i32`. Au-delà de 71 582 790 ms (19,9 h), le produit déborde. Le dépôt compile avec `overflow-checks = true` (ADR 0002), donc GGRS panique en release aussi.

Essai jetable du 25 décembre 2026, hors du dépôt : vraies `Session` de `sb_net`, transport en mémoire, un joueur qui ajoute des paquets faux.

| Cas | Debug | Release |
| --- | --- | --- |
| Témoin, aucun paquet faux, 2 et 3 joueurs | la partie avance | la partie avance |
| Un `pong = 0` en jeu, duel | **panique**, `protocol.rs:303`, « attempt to multiply with overflow » ; l'autre voit une interruption | **même panique** |
| `pong` vieux de 19,9 h (la borne calculée), duel | **panique** | **même panique** |
| Un `pong` 500 ms sous cette borne, duel | pas de panique ; la partie avance, ping affiché de 71 582 307 ms | pas de panique, mais **la partie se fige presque** : environ 130 pas joués au lieu de 411 |
| Un `pong` vieux de 10 s, duel | la partie avance, ping affiché faux | 3 à 4 pas sautés, ping affiché faux |
| Des `pong` vieux de 10 s pendant 5 s, duel | la partie se fige presque (255 et 246 pas au lieu d'environ 530) | pareil (249 et 240 pas) |
| Un `pong` de 10 min dans le futur, duel | la partie avance | la partie avance |
| `pong = 0` pendant la poignée de main, duel | **panique au pas 1** | **même panique** |
| `pong = 0` à 3 et 4 joueurs, envoyé à un seul | **le joueur visé panique** ; les autres restent bloqués, puis le déclarent déconnecté | pareil |
| `pong = 0` à 3 joueurs, envoyé aux deux autres | **les deux paniquent** ; l'envoyeur finit seul, déconnecté | pareil |
| Un `QualityReport` avec une avance de 32 767, duel | pas de panique ; la victime est **figée jusqu'à la fin de l'essai** (299 pas sautés, environ 5 s) | pareil |

L'écart entre debug et release sous la borne vient sans doute du moment où part le rapport suivant, pas du mode de compilation (supposé, non vérifié).

GGRS a corrigé la multiplication sur sa branche principale ([PR 126](https://github.com/gschup/ggrs/pull/126), 30 novembre 2026), dans aucune version publiée à ce jour. Notre version est figée, et l'avance n'y est toujours pas bornée : le filtre reste utile.

**Second défaut, sans tricheur, vu par lecture et jamais exécuté.** `network_stats` (l. 308 à 314) soustrait l'heure de création de la session à l'heure courante, dans un entier sans signe. Si l'horloge du PC **recule** avant cette heure (réglage à la main, remise à l'heure), la soustraction déborde et GGRS panique. `Session` appelle cette fonction à chaque image pour le ping. Le cas est rare, surtout possible en début de partie.

## La règle

1. **Réponse au ping.** Entre le transport et GGRS, dans l'enveloppe du socket que `Session` pose déjà pour ses compteurs (`counters::Counted`), une `QualityReply` ne passe que si `maintenant − 2 s ≤ pong ≤ maintenant`. « Maintenant » est l'horloge que lit GGRS (`SystemTime`), lue à la réception. Sinon, elle est jetée et comptée. GGRS garde alors son dernier ping.
2. **Rapport d'avance.** Au même endroit, un `QualityReport` ne passe que si son avance est entre −60 et 60 images. Sinon, il est jeté et compté : GGRS n'y répond pas et garde la dernière avance.
3. **Horloge qui recule.** `Session` ne demande pas `network_stats` à GGRS tant que l'horloge est avant l'heure de création de la session. Le ping est alors absent, comme pendant la première seconde.

Placé dans l'enveloppe, le filtre couvre les trois transports (mémoire, UDP, Steam). Dans `transport/wire.rs`, il ne couvrirait pas le maillage en mémoire, donc pas les tests de session.

**Pourquoi 60 images.** L'avance honnête reste proche de la fenêtre (8), du délai (2) et de la moitié de l'aller-retour ; 60 images laissent la place à un aller-retour de près de 2 s (H). La tâche 1 relève la plus grande avance vue dans les tests de session avec délais et pertes, et la donne dans la PR.

**Pourquoi 2 s.** Tout seuil sous 19,9 h évite la panique, mais GGRS se sert aussi de l'aller-retour pour estimer l'avance des joueurs : un ping faux fait attendre l'un d'eux. À 2 s, l'erreur ne dépasse pas 60 images. Jeter une vraie réponse ne coûte qu'une mesure de ping, et une partie dont l'aller-retour dure 2 s est déjà bloquée (fenêtre de 8 images, délai d'entrée de 2).

## Hors périmètre

- **Le décodage des entrées de GGRS** (`bitfield-rle`), qui peut aussi faire tomber le jeu de l'autre (ADR 0012, risque noté). C'est un autre message et un autre correctif, à faire avant toute sortie publique.
- **Un joueur qui fait attendre** en retardant ou en n'envoyant plus ses entrées : les autres savent qui les bloque ; à revoir avec le classement.
- **Une `ChecksumReport` fausse** : l'essai n'a rien montré de concluant.
- Exclure ou signaler le tricheur, changer la version de GGRS ou la copier, changer `sb_sim`, un replay ou l'affichage.

## Critères de réussite

1. Une `Session` qui reçoit `pong = 0` d'un pair en jeu ne panique pas et continue au moins 600 pas ; les deux machines ont les mêmes sommes. Le même test, sans le filtre, échoue sur la panique de `protocol.rs:303` ; la PR en donne la sortie.
2. Le critère 1 tient à 3 joueurs, et quand le paquet arrive pendant la poignée de main.
3. À la limite : `pong` égal à maintenant, ou vieux de 2 s exactement, passe ; vieux de 2 s et 1 ms, ou 1 ms dans le futur, est jeté ; 0 et la plus grande valeur d'un `u128` sont jetés, sans débordement. Une avance de −60 ou 60 passe ; −61, 61 et les deux extrêmes d'un `i16` sont jetés.
3 bis. Une `Session` qui reçoit une avance de 32 767 ne saute aucun pas de plus que le témoin, à 2 et 3 joueurs. Le même test échoue sans le filtre.
4. Aucun autre type de message n'est jeté ni modifié.
5. Sans paquet faux, aucun message n'est jeté sur une partie de 600 pas, avec et sans délais et pertes, et le ping est mesuré comme avant.
6. Les messages jetés sont comptés par emplacement dans `SessionCounters` et dans son relevé en texte. Ils restent comptés comme messages reçus.
7. Une horloge avant l'heure de création donne un ping absent, sans appel à `network_stats` ; une fois l'heure repassée, le ping revient.
8. Les tests de session du duel et du groupe passent sans changer ce qu'ils vérifient. `Cargo.lock` et `SIM_VERSION` ne changent pas.

## Cas limites

| Cas | Comportement attendu |
| --- | --- |
| Réponse lente mais honnête (plus de 2 s) | Jetée ; la suivante mesure le ping |
| L'horloge du PC avance d'un coup entre la question et la réponse | Réponse jetée ; sans le filtre, un saut de plus de 19,9 h ferait paniquer sans tricheur |
| L'horloge recule de quelques millisecondes | Une réponse est jetée au plus tant que l'heure n'est pas rattrapée ; le ping garde sa valeur |
| Horloge avant 1970 | GGRS panique de lui-même (`expect`) : non couvert |
| Rafale de faux paquets | Tous jetés et comptés ; `MAX_PACKETS_PER_RECEIVE` borne déjà le travail par image |
| Réponse fausse mais de moins de 2 s | Passe : le ping affiché est faux, la partie peut ralentir un peu. Pas pire que ce qu'un joueur obtient en retardant ses entrées |
| Expéditeur hors de la partie | Jeté plus bas (`wire.rs`), ou ignoré par GGRS en mémoire ; rien ne change |

## Tests attendus

- **Unitaires**, à côté du filtre : critères 3 et 4, l'heure étant un argument. Les octets viennent de la forme `bincode` des messages, comme dans `counters.rs`. Un test vérifie les numéros des types `QualityReport` et `QualityReply` contre des messages produits par GGRS.
- **Session, sur le maillage en mémoire** : critères 1, 2, 3 bis, 5 et 6, en debug et en release (la CI lance les deux).
- **Horloge** : critère 7 sur une fonction pure qui reçoit les deux heures. Le recul de l'horloge du PC n'est pas essayé en vrai.
- **Déterminisme et replays** : rien de nouveau ; `cargo test -p sb_net -p sb_replay` reste vert.
- **Non couvert** : un vrai paquet faux par Steam. Le filtre est au-dessus du transport, le même code sert partout.

## Découpage

| # | Tâche | Agent | Dépend de | Taille | Vérification |
| --- | --- | --- | --- | --- | --- |
| 1 | Filtre des réponses et des avances, compteur, tests | `net-dev` | cette spec fusionnée | 1/2 j | critères 1 à 6 et 8 ; les tests 1 et 3 bis échouent d'abord sans le filtre ; relecture à trois |
| 2 | Horloge qui recule | `net-dev` | 1 (même fichier `session.rs`) | 1/4 j | critères 7 et 8 ; relecture à trois |

La tâche 1 passe avant la tâche 3b de la spec 013, dont l'enveloppe se pose au même endroit. La tâche 8 de la 013 n'a plus ce filtre à faire ; elle garde le décodeur borné.

## Pris, réversible

| # | Point | Pris | Alternative |
| --- | --- | --- | --- |
| 1 | Âge maximal d'une réponse | 2 s | 10 s : des réponses fausses en rafale figent alors presque la partie (essai) |
| 2 | Comment reconnaître une vraie réponse | Son âge, sans mémoire | Garder les heures envoyées et n'accepter qu'elles : plus strict, mais un état par pair, et rien contre un saut d'horloge |
| 3 | Que faire du tricheur | Jeter et compter | Arrêter la partie avec une erreur nommée |
| 4 | Plus grande avance acceptée | 60 images | 20, plus strict, au risque de jeter un joueur honnête à fort ping |

## Questions pour Hugo

Aucune : aucune règle de jeu ne change.

## Questions pour Tom

Aucune.
