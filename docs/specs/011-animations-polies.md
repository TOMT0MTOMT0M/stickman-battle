# 011 — Animations plus polies, d'après les planches Gemini

> **Statut** : écrite le 21 décembre 2026. **Validée par Tom le 21 décembre 2026** (« Oui, spec puis code » ; dessin hors de la boîte pendant le mouvement, ADR 0019), avec les choix provisoires (P) ci-dessous. Branche `feat/011-animations-polies`, posée sur la PR 118 (poses et accents du Sabre) et sur les références Gemini (`feat/animations-gemini-prompts`). Affichage seulement : aucune règle de jeu ne change.

## But

Le joueur voit des animations plus soignées (anticipation, arcs, poses plus franches), reprises des poses retenues sur les planches Gemini (`docs/animations/refs-gemini/selection.md`). Le jeu se joue exactement pareil : mêmes durées, mêmes boîtes, même simulation.

Sources : `docs/animations/refs-gemini/selection.md` (poses à reprendre, image par image) et `planches/` ; `docs/guide-de-style.md` (« Le stickman », « Animations ») ; spec 004 (kits souple, sec et lourd, rôles, `fit_in_box`) ; spec 009 et `docs/fiche-sabre.md` (poses du Sabre validées par Hugo) ; ADR 0003 (boîte et échelle) et ADR 0011 (affichage sûr sous rollback).

## Hors périmètre

- Toute modification de `crates/sb_sim`, `sb_net`, `sb_replay` : pas de nouvelle pose de simulation, pas de nouveau champ de vue, pas de montée de `SIM_VERSION`.
- Une pose montrée **avant** l'action (accroupi avant le saut, armé avant le dash) : la pose change à l'image où la touche est pressée (guide, « Animations »). L'anticipation des planches devient un écrasement ou un étirement **au début** de l'action.
- Ce qui attend Hugo : salto du double saut, validation de l'ADR 0019 (dessin hors de la boîte), garde à mains nues du désarmé (voir les questions).
- La respiration et la garde n'utilisent aucune planche ; la mort en éclats, les fantômes, les menus ne changent pas.
- Nouveaux sons, nouvelles couleurs.

## Critères de réussite

