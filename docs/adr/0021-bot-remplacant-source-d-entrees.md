# 0021 — Le bot remplaçant est une source d'entrées, et GGRS n'apprend pas le départ

- Statut : Proposé
- Date : 2026-12-21
- Décideurs : Tom (tech lead) ; Hugo pour les règles du bot (spec 013)

## Contexte

Hugo a décidé qu'en groupe un bot reprend tout de suite le stickman d'un joueur parti (réponses 22 et 24 du 20/12). Toutes les machines doivent faire commencer le bot au même pas, sinon elles divergent.

GGRS 0.13.0 ne le garantit pas. Chaque machine coupe le joueur à la dernière image qu'elle a reçue, puis GGRS ramène tout le monde au minimum. Quand les machines n'ont pas reçu autant de pas, celles qui en ont au moins 2 de plus que la moins servie paniquent (`docs/specs/006-experience-deconnexion.md`). Il n'y a pas de serveur pour trancher.

Cette décision vient d'une lecture du code, pas d'une exécution. Elle ne peut passer à « Accepté » qu'après la tâche 1 de la spec 013, qui doit prouver le point 3.

## Décision

1. **Le bot est une fonction pure de l'état**, dans `sb_sim` : `MiniGame::bot_input(slot)`. `sb_net` l'appelle juste avant `advance` et donne le résultat au jeu comme une entrée ordinaire. Le contrat gagne aussi `is_active(slot)`. Les deux ont une valeur par défaut. Le jeu ne sait pas quels emplacements sont des bots.
2. **Les survivants s'accordent sur l'image de reprise** par un canal de groupe à eux, hors de GGRS : la dernière image du joueur parti reçue par **au moins un** survivant (le maximum), plus une. Ils s'échangent les entrées manquantes.
3. **GGRS n'apprend jamais le départ.** L'enveloppe du socket lui fournit les entrées manquantes, puis un marqueur constant à la place du joueur parti. `apply_requests` traduit ce marqueur en `bot_input`. Ni `disconnect_player` ni les délais de déconnexion de GGRS ne servent dans une partie à bot.

Le duel garde son comportement (ADR 0010).

## Alternatives écartées

- **Bot dans l'état et dans `advance`.** On perd un bot avec mémoire et un replay qui montre la reprise. Il coûterait un champ d'état, une information réseau dans la simulation, une montée de `SIM_VERSION`, et des replays cassés à chaque réglage du bot.
- **Bot joué par une seule machine.** On perd la tolérance à deux versions différentes du bot. Il faudrait élire cette machine et gérer son propre départ.
- **Copie corrigée de GGRS** (option 1 de l'ADR 0016). On perd un traitement sans message fabriqué. C'est une dépendance à maintenir, et l'accord sur l'image reste à écrire. **Repli si la tâche 1 échoue.**
- **Hôte qui décide** (plan B de l'ADR 0016). On perd une règle plus simple à raisonner. Tout le réseau change, et le départ de l'hôte devient le cas difficile.
- **Garder le minimum de GGRS.** Il oblige à revenir sur des pas confirmés : c'est la panique actuelle.

## Conséquences

- `SIM_VERSION`, les fichiers figés, le format des replays et la taille de l'état ne changent pas. Un replay garde les entrées jouées par le bot et reste juste après un réglage du bot.
- Le canal de groupe pourra porter le vote de pause.
- Un joueur éliminé peut cesser d'être attendu sans aucun accord, grâce à `is_active`.
- `sb_net` ne lit plus seulement la forme privée des messages de GGRS 0.13.0, il en fabrique. Toute montée de GGRS doit repasser l'expérience de la tâche 1.
- Deux versions du jeu dont le bot diffère se désynchronisent dès qu'un bot joue. La détection arrête la partie ; il faudra exiger la même version à l'entrée du lobby.
- Un groupe coupé en deux moitiés donne deux parties et deux résultats. Accepté dans le prototype, à revoir avant un classement en ligne.
- Un joueur remplacé ne peut pas revenir : il faudrait un format d'octets de l'état, absent (ADR 0007).
