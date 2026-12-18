# Décisions prises pendant la nuit du 17 au 18 décembre 2026

Tom a demandé un travail en autonomie. Quand une tâche demandait une décision de game design, l'option la plus simple et la plus facile à changer a été prise. Chaque décision est provisoire, marquée (H) dans le code, et attend la validation de Tom ou de Hugo.

## Tâche 4 : arènes et collisions

Ces décisions datent d'avant la nuit, elles sont reprises ici pour avoir une seule liste.

| Décision | Où la changer | Alternative |
|---|---|---|
| Géométrie de l'arène de test et de la piste, épaisseur de 16 px | Constantes de `crates/sb_sim/src/arena.rs` | Toute autre disposition qui garde les sept éléments du critère 31 |
| Limites de mort égales au cadre : sortir par le haut ou les côtés renvoie au départ | `bounds` de chaque arène, `arena.rs` | Ne mourir que par le bas, avec des limites plus larges en haut et sur les côtés |
| Piste sans mur aux bouts : on sort des limites par le côté | Solides de la piste, `arena.rs` | Un mur à chaque bout |
| Correction de coin refusée si le décalage est bloqué ou si la tête bute au niveau du coin | `corner_shift`, `collision.rs` | Autoriser le décalage dès que la place finale est libre |

## Tâche 5 : course et sauts

| Décision | Où la changer | Alternative |
|---|---|---|
| La pose `Land` dure 6 pas, puis `Idle` | `LAND_POSE_STEPS`, `crates/sb_sim/src/movement.rs` | 4 ou 5 pas, le bas de la fourchette du guide de style |
| `Run` ou `Idle` suit la direction tenue, pas la vitesse : `Idle` s'affiche dès qu'on lâche, même en freinant | Choix de la pose, `movement.rs` | Suivre la vitesse : `Run` tant que le stickman bouge |
| Pour le buffer, une vitesse verticale de 0 n'est pas une descente : l'appui donne un double saut | Condition `vel.y > 0`, `movement.rs` | Compter 0 comme une descente |
| Au pas d'un saut depuis le sol, l'accélération horizontale est encore celle du sol | Calcul de la vitesse horizontale, `movement.rs` | Passer à l'accélération de l'air dès ce pas |
| Un double saut gardé par le buffer part s'il est disponible à la fin de la fenêtre, même s'il ne l'était pas à l'appui | Phase des sauts, `movement.rs` | Retenir sa disponibilité au moment de l'appui, avec un champ d'état en plus |
| Un nouvel appui pendant la fenêtre du buffer la relance | Phase des sauts, `movement.rs` | Ignorer l'appui tant qu'un saut attend |
| Tête contre un plafond : la gravité réduite au sommet démarre, comme le dit la lettre du critère 8 | Phase de gravité, `movement.rs` | Ne la démarrer qu'après un vrai sommet |

## Tâche 6 : dash, dash-saut, bunnyhop

| Décision | Où la changer | Alternative |
|---|---|---|
| Sortie par le haut des limites : retour au départ, comme avant (demande de Tom) | `TOP_EXIT_RESPAWNS`, `crates/sb_sim/src/arena.rs` | `false` : les limites n'ont plus de haut, on ne meurt que par les côtés et le bas |
| « Part à » se lit comme pour le critère 4 : vitesse de départ avant les accélérations du pas. Au pas d'un saut, l'excès au-dessus de 540 px/s, direction tenue, suit donc la règle de l'air : le bunnyhop part à sa vitesse, le dash-saut au sol à 1 600 px/s (1 580 à la fin du pas) | Condition `ground && jump == Jump::None`, `horizontal_speed`, `movement.rs` | Règle du sol au pas du saut : un bunnyhop à l'image 5 repartirait à 797 px/s, un dash-saut au sol à 1 533 |
| Bunnyhop raté : l'excès retombe au sol à partir du pas de l'image 5 (L + 5), d'où 797 px/s pour un saut à l'image 6 (critère 17). Sans direction, aucun freinage pendant les images 1 à 5 (cas limite) | `GROUND_EXCESS_FROM_IMAGE`, `movement.rs` | Commencer à l'image 6 dans les deux cas : un saut à l'image 6 partirait alors à 864 sans bonus |
| « Pas de freinage pendant la fenêtre de bunnyhop » sans direction ne vaut qu'au-dessus de 540 px/s, comme la ligne du cas limite | Branche `sign == 0`, `horizontal_speed`, `movement.rs` | Aucun freinage dans la fenêtre, quelle que soit la vitesse |
| La pose `Dash` dure les 9 images du dash, l'image 9 comprise, même si sa fin ramène déjà la vitesse à 540 | `choose_pose`, `movement.rs` | Montrer la pose suivante dès l'image 9 |
| Un dash vide le buffer de saut : un saut gardé en mémoire avant le dash ne part pas pendant le dash | `dash`, `movement.rs` | Laisser le buffer courir : il pourrait déclencher un dash-saut à l'atterrissage |
| Composante du dash bloquée par une surface : elle reste nulle jusqu'à la fin du dash, même une fois l'obstacle dépassé (le dash avance avec sa vitesse du moment) | `step`, `movement.rs` (`v1 = v0` pendant le dash) | Recalculer la vitesse depuis `dash_dir` à chaque pas : le stickman repartirait de côté après le haut d'un mur |
| Atterrissage pendant un dash : `landed_at` est noté (la fenêtre de bunnyhop s'ouvre), la pose reste `Dash` | `step` et `choose_pose`, `movement.rs` | Ne pas noter l'atterrissage pendant le dash |
| Un dash horizontal ou vers le bas qui quitte un rebord ouvre le coyote time ; seul le dash vers le haut ne l'ouvre pas (critère 6) | Condition `dash_up`, `movement.rs` | Ne jamais ouvrir le coyote time pendant un dash |
| Un dash vers le haut, diagonales comprises, ferme un coyote time déjà ouvert, comme un saut : il ne donne jamais un saut de plus que le même dash depuis le sol | `dash`, `movement.rs` | Garder la fenêtre ouverte : sol perdu, dash vers le haut, puis saut du sol avec le double saut en réserve |
| Bunnyhop sous 540 px/s : les 8 % portent sur la vitesse du moment, pas sur celle de l'atterrissage. Atterrissage à 300 px/s, direction tenue, saut à l'image 3 : départ à 583 px/s (540 + 8 %) | Phase des sauts, `jumps`, `movement.rs` | Partir de la vitesse d'atterrissage (324 px/s ici), avec un champ d'état en plus pour la retenir |

## Effets à connaître avant les essais

- **Double saut sans fin contre un mur** : toucher un mur recharge le double saut (critère 5), donc on peut grimper en appuyant sans arrêt. Le saut mural de la tâche 7b passera avant le double saut.
- **Flanc du sol au bord du vide** : il compte comme un mur et recharge aussi le double saut.
- **Dash vers le bas au sol** : en attendant le refus de la tâche 7a, le sol bloque le dash. Le stickman reste sur place 9 images, en pose `Dash`, et la recharge est consommée.
- **Sortie par le haut** : on y arrive en grimpant contre un mur (double saut sans fin) ou par un dash vers le haut près du plafond de l'écran.