Les poses sont des fonctions pures de la vue et du pas (comme aujourd'hui), dans les trois kits. « Planche N » renvoie à l'image N de la planche nommée.

**Mouvement**

1. **Respiration** (codé) à l'arrêt : la poitrine monte et descend de 1 à 2 px et les bras oscillent un peu, sur un cycle de 2 s environ ; les pieds ne bougent pas. Elle s'efface dès qu'une autre pose commence.
2. **Départ de course** (codé) : les premières images de `Run` prennent la poussée de `idle-run` 1 à 3 (buste très penché, bras lancés), puis le cycle reprend les poses de contact et de pleine foulée (4, 5, 8, 9). Les passages sont interpolés par le kit, sans reprendre 6, 10 et 11. Le cycle boucle sans saut.
3. **Arrêt** (codé) : quand `Idle` suit `Run`, pied planté devant et buste en arrière (`run-stop` 2 et 3), retour vers l'avant au-delà de la verticale, puis pose debout, le tout en 3 à 6 images.
4. **Saut** (codé) : étirement au départ avec les bras en haut (`idle-jump` 3 à 5) ; sommet plus suspendu et détendu que la planche (6 à 8 refaites) ; jambes qui cherchent le sol en descente.
5. **Atterrissage** (codé) : l'écrasement (`fall-land` 6, `idle-jump` 11 : accroupi, buste penché, mains vers le sol) tombe à l'image du contact, puis retour debout avec un petit dépassement, dans les 4 à 6 images du guide.
6. **Double saut** (codé) : boule serrée dès la première image, genoux contre la poitrine, bras autour des genoux (`jump-double` 4 et 5), puis réouverture étirée (9 et 10). (P) Pas de salto complet tant que Hugo n'a pas répondu (question 1).
7. **Dash** (codé) : une seule ligne du talon à la tête, jambes serrées et tendues, bras rabattus le long du corps (`idle-dash` 3 à 7), freinage net à la fin (8). Inclinaison des planches : le dessin peut sortir de la boîte (ADR 0019, Tom, 21/12), dans la limite de la boîte élargie.
8. **Glissade au sol** (codé) : accroupi bas et compact, pied devant (`run-slide` 4 à 8), jambe avant tendue comme sur la planche, dans la boîte élargie (ADR 0019) ; relevé direct en course (9 et 10).
9. **Glissade au mur** (codé) : main plaquée et bras libre ouvert vers le vide (`wall-slide-jump` 1 à 5), mais jambes qui pendent le long du mur, juste fléchies (pas de pieds à plat contre le mur). **Saut mural** : ramassé (6 et 7) au premier instant, puis poussée diagonale bras lancés (8 à 10).
10. **Accroche au plafond** (codé) : pendu bras tendus (la tête n'est plus contre le plafond), main qui avance attrape le plafond plus loin, jambes en balancier avec du retard (`ceiling-hang` 1 à 9) ; lâcher (10).

**Duel au sabre** (lame de 48 px, 58 px pour le plongeant ; garde du jeu inchangée)

11. **Préparation** (codé) : épée tirée loin en arrière, corps armé (`garde-coup` 2 et 3), toujours distincte de la garde.
12. **Coup** (codé) : jambes en fente et buste penché de `garde-coup` 5 à 7, **en gardant le bras validé par Hugo** (main devant l'épaule, plus bas, bras plié). (P) Une traînée claire (#D9DEE8, faible opacité) d'une ou deux images derrière la lame, jamais gris foncé, jamais dans les couleurs réservées. Récupération qui revient proprement en garde (8 à 11).
13. **Parade** (codé) : lame verticale d'un coup (`garde-parade` 2 à 5), plus le léger pas en arrière du guide.
14. **Parade ratée** (codé) : déséquilibre léger vers l'avant, lame qui part vers le bas (`parade-ratee` 5 à 7, en plus doux) ; **pieds immobiles** (série 2 de Hugo, n° 7) ; bras libre à 6 px au plus hors de la boîte.
15. **Étourdi** (codé) : épée arrachée à l'impact (`coup-etourdi` 3), puis déséquilibre figé, lame basse en arrière (4 à 10), avec un recul de tête un peu plus fort à l'impact. Ne ressemble jamais à une préparation.
16. **Choc** (codé) : lame arrêtée net puis corps qui part en arrière (`garde-choc` 2 à 5) pendant la glissade du choc.
17. **Plongeant** (codé) : prise à deux mains au sommet (`saut-plongeant` 4), lame le long de l'avant, pointe sous les pieds, jamais à travers le corps (5 à 9) ; réception accroupie (10) si la vue la donne.
18. **Touché** (codé) : tête en arrière et buste qui recule à l'impact, puis repoussé, jambe levée (`touche` 2 à 4). Le flash blanc et le clignotement restent ceux déjà codés.
19. **Désarmé** (codé, mais non branché : la vue n'a pas d'état « désarmé », seule la fonction de pose et la planche existent) : épée arrachée, bras projeté (`desarme` 3), puis il titube (4 à 7). (P) Ensuite, pose debout sans épée, mains basses ; pas de poings levés (question 3).

**Pour tout**

20. **Boîte (ADR 0019, Tom, 21/12)** : pendant le mouvement, hors Sabre, le dessin reste dans une boîte élargie à 96 px de large (48 px de chaque côté du centre), de la hauteur de la boîte de la pose ; au Sabre, toutes les poses restent dans la boîte du corps, sauf les 6 px des bras. La boîte de collision ne change pas. Aucune couleur nouvelle ; la tête garde sa taille.
21. Les trois kits gardent leur caractère (souple, sec, lourd) sur les nouvelles poses.
22. `git diff` sur `crates/sb_sim`, `crates/sb_net` et `crates/sb_replay` est vide.
23. Captures avant et après de chaque animation dans `docs/animations/captures-jeu/` (outil `capture_kits`), comparables aux planches.

## Cas limites

- **Rollback** : une pose recalculée après un rollback reste correcte, car elle ne dépend que de la vue et du pas (et des mélanges déjà prévus par la spec 004) ; pas de saut de pose plus grand qu'aujourd'hui.
- **Pose très courte** (un saut d'une image, un dash interrompu par un mur) : la pose clé est montrée au moins une image, sans clignotement entre deux poses.
- **Retournement pendant une action** : le miroir s'applique comme aujourd'hui.
- **Arrêt sans course avant** (`Idle` après `Land` ou `Dash`) : pas de pose d'arrêt ; seulement après `Run`.
- **Double saut au sol** (impossible) : rien de nouveau à gérer.
- **Sabre en l'air** : préparation, coup et parade en l'air gardent les jambes du saut (pas de fente en l'air).
- **Kit changé avec F7 en pleine animation** : le mélange en cours finit avec le nouveau kit, sans saut.

## Tests attendus

Dans `crates/sb_godot` (unitaires) :
- chaque nouvelle pose, dans les trois kits, reste dans sa boîte (ADR 0019) : boîte élargie à 96 px de large pour le mouvement hors Sabre ; boîte du corps plus 6 px pour les bras au Sabre, mouvement compris ;
- pureté : même vue et même pas donnent le même squelette, appelé deux fois et après une autre vue ;
- respiration : pieds fixes sur tout le cycle, amplitude de la poitrine ≤ 2 px ;
- parade ratée : position des pieds identique sur ses 18 pas ;
- coup : géométrie du bras validée par Hugo inchangée (main, coude), lame de 48 px ; plongeant à 58 px, pointe sous les pieds, lame qui ne croise pas le torse ;
- arrêt : pose d'arrêt seulement après `Run` ;
- double saut : boule dès la première image (genoux au-dessus des hanches).

Ni la simulation, ni GGRS, ni les replays ne changent : `cargo test -p sb_sim` et `cargo test -p sb_net -p sb_replay` passent sans fichier figé modifié. `bash scripts/ci/godot-smoke.sh` passe.

## Découpage

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 1 | Mouvement : respiration, départ, arrêt, saut, atterrissage, double saut | `godot-dev` | — | 1/2 j | 1 à 6, 20, 21 |
| 2 | Mouvement : dash, glissade au sol, glissade au mur et saut mural, accroche | `godot-dev` | 1 | 1/2 j | 7 à 10, 20, 21 |
| 3 | Sabre : préparation, coup et traînée, parade, parade ratée, étourdi, choc, plongeant, touché, désarmé | `godot-dev` | 2 | 1/2 j | 11 à 21 |
| 4 | Captures avant et après, relecture contre les planches | `godot-dev` puis `reviewer` | 3 | 1/4 j | 22, 23 |

## Questions pour Hugo

1. **Double saut** : la planche ajoute un salto complet après la boule. Le garde-t-on, ou la boule seule ? (P) boule seule.
2. **Dessin hors de la boîte** : Tom a décidé le 21/12 (ADR 0019) que le dessin peut dépasser la boîte pendant le mouvement, hors Sabre, ce qui revient sur ton choix du 17/12 pour le dash. D'accord ? Et pour Last Stand : boîte stricte comme au Sabre (P) ?
3. **Désarmé** : la planche finit sur une garde à poings levés, qui laisse croire qu'on peut se battre sans épée. La garde-t-on ? (P) debout, mains basses.
4. **Traînée du coup** : une traînée claire d'une ou deux images derrière la lame, à garder ? (P) oui, discrète.

## Questions pour Tom

1. Une PR par tâche (empilées sur la PR 118), ou une seule PR pour toute la passe ? Par défaut : une PR pour les tâches 1 et 2 (mouvement), une pour les tâches 3 et 4 (sabre et captures).
</content>
</invoke>
