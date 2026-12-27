# Retours de jeu du 25 décembre 2026, au soir

À recopier tel quel dans `docs/playtests/2026-12-25-duel-steam-avec-un-ami.md` par le premier lot qui en découle.

- **Version jouée** : commit `509733c` (règles en version 9), distribuée par le Bébou launcher, version 0.1.1 (dossier Godot + scripts, pas encore le `.exe` autonome).
- **Qui** : Tom et un ami, deux PC, par Steam (application de test 480). Clavier ou manette : non dit.
- **Jeux joués** : non dit avec certitude (voir le retour 3).

## Retours, dans les mots de Tom

1. « J'ai testé avec mon ami le jeu. Tout fonctionne bien. […] Sinon, tout est bien, les réactions sont bien. […] Sinon, tout est nickel. »
2. « Juste, quand on a fini une partie, on peut pas la relancer directement. On est obligé de quitter, de relancer. »
3. « Dans le launcher, pour l'instant, on peut lancer que le last time [Last Stand, sans doute]. […] ce serait bien que dans le launcher, on puisse mettre l'ID Steam et après lancer les jeux qu'on veut. Genre revenir, sauvegarder l'ID Steam, j'en sais rien. »
4. « Juste, la parade est trop compliquée à toucher. Je pense qu'il faut la rallonger un petit peu quand on clique. Elle reste un peu plus longtemps, peut-être le double. Et je sais pas si c'est juste ça le problème ou si c'est qu'elle parade qu'à un certain angle très précis et pas juste tout devant. »

Flou, gardé flou : au retour 3, on ne sait pas si le Sabre ne se lançait pas ou si Tom parle d'autre chose (question posée à Tom).

## Tri (producteur)

| # | Sorte | Où ça va | État |
|---|---|---|---|
| 2 | Menus + raccord en ligne | `dir-ecran` : « Revanche » après un match en ligne (réponse 58 de Hugo ; le local est en cours sur `feat/008-ecran-resultat-local`) | cadrage demandé |
| 3 | Menus | `dir-ecran` : le jeu retient le dernier identifiant Steam saisi (duel et groupe) ; le choix du jeu se fait dans les menus du `.exe` autonome, pas dans le launcher | lot lancé |
| 4 | **Règle** (valeur des fiches : fenêtre de parade de 7 images, Sabre et Last Stand) | pas de code avant la décision de Tom ; (P) à confirmer par Hugo | question posée à Tom |

## Faits relevés dans le code (`9a79b10`)

- Fenêtre de parade : 7 images (0,12 s), au Sabre (`PARRY_STEPS`, spec 003 critère 20) comme au Last Stand (spec 006 critère 15). Parade ratée : 18 images vulnérable et immobile.
- Sabre : la parade a son propre bouton (clic droit, B) depuis la spec 005 et marche en mouvement ; elle pare un coup de n'importe quel niveau, mais pas de dos, ni pendant le repos après un dash. (Corrigé : la règle « sans direction horizontale » de la spec 003 est périmée.) Reculer retourne le joueur : parer en s'éloignant échoue donc toujours. Détail : `.studio/parade-plus-longue.md`.
- Last Stand : il faut regarder vers l'attaquant (critère 16, pas de parade de dos) ; aucun angle plus fin que « du bon côté ».

## Précisions et décisions de Tom (25/12, vers 23 h 45, dictées)

- Parade : « Ouais, on apparaître pas ces 14 images pour l'instant, et aussi fait en sorte que si j'appuie droite ou gauche, la parade elle suive. Comme ça, tu peux parader au dernier moment. » Lecture du producteur, dite à Tom : oui à 14 images dans les deux jeux, pour l'instant ; et la parade se tourne du côté où l'on appuie. Décision de Tom sur une règle, sans Hugo : (P), alternative 9 images (borne du GDD, p. 6). Lot chez `dir-regles`, `SIM_VERSION` 11.
- Retour 3 : « Last-End et Sabre, on pouvait tout lancer. C'est juste que dans le launcher, enfin dans le .exe quand on lançait le jeu là, avec M, il n'y avait que Last-End de dispo. » Donc : dans les menus du jeu (choix M), seul le Last Stand lui a paru disponible en ligne. Lot chez `dir-ecran` : jeux nommés sur l'écran en ligne, identifiant retenu.
