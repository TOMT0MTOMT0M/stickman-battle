# Rapport de la nuit du 17 au 18 décembre 2026

Les sept tâches de la liste sont fusionnées dans `main` : 5, 6, 7a, 7b, 9, 11 et 12 de la spec 001. Le jeu se joue au clavier et à la manette. Il reste la tâche 13, la séance de ressenti avec Hugo.

`main` passe tous les tests après la dernière fusion : 98 tests de `sb_godot`, 195 de `sb_sim`, les six scripts Godot, sous Windows et Linux en CI.

## Lancer le jeu

```
cd T:\stick
cargo build
& $env:GODOT4_BIN --path godot
```

| Action | Clavier | Manette |
|---|---|---|
| Courir | Q et D | Stick gauche |
| Haut et bas | Z et S | Stick gauche |
| Sauter | Espace | A |
| Dash | Maj ou clic droit | B ou gâchette droite |
| Afficher la boîte | F1 | |
| Arène ou piste | F2 | |

## Quoi tester en premier

1. **Le saut.** Hauteur (200 px), réponse à l'appui, saut tapé contre saut maintenu (gravité réduite au sommet quand le bouton reste tenu). Puis le coyote time en quittant un rebord, et le buffer en appuyant juste avant d'atterrir.
2. **Le double saut.** Il doit se lire comme une boule, genoux contre la poitrine.
3. **Le dash.** Les 8 directions, la recharge sous le stickman, le dash-saut. Le dessin du dash est presque debout : c'est le point visuel le plus faible.
4. **Le bunnyhop sur la piste (F2).** 864 px/s en 7 sauts sans tenir Bas. Puis en tenant Bas : 4 sauts suffisent, voir « À trancher » plus bas.
5. **La glissade sous la dalle basse.** Bas en courant. Sous la dalle, un dash est refusé : le trait passe au gris et un son court part. Ce son n'a jamais été écouté.
6. **Les murs.** Glissade murale en poussant vers le mur, saut mural, montée entre les deux murs proches à gauche.
7. **Le plafond.** Saut maintenu sous le plafond du milieu : accroche d'une seconde.
8. **La manette.** Aucun essai n'a été fait avec une vraie manette, ni avec un vrai clavier : tous les appuis des tests sont simulés.

## PR fusionnées

Chaque PR a été relue par le `reviewer`, corrigée, puis fusionnée avec la CI verte sous Windows et Linux.

| PR | Tâche | Ce qu'elle apporte | Trouvé à la relecture |
|---|---|---|---|
| 12 | 5 | Course, saut, double saut, coyote time, buffer, gravité au sommet | Trois tests qui ne prouvaient rien |
| 13 | 6 | Dash, dash-saut, bunnyhop | Un dash vers le haut donnait un saut de plus après un rebord |
| 14 | 7a | Glissade au sol, passage bas, dash refusé | Trois phrases fausses dans les docs |
| 15 | 7b | Glissade murale, saut mural, accroche au plafond | Saut mural bloqué sans direction contre un obstacle court ; saut pendant un dash contre un mur qui écrasait la vitesse du dash |
| 16 | 9 | Squelette, onze poses, étirement, trait de recharge | Double saut dessiné accroupi au lieu d'en boule ; sens du dessin non testé |
| 17 | 11 | Vrais contrôles, boucle à 60 pas, arrêt sur panique, dash refusé, mesures | Écran d'erreur sans message dans deux cas rares |
| 18 | 12 | Format compact des entrées, test long, replay de référence | Pas de somme figée à 8 joueurs |

## PR ouvertes

Aucune. Aucune tâche n'a échoué.

## Décisions prises

85 décisions provisoires, toutes dans `docs/decisions-nuit.md`, avec l'endroit où les changer et l'alternative. Elles sont marquées (H) dans le code, en constantes nommées quand c'est possible. Celles qui changent le plus le jeu :

- **Sortie par le haut** : inchangée (retour au départ), réglable par `TOP_EXIT_RESPAWNS` dans `crates/sb_sim/src/arena.rs`.
- **Dash vers le haut** : il ferme le coyote time, comme un saut.
- **Saut pendant un dash contre un mur** : toujours un dash-saut, jamais un saut mural.
- **Bunnyhop sous 540 px/s** : les 8 % portent sur la vitesse du moment, pas sur celle de l'atterrissage.
- **Pose du saut mural** : elle dure jusqu'au sommet.
- **Contrôles** : seul le joueur 1 reçoit les entrées. Après une panique, il faut relancer le jeu.

## À trancher avec Hugo

Ces effets suivent la lettre de la spec, mais ils peuvent surprendre.

- **Bas tenu en bunnyhop.** Chaque saut part en saut de glissade, à + 15 % au lieu de + 8 %. On atteint 864 px/s en 4 sauts au lieu de 7, et la fenêtre de 5 images du bunnyhop perd son intérêt.
- **Accroche sans fin dans un coin.** Un mur touché recharge l'accroche. Sous un plafond qui touche un mur, on reste accroché sans limite. Aucun coin de ce type dans les arènes de test.
- **Montée d'un mur seul.** Par sauts muraux répétés, on gagne environ 155 px par cycle.
- **Flanc du sol au bord du vide.** Il compte comme un mur : il permet un saut mural qui sauve d'une chute.
- **Dessin des poses.** Le dash est presque debout, car la boîte de 28 px empêche de coucher le corps. Le dash vers le haut ressemble à l'arrêt bras levés. La glissade murale peut se lire comme « grimper ». Le trait de recharge cyan se voit mal sur le sol clair.

## Mesures

Faites à la tâche 11, sur ce PC : fenêtre de 1920 × 1080, VSync coupé, extension en build debug.

| Critère | Mesuré | Attendu |
|---|---|---|
| 39, images par seconde | 1 649 | 240 au moins |
| 42, latence maximale entre l'appui et l'image | 16,9 ms | 17,3 ms au plus (un pas plus une image) |

Les appuis sont simulés par Godot, pas ceux d'un vrai clavier ni d'une vraie manette. Sans VSync, la mesure de latence confirme surtout que la boucle tourne à 60 pas par seconde. Rien n'est mesuré avec VSync.

Pour relancer : `& $env:GODOT4_BIN --path godot res://tools/measure.tscn`

## Pas vérifié

- Aucun essai avec un vrai clavier, une vraie manette, un vrai débranchement ou une vraie perte de focus.
- Le son du dash refusé n'a pas été écouté.
- Les poses n'ont été jugées que sur des captures, par moi et par le `reviewer`.
- Aucune PR n'a eu de seconde relecture après ses corrections. J'ai relancé tous les tests moi-même à chaque fois.

## Pour la tâche 13

Changer une valeur du mouvement casse le replay de référence, c'est voulu. Après un réglage :

1. Monter `SIM_VERSION` dans `crates/sb_sim/src/lib.rs`.
2. Réenregistrer le replay : `$env:SB_SIM_RECORD_REPLAY=1; cargo test -p sb_sim --test reference_replay`
3. Recopier dans `crates/sb_sim/tests/determinism.rs` les sommes à 8 joueurs que le message d'échec affiche.

Les valeurs validées doivent aussi être reportées par Hugo dans les fiches du prototype.

## Ménage possible

Douze worktrees d'agents restent dans `.claude/worktrees/`, environ 1,4 Go chacun. Leurs branches sont toutes fusionnées. Je ne les ai pas supprimés. Les captures de la nuit sont dans `.claude/worktrees/_nuit/` (planche des poses : `task9/page100000002.png`).
