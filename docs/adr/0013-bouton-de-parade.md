# 0013 — Quatrième bouton des entrées : la parade

- Statut : Proposé (écrit le 18 décembre 2026, à valider par Tom)
- Date : 2026-12-18
- Décideurs : Tom (tech lead), Hugo (game design : la parade sur sa propre commande)

## Contexte

Au premier duel (spec 005, retour 4), on ne pouvait pas parer en se déplaçant : au Sabre, Défense sans direction horizontale ouvre la parade, avec une direction c'est un dash. Tom et Hugo veulent la parade sur sa propre commande (clic droit, B à la manette), possible en mouvement. `StepInput` (ADR 0006, section 2) n'a que trois boutons : saut, action, défense. Ses bits passent partout : réseau (`NetInput`, ADR 0007), replays (ADR 0008), replay de référence en texte. Le format doit être fixé avant les tâches 3 et 6 de la spec 005, qui le lisent.

## Décision

`StepInput` gagne un quatrième `Button`, `parry`, après `defense`. Au format compact, il prend les deux bits libres suivants, avec la même convention que les autres boutons :

| Bits | Champ |
|---|---|
| 0-1 | horizontal (0 rien, 1 gauche, 2 droite) |
| 2-3 | vertical (0 rien, 1 haut, 2 bas) |
| 4-5 | `jump` : 4 `pressed`, 5 `held` |
| 6-7 | `action` |
| 8-9 | `defense` |
| **10-11** | **`parry` : 10 `pressed`, 11 `held`** |
| 12-15 | toujours 0 ; `from_bits` rend `None` si l'un est à 1 |

Le prédicteur de `sb_net` (ADR 0007, point 2) remet à 0 les quatre bits `pressed` (4, 6, 8 et 10). Le nombre d'entrées valides passe de 576 à 2 304. Cette tâche ne fait que le format : aucune règle ne lit encore `parry` (le kit et le Sabre l'ignorent), et le pont le donne toujours relâché.

Cet ADR complète la section 2 de l'ADR 0006 et le point 2 de l'ADR 0007, sans en changer le reste.

## Alternatives écartées

- **Garder Défense et changer la combinaison** (parade sur Défense + bas, ou Défense tenue sans relâcher) : on perd un bouton de plus à transporter. Écartée : la parade dépendrait encore de la direction, ce que le playtest refuse (« pas une question de direction »), et le kit lit déjà chaque appui sur Défense comme un dash, quelle que soit la direction.
- **Double appui sur Défense** : même raison, plus une attente pour distinguer un appui d'un double appui, donc de la latence sur le dash et sur une parade qui se joue au pas près.
- **Un bouton générique « secondaire » interprété par chaque jeu** : on perd un nom propre à chaque mini-jeu. Écartée pour l'instant : les autres jeux ne sont pas écrits ; on renommera si un deuxième jeu en a l'usage.

## Conséquences

**Ce qui reste compatible.** Une entrée écrite avant ce changement a ses bits 10 et 11 à 0 : elle se relit « parade jamais pressée ni tenue », et se réécrit à l'identique. Les 576 anciennes valeurs valides le restent toutes (test `every_old_input_reads_with_the_parry_released`). Les fichiers figés se relisent sans modification : replay de référence du bac à sable (texte), replays figés de `sb_replay` (bac à sable et `sabre.sbr`). Comme aucune règle ne lit la parade, toutes les sommes figées restent identiques (`FROZEN_LONG_RUN`, `FROZEN_SABRE_RUN`, replay de référence), et une même partie jouée avec ou sans parade donne les mêmes sommes à chaque pas, au bac à sable comme au Sabre (`crates/sb_sim/tests/parry_button.rs`). La disposition des octets ne change pas : toujours un `u16` par joueur et par pas, 2 octets dans `bincode` pour GGRS.

**Ce qui change.** `UNUSED_BITS` passe de `0xfc00` à `0xf000` : les bits 10 et 11, refusés jusqu'ici, sont acceptés. Un ancien programme qui lit une entrée avec la parade la refuse : un replay est refusé comme une entrée invalide ; une entrée réseau devient l'entrée vide tout entière (ADR 0007 : directions et autres boutons de ce pas sont perdus aussi), l'état diverge, la comparaison des sommes le détecte et la partie s'arrête sur une désynchronisation. `size_of::<StepInput>()` passe de 8 à 10 octets ; les entrées ne font pas partie de l'état, le plafond de 4 Ko n'est pas touché.

**`SIM_VERSION` : ne bouge pas pour cette tâche.** L'ADR 0002 la monte « à chaque changement qui modifie une somme pour les mêmes entrées ». Ici aucune somme ne change, pour aucune entrée qui existait avant, et les nouvelles entrées donnent les mêmes sommes que sans parade. Elle passe à 3 à la première tâche de la spec 005 qui change une règle du Sabre (tâche 3, où le Sabre lit la parade ; critère 19).

**Version du format des replays : ne bouge pas.** L'ADR 0008 demande de la monter quand le format change, « ou de le dire dans un ADR ». La structure des octets est la même et tout ancien fichier se relit à l'identique ; seul l'ensemble des valeurs acceptées s'élargit. On le dit donc ici et la version reste 1. Le refus d'un fichier récent par un programme ancien vient de toute façon de `SIM_VERSION` dès la tâche 3, avant même la lecture des entrées.

**Risque accepté.** Le réseau n'a pas de poignée de main de version : un build d'avant cette tâche face à un build de la tâche 6 ou d'après (qui lit la touche) se désynchroniserait à la première parade ; un build des tâches 2 à 5 accepte déjà ces bits. C'est déjà le cas pour toute règle qui change ; les deux joueurs doivent avoir le même build. Entre cette tâche et la tâche 6, personne n'envoie de parade.

**Contrainte pour les règles.** Le prédicteur ne prédit jamais un appui (`pressed` remis à 0) mais garde `held`. Une règle ne doit donc ouvrir la parade que sur `parry.pressed`, jamais sur `parry.held` seul : sinon un `held` prédit inventerait des parades.
