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
| F5 n'arrête rien : la partie est enregistrée en continu depuis son pas 0, F5 écrit ce qui a été joué jusque-là et l'enregistrement continue (un second F5 donne un fichier plus long). La mémoire de l'enregistrement grandit avec la partie, sans borne | `crates/sb_godot/src/recording.rs`, `game_loop.rs` | Un F5 qui démarre puis arrête : il faudrait recommencer la partie au démarrage |
| Nom des replays : `replay-AAAAMMJJ-HHMMSS.sbr`, heure UTC (une heure de moins qu'à Paris en hiver), puis `_0002`, `_0003` dans la même seconde. Un fichier existant n'est jamais écrasé | `file_name`, `crates/sb_godot/src/recording.rs` | L'heure locale |
| Une partie de plus de 24 h est écrite quand même par F5, avec un avertissement : la relecture et `replay-check` refuseront ce fichier | `Saved::message`, `crates/sb_godot/src/recording.rs` | Refuser d'écrire, ou couper à 24 h |
| F6 rejoue le dernier replay (dernier nom `.sbr` de `user://replays/` dans l'ordre des octets) au rythme du jeu. Sur un écart, la relecture s'arrête sur son image avec un texte (point, pas, sommes) jusqu'à F6 ; à la fin ou sur F6, partie neuve (pas 0, enregistrement neuf) dans l'arène d'avant la relecture. F5 et F2 sont refusés pendant la relecture (message). La partie du joueur est mise de côté, intacte, si la relecture ne démarre pas. Une panique de la simulation pendant une relecture arrête tout, comme en partie (ADR 0002) : il faut relancer le jeu. Le dernier pas d'un replay est joué mais pas affiché : la partie neuve le remplace dans la même image | `crates/sb_godot/src/host.rs`, `replaying.rs`, `godot/main.gd` | Garder l'image finale quelques secondes ; reprendre la partie mise de côté au lieu d'une partie neuve |
