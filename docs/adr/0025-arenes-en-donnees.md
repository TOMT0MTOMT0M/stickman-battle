# 0025 : les arènes sont des données constantes numérotées

- Statut : Accepté en provisoire par le producteur à la place de Tom (26/12/2026) ; à confirmer par Hugo (spec 016)
- Date : 2026-12-26
- Décideurs : le producteur à la place de Tom (tech lead) ; Hugo pour le game design

## Contexte

La spec 016 ajoute des arènes au Sabre et à Last Stand. Le rollback sauvegarde l'état à chaque pas : la géométrie ne doit pas y être. Un replay et une partie en ligne doivent nommer l'arène. Les travaux réseau sont en sommeil : `sb_net` ne change pas.

## Décision

1. **Données.** Une arène est une donnée constante de `sb_sim`, désignée par un numéro figé, jamais réutilisé, de 0 (arène plate) à 14. Un numéro inconnu est refusé. Une énumération par jeu : `SabreArenaId`, `LastStandArenaId`. Une arène s'écrit sur une seule ligne (numéro et données), d'où viennent l'énumération et la liste complète `ALL` : on ne peut pas en oublier une dans `ALL`, que lisent les menus et le tirage.
2. **Sabre.** Les quatre côtés, dont les murs bougent pendant la partie, plus des solides intérieurs fixes, et les deux x de départ.
3. **Last Stand.** Pour chaque palier (0 à 5), la liste des sols, la plateforme principale en premier à tous les paliers, et le nombre des premiers sols sur lesquels on part. Chaque sol garde son rang d'un palier à l'autre : un sol ne disparaît que par la fin de la liste (la vue d'un étage le retrouve par son rang). Les deux sols qui vont le plus loin à gauche et à droite portent les bouts au-dessus du vide, les seuls où l'on s'accroche.
4. **Replays.** L'arène va dans les options. L'arène plate écrit toujours des options vides : son replay garde ses octets, numéro de version mis à part. Une arène nouvelle écrit exactement 1 octet, son numéro. Au décodage : 0 octet = plate ; 1 octet inconnu = refus ; 1 octet valant 0 = refus (une seule écriture par arène) ; autre longueur = refus. Le numéro du jeu de l'en-tête ne change pas.
5. **En ligne.** L'octet du jeu de `MatchCard` porte `jeu + 16 × arène` ; seule la fonction qui fabrique la carte (`match_card`, dans `sb_godot`) y ajoute l'arène, lue dans l'en-tête de la partie ; son inverse est à côté, et seuls les textes de refus la lisent. Le bac à sable et le Parkour y écrivent 0. `sb_net` compare cet octet sans l'interpréter et ne change pas. 15 est réservé à « Au hasard », qui n'est pas proposé en ligne au début (il viendra quand la revanche changera le tirage) ; il reste proposé en local.

## Fait et prévu

- Fait (tâche 1) : les points 1 à 3, avec les données des Corniches et du Toit suspendu.
- Fait (tâche 2) : les jeux lisent l'arène, et le point 4. `SIM_VERSION` 12 ; les sommes des arènes plates ne changent pas.
- Fait (tâche 4) : le point 5, dans `sb_godot`. Avant de poser sa carte, une session jette ce qui attend sur son socket (`discard_waiting`) : une vieille carte gardée par Steam ferait refuser la relance. Une vraie partie par Steam sur une arène nouvelle reste à jouer.
- Fait (tâches 5 à 7, hors de la version 0.1.3) : Le Dojo, Le Puits et Les Gradins, dans les règles et les replays. Les Marches (tâche 8) : en cours. `SIM_VERSION` 13, une fois pour les quatre ; les sommes des arènes d'avant ne changent pas. Leur dessin et leurs menus viennent dans un autre lot.

## Alternatives écartées

- Géométrie dans l'état : alourdit chaque sauvegarde du rollback.
- Arènes en fichiers, comme les parcours (ADR 0022) : quelques rectangles ne demandent ni format ni empreinte.
- Un champ de plus dans `MatchCard` : change le fil et le protocole.

## Conséquences

- Changer la géométrie d'une arène jouée est un changement de règle : `SIM_VERSION` monte.
- Ajouter une arène monte aussi `SIM_VERSION`, comme un changement de géométrie : sinon deux versions de même numéro n'ont pas la même liste d'arènes, et un replay ou une partie en ligne serait refusé pour une mauvaise raison. Une fois une version publiée, toute retouche de règle prend un nouveau numéro.
- 15 arènes au plus par jeu, et 16 numéros de jeu au plus sur l'octet de la carte.
- Une arène de Sabre plus étroite pointe sur un autre cadre (Le Puits, 832 px), sans nouvel `ArenaId` ; la course des murs se lit dans l'arène.
