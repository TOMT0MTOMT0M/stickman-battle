# Décisions et questions de la journée du 18 décembre 2026

Tom a demandé un travail en autonomie sur le jalon 2 (spec 002). Aucune question de game design n'est tranchée ici : elles sont notées pour Hugo et Tom. Les choix techniques provisoires sont marqués (H) dans le code et listés avec l'endroit où les changer.

## Questions de game design, non tranchées

| Question | Ce que fait le code en attendant | Quand trancher |
|---|---|---|
| Que devient le stickman d'un joueur déconnecté : immobile, retiré, piloté ? | Il reçoit l'entrée vide (rien n'est touché), comme le prévoit GGRS | Jalon 3 |

## Choix techniques provisoires

| Choix | Où le changer | Alternative |
|---|---|---|
| ADR 0007 (branchement de GGRS) et ADR 0008 (format des replays) écrits sans Tom, statut « Proposé » | `docs/adr/` | Tom les corrige ; le code suit |
| Limite de 2 ms pour 1 chargement, 8 sauvegardes et 9 pas à 8 joueurs | Critère 13 de la spec 002, constante du test de coût dans `crates/sb_net/tests/` | Une limite plus serrée une fois la mesure connue sur plusieurs machines |
| Touches F5 (enregistrer) et F6 (rejouer), outils de développement | Spec 002, critères 22 et 23 | Un menu, au jalon 6 |
| Plafond de 5 184 000 pas (24 h de jeu) à la relecture d'un replay : un fichier court peut annoncer des milliards de pas. L'enregistreur, lui, n'a pas de plafond | `MAX_PLAYBACK_STEPS`, `crates/sb_replay/src/playback.rs` | Pas de plafond, ou un plafond par jeu |
