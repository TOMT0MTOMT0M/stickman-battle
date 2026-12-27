# Sabre : la fin du match

> Affichage seulement (`crates/sb_godot/src/sabre_display/defeat.rs`). Choix provisoires (P), à juger sur images.

À la fin du **match**, le perdant lâche son épée et tombe à genoux : assis sur les talons, buste affaissé, tête basse, mains sur les cuisses. L'épée reste à plat devant lui. Le gagnant reste debout en garde, l'épée levée, et passe devant le perdant. Une manche perdue ne montre rien de plus qu'avant.

| Moment | Durée | Ce qui se lit |
| --- | --- | --- |
| Attente | 8 pas après la fin du match | Le recul de la dernière touche finit. 8 pas, c'est la fenêtre de prédiction : en ligne, le résultat est déjà confirmé, donc la pose ne peut pas clignoter (ADR 0011) |
| Retour au sol | selon la hauteur, 0 s'il est au sol | Un joueur arrêté en l'air, perdant ou gagnant, retombe à l'écran seulement ; arrêté en pleine course, il se remet debout |
| Chute du perdant | souple 18 pas, sec 12, lourd 22 | Les genoux cèdent, puis le buste et la tête s'affaissent |
| Épée | 10 pas, ou 24 s'il se retourne | Elle tombe devant lui ; s'il se retourne, elle saute par-dessus sa tête, jamais à travers le corps |

- **Côté de la chute** : à moins de 82 px du gagnant (la portée de l'épée posée au sol, plus la demi-boîte du gagnant), du côté opposé à lui ; plus loin, devant lui. À moins de 24 px, le perdant s'écarte aussi, de 12 px au plus, à l'écran seulement. S'il n'y a pas la place d'y poser l'épée avant un mur, il tombe de l'autre côté : l'épée ne finit jamais dans un mur.
- **Boîte** : la pose et la chute tiennent dans la boîte stricte du corps (ADR 0019), plus 6 px pour les bras. La tête finit aux deux tiers de la hauteur d'un stickman debout : c'est ce qui se lit en miniature.
- **Pourquoi pas le « désarmé » de la spec 011 (critère 19)** : il finit debout, mains basses, à la même hauteur que le gagnant. En miniature, on ne sait pas qui a perdu.
- **Pas une élimination** : ni sang, ni éclats, ni disparition. Aucune couleur nouvelle.
- **Limite connue** : si l'adversaire coupe juste après la fin, le jeu se fige (ADR 0011, état final). Le perdant peut alors rester debout, ou à mi-chute.
