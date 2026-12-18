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

## Effets à connaître avant les essais

- **Double saut sans fin contre un mur** : toucher un mur recharge le double saut (critère 5), donc on peut grimper en appuyant sans arrêt. Le saut mural de la tâche 7b passera avant le double saut.
- **Flanc du sol au bord du vide** : il compte comme un mur et recharge aussi le double saut.
