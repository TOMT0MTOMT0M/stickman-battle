# Sabre : le perdant du match

> Affichage seulement (`crates/sb_godot/src/sabre_display/defeat.rs`). Choix provisoires (P), à juger sur images.

À la fin du **match**, le perdant lâche son épée et tombe à genoux : assis sur les talons, buste affaissé, tête basse, mains sur les cuisses. L'épée reste à plat devant lui. Le gagnant garde sa pose, debout, l'épée levée. Une manche perdue ne montre rien de plus qu'avant.

| Moment | Durée | Ce qui se lit |
| --- | --- | --- |
| Attente | 8 pas après la fin du match | Le recul de la dernière touche finit. 8 pas, c'est la fenêtre de prédiction : en ligne, le résultat est déjà confirmé, donc la pose ne peut pas clignoter (ADR 0011) |
| Retour au sol | selon la hauteur, 0 s'il est au sol | Un perdant battu en l'air retombe d'abord, à l'écran seulement |
| Chute | souple 18 pas, sec 12, lourd 22 | L'épée tombe en 10 pas ; les genoux cèdent, puis le buste et la tête s'affaissent |

- **Boîte** : la pose et la chute tiennent dans la boîte stricte du corps (ADR 0019), plus 6 px pour les bras. La tête finit aux deux tiers de la hauteur d'un stickman debout : c'est ce qui se lit en miniature.
- **Pourquoi pas le « désarmé » de la spec 011 (critère 19)** : il finit debout, mains basses, à la même hauteur que le gagnant. En miniature, on ne sait pas qui a perdu.
- **Pas une élimination** : ni sang, ni éclats, ni disparition. Aucune couleur nouvelle.
