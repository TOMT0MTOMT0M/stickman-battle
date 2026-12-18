# Kit 2 — Givre

Page de démonstration : `kit-2-givre.html` (s'ouvre en `file://`, sans réseau).

## Parti pris

Nuit du triage, −40 °C. À cette température, l'haleine gèle avant de toucher le sol, le givre pousse sur l'acier qui ne bouge plus et casse au premier choc. Les Cryographes de Norilsk-Orbitale (atelier de Dame Agrafena Toll, *Manuel de l'animation calorique*, 2318) ont posé trois principes que ce kit suit à la lettre :

1. **Le corps ne ment pas.** On ne retouche jamais une articulation. À chaque image, le stickman est exactement la pose que la simulation expose (les poses de `skeleton.rs`, et pour le Sabre celles du tableau « Poses de référence » du kit 1). Une transition n'est pas un mouvement inventé : c'est ce que le mouvement réel fait à la matière autour de lui.
2. **Le mouvement se lit dans ce qu'il laisse tomber.** Chaque changement d'état sème quelque chose : une bouffée d'haleine qui gèle en 4 images puis tombe en cristaux, des cristaux semés sur le trajet d'une main, une étoile de verglas sous les pieds, une ligne gravée sur le mur.
3. **Doctrine des signaux muets.** Le givre ne compte rien. Il pousse sur ce qui reste immobile (une aiguille par 20 images, trois au plus) puis s'arrête : un givre qui grandirait sans fin deviendrait une horloge, et une horloge serait une information. Aucun effet ne dure le temps d'une fenêtre de jeu.

Le kit est le plus sage des trois pour le corps (zéro écart) et le plus bavard pour le décor. C'est voulu : il sert à vérifier jusqu'où un habillage peut aller sans toucher une seule articulation.

## Règles communes du kit

- **Repère, images.** Comme le kit 1 : px de simulation, origine au milieu des pieds, y vers le bas ; I1 = pas où l'état d'arrivée apparaît.
- **Corps.** Pose de base à chaque image, sans aucun écart (le filet de boîte n'a jamais à agir : 0 image sur 3 605 dans la démo).
- **Bouffée.** Née à la bouche (centre de la tête + 0,9 rayon vers l'avant, 2 px plus bas). Images 1 à 4 : disque plein gris `#8D99A8`, rayon 2 → 5 px, dérive 0,7 px par image vers l'avant et 0,3 vers le haut. Image 5 : il gèle et devient 4 cristaux (losanges de 1,5 px, `#C9D3DD`) écartés de ±3,5 px, qui tombent (gravité 0,045 px/image², dérive ±0,25 px/image), se posent au sol et disparaissent à 44 images. Facteur d'échelle par transition (0,5 à 1,5).
- **Inspiration.** 4 points d'haleine de 1 px, à 12 px de la bouche sur un arc de 100°, aspirés jusqu'à la bouche en 4 images (durée fixe).
- **Givre de passage.** Pour chaque main, pied ou pointe qui a bougé de plus de 10 px : 5 cristaux de 1,1 px posés sur le trajet (de départ à arrivée), le n-ième commence à tomber n images après I1 ; durée 26 images.
- **Givre posé.** Sur chacun des 9 segments (torse, cuisses, tibias, bras, avant-bras) : une aiguille de 2,2 px, perpendiculaire au segment côté ciel, à 30 %, 55 % et 80 % de sa longueur, pour 20, 40 et 60 images d'immobilité (déplacement des deux bouts < 0,6 px et position du joueur immobile). Trois au plus.
- **Casse.** Quand un segment givré repart, ses aiguilles tombent en cristaux de 1,2 px (30 images).
- **Gaine.** Pendant `Neutral` et pendant l'arrêt sur image du joueur touché : deux traits de 0,7 px parallèles à chaque segment (à 3,4 px de son axe) et un cercle autour de la tête (rayon + 1,4 px), `#B4C2D0`. En `Neutral`, la gaine pousse le long des segments en 6 images puis reste fixe.
- **Traînée au sol.** Trait de 1,6 px `#5E6B7D` sur la ligne du sol.
- **Source de l'état, hasard, arrêt sur image, recouvrement.** Comme le kit 1 : historique des vues par pas réécrit au rollback ; hachage de (pas, emplacement, indice) ; pendant `HitStop` aucun âge d'effet n'avance (les cristaux restent suspendus) ; trait de recharge et barre de vie dessinés par-dessus tout.
- **Interruption.** Il n'y a rien à interrompre sur le corps. Une nouvelle transition fait naître ses propres effets ; ceux déjà nés finissent leur vie, indexés par leur pas de naissance.

## Transitions

Les « articulations » sont celles de la pose exposée, chiffrées pour qu'on voie ce que l'effet accompagne ; le kit n'y ajoute rien.

### Déplacement

| # | Départ → arrivée | Durée | Images clés (articulations) | Courbe | Effets dessinés | Interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| D1 | `Idle` → `Run` | givre de passage 26, casse 30 | I1 : course exacte, hanche (0 ; −36,9) → (−5 ; −34,6), buste 2° → 11°, pieds sur le cycle de 24 pas (±8,5 px, levée 10 px), mains ±13 px. Aucun écart ensuite. | effets : chute en parabole | Cristaux sur le trajet des mains (16 et 11,5 px) et du pied éloigné (10 px) ; les aiguilles de givre des jambes (si l'arrêt durait ≥ 20 images) cassent et tombent. | rien à interrompre ; les cristaux finissent. |
| D2 | `Run` → `Idle` | givre posé dès 20 images | I1 : arrêt exact, hanche (0 ; −36,9), buste 2°, pieds à ±4 px. I21 : 1re aiguille sur chaque segment immobile ; I41 : 2e ; I61 : 3e, puis plus rien. | paliers de 20 images, plafond à 3 | Cristaux du trajet des mains (19 et 16 px). | par `Run` : casse (D1). |
| D3 | `Run` (droite) → `Run` (gauche) | 4 + 44 | I1 : dessin retourné (regard de la simulation), pose de course inchangée. | nuage 4 images puis chute | La bouffée naît **du côté de l'ancien regard** (bouche de l'image d'avant) et y reste : elle gèle en 4 images, tombe en 4 cristaux derrière le joueur. | autre demi-tour : nouvelle bouffée, l'ancienne continue de tomber. |
| D4 | `Run` → `Jump` | 4 + 44 | I1 : étirement maximal, hanche (0 ; −37,4), pieds joints (±0,8), mains (s+1 ; s−31) et (s+4,5 ; s−31) ; I6 : repos du saut, hanche (0 ; −35,2), mains (s+9 ; s−27), (s+16 ; s−24). | étirement linéaire de `skeleton.rs` | Bouffée d'effort (×1) ; cristaux du trajet des mains (50 et 46 px). | par `DoubleJump` : D5, la bouffée continue. |
| D5 | `Jump` → `DoubleJump` | couronne 5 + 25 | I1 : boule, hanche (−6 ; −40), buste 14°, torse ×0,6, cou ×0,5, tête +11°, pieds (−4 ; −38), (−3 ; −36). | ouverture linéaire puis chute | Couronne : 6 cristaux autour de la hanche, rayon 2 px de plus par image pendant 5 images (10 px), puis chute ; bouffée d'effort. | par `Dash` : D9. |
| D6 | `Jump` → `Fall` | 4 + 44 | I1 : chute exacte, buste −5°, mains (s−15 ; s−8) et (s+15 ; s−12), jambes pendantes. | nuage suspendu | Petite bouffée (×0,7) au sommet, qui gèle sur place puis tombe. | par `WallSlide`, `Ceiling` : leurs effets s'ajoutent. |
| D7 | `Fall` → `Land` | étoile 12, bouffée 48 | I1 : accroupi, hanche (−6 ; −22,2), buste 11°, mains vers le sol (s+8 ; s+30) et (s+14 ; s+30), écrasement de 6 images (hauteur ×0,78 à I1). | étoile : pousse en 3, se fend de 3 à 12 | Étoile de verglas : 6 branches aplaties (y × 0,3) de 8 px autour des pieds, chacune coupée en deux moitiés qui s'écartent de 0,5 px par image à partir de I4 ; bouffée ×0,8. | par `Run`/`Jump` : l'étoile finit, l'écrasement reste celui du kit. |
| D8 | `Fall` → `Run` | comme D7 | I1 : course écrasée (`landed_at`, J20). | comme D7 | Étoile de verglas, bouffée ×0,8. | comme D7. |
| D9 | `Run` → `Dash` | 3 bouffées, 34 | I1 : corps tendu, buste 0,2 rad au plus (inclinaison bornée de `skeleton.rs`), mains 29 px derrière l'épaule, jambes serrées. | nuage 4 images puis 3 cristaux | Les 3 bouffées grises du guide : aux pieds, à I1, I4 et I7, chacune gèle en 4 images puis tombe en 3 cristaux (30 images). | par un dash-saut : les bouffées déjà nées finissent, plus de nouvelle. |
| D10 | `Dash` → `Run` | 26 | I1 : course exacte. | chute | Les cristaux des bouffées retombent derrière ; givre de passage des mains (33 px). | rien. |
| D11 | `Dash` → `Fall` | 26 | I1 : chute exacte, bras ouverts. | chute | Idem, les cristaux tombent jusqu'au sol (plus long trajet). | rien. |
| D12 | `Run` → `Slide` | tant que dure la glissade | I1 : boîte 28 × 48, hanche (−6 ; −9), torse ×0,4, tête +11°, pieds devant (4,5 et 6). | linéaire | Sillon : trait de givre sur la ligne du sol du point de départ jusqu'au joueur. Copeaux : un cristal de 1,1 px soulevé au pied avant toutes les 2 images pendant les 30 images à vitesse gardée (vx ±1,4, vy −0,9 px/image), qui retombe derrière (18 images). | par `Jump` : le sillon s'arrête là. |
| D13 | `Slide` → `Run` | sillon 45 + 15 | I1 : course exacte, boîte 28 × 96. | palier puis résorption linéaire | Le sillon reste 45 images puis se résorbe par son début en 15. | par une nouvelle glissade : nouveau sillon. |
| D14 | `Jump`/`Fall` → `WallSlide` | tant que dure la pose | I1 : de côté, main proche contre le mur à (14 ; s−12), autre bras pendant (s−2 ; s+28). | linéaire | Gravure : trait de 1 px sur le mur, du point de contact de la main à sa position courante. Éclats : un cristal de 1,1 px tombe de la main toutes les 4 images. | par `WallJump` : D15. |
| D15 | `WallSlide` → `WallJump` | empreinte 40 | I1 : poussée étirée, hanche (−4 ; −37,2), buste 7°, mains (s+5 ; s−30), jambe tendue vers le mur ; I6 : (−6,5 ; −34,7), buste 13°. | étirement du kit | Empreinte : deux traits de 6 px sur le mur à 8–14 et 18–24 px au-dessus des pieds (40 images) ; 4 cristaux qui partent du mur ; bouffée d'effort. | par un second saut mural : nouvelle empreinte. |
| D16 | `Jump` → `Ceiling` | stalactites 6 | I1 : mains à y = −96, hanche (−1,5 ; −30,5), jambes repliées en arrière ; main sur main (±5 px, cycle de 40 pas). | croissance linéaire 6 images puis fixe | Deux stalactites (triangles de 3,2 × 6 px) sous les points de prise, qui poussent en 6 images puis **ne grandissent plus** (l'accroche dure 60 images au plus : rien ne la compte). | par `Fall` : D17. |
| D17 | `Ceiling` → `Fall` | 40 | I1 : chute exacte, bras ouverts. | chute en parabole (0,06 px/image²) | Les deux stalactites des dernières prises se détachent et tombent. | par `DoubleJump` : D5. |

### Combat (Duel au sabre)

| # | Départ → arrivée | Durée | Images clés (articulations) | Courbe | Effets dessinés | Interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| C1 | GH → GL | 24 | I1 : GL exacte (kit 1, tableau) : hanche (−6 ; −22,2), buste 11°, lame à 43° devant les tibias, pointe (43,8 ; −6,3). | chute | Le givre du bras armé et des jambes casse ; 2 cristaux tombent de la garde de la lame ; cristaux sur le trajet des mains (65 px). | rien. |
| C2 | GL → GH | 24 | I1 : GH exacte : mains à y ≈ −99, lame horizontale (1°) au-dessus de la tête, pointe (49,4 ; −98,3). | chute | Idem. | rien. |
| C3 | GH → PH | inspiration 4 | I1 : PH exacte : main armée (−12,1 ; −84,6) derrière la tête, lame à 140° derrière l'épaule, main libre tendue (13,9 ; −68,6), buste −3°. | aspiration linéaire 4 images | Inspiration (4 points aspirés en 4 images, jamais 9) ; cristaux du trajet des mains. | par une feinte : C5. |
| C4 | GL → PL | inspiration 4 | I1 : PL exacte : main armée (−13,7 ; −37,4) derrière la hanche, lame à 163°, buste 7°. | idem | Inspiration ; cristaux. | par une feinte : C5. |
| C5 | PH → PL (feinte) | inspiration 4 | I1 (pas du changement de garde) : PL exacte ; la main armée descend de 47 px. | idem | Nouvelle inspiration ; 5 cristaux semés sur les 47 px du trajet de la main : la feinte se voit. | par une autre feinte : idem. |
| C6 | PH → AH | trace 3 + 30 | I1 : AH exacte : main armée (31,1 ; −75), lame horizontale (−2°), pointe (73 ; −76,7), fente (pieds −9 / 6,5), buste 11°. | ligne fixe 3 images puis chute | Bouffée d'effort ; trace gelée : un trait de 0,9 px exactement là où la lame est à I1, qui reste 3 images puis se change en 5 cristaux qui tombent. | par choc, bloc ou parade : leurs effets s'ajoutent. |
| C7 | PL → AL | idem | I1 : AL exacte : balayage, pointe (62,9 ; −18,7) à hauteur de genoux. | idem | Bouffée ; trace gelée à hauteur de genoux. | idem. |
| C8 | AH → RH | 30 | I1 : RH exacte : lame à 57°, pointe (44,4 ; −13,5), buste 13°. | chute | Les 5 cristaux de la trace tombent ; cristaux du trajet de la pointe. | par une touche reçue : C15. |
| C9 | RH → GH | 26 | I1 : GH exacte. | chute | Cristaux du trajet des mains (55 et 52 px). | par une action : son effet. |
| C10 | GH → PA, puis réussite | gaine 3, gerbe 32 | I1 : PA exacte : lame verticale (−90°) devant le corps, pointe (11,2 ; −100,6), buste −5°. Réussite : neutre au pas suivant (GH exacte). | fixe 3 images | Gaine de givre autour de la lame : deux traits à ±1,8 px de la lame, **3 images** (la fenêtre en dure 7 : la gaine ne la mesure pas). À `parried_at` : 8 cristaux jaillissent de la lame (vy −0,7, 32 images). | par PM : C11. |
| C11 | PA → PM | 3 bouffées en 4 images | I1 : PM exacte : buste −8°, lame tombante (72°), main libre jetée en arrière (−16 ; −84,3). | hachée | Trois petites bouffées (×0,5) nées à I1, I2 et I4, toutes avant I5 : elles ne rythment pas les 18 images vulnérables. | par le neutre : C9-like. |
| C12 | AH → DI | 4 + 44, gerbe 34 | I1 : DI exacte : pas en arrière (pieds −9 / 4), buste −10°, main libre en l'air (7,5 ; −96,2), lame basse derrière (126°). | nuage puis chute | Grande bouffée (×1,5) ; 6 cristaux jaillissent de la garde (vy −0,6, écart ±0,7 px/image). | par le neutre après 24 images : rien de spécial. |
| C13 | `blocked_at` | traînée 30 + 15 | Défenseur : GH inchangée ; recul de 120 px fait par la simulation en un pas. | palier puis résorption | Traînée de givre au sol de l'ancienne à la nouvelle place (30 images puis résorbée en 15) ; 5 cristaux sur la lame du défenseur ; petite bouffée. | par un saut mural au pas suivant : D15 s'ajoute. |
| C14 | `clashed_at` | gerbe 36, traînées 45 | Les deux : RH au pas suivant ; reculs de 150 px chacun. | chute | 10 cristaux au milieu des deux pointes (vy −0,8, écart ±1 px/image) ; une traînée de 150 px pour chacun. | rien. |
| C15 | `hit_at` | 1 + arrêt sur image 4 | I1 : pose d'impact IM exacte (kit 1, tableau), flash blanc d'une image. I2 à I5 (`HitStop`) : IM figée. | gel | Bouffée ×1,2 ; pendant l'arrêt sur image, le joueur touché est pris dans une gaine de givre et **tous** les cristaux du jeu restent suspendus (leur âge ne compte pas). | rien (simulation gelée). |
| C16 | `Jump` + GH → DP → DA | inspiration 4, trace 3 + 30 | DP : mains jointes au-dessus de la tête, lame à −74°. DA : mains à hauteur de hanche, lame à 90°, pointe sous les pieds. | comme C3 et C6 | Inspiration à DP ; bouffée et trace gelée verticale à DA. | par l'atterrissage : étoile de verglas (D7) en plus. |

### Autres moments

| # | Départ → arrivée | Durée | Images clés (articulations) | Courbe | Effets dessinés | Interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| A1 | IM (lieu de la touche) → GH (place de départ, `Neutral`) | éclats 34, gaine 6 | I1 : GH exacte à la place de départ. | éclatement puis chute ; gaine linéaire 6 images | La gaine de l'arrêt sur image éclate **là où le joueur a été touché** : un cristal au milieu de chaque segment (9), vy −0,5. À la place de départ, une gaine neuve pousse en 6 images et reste fixe pendant le neutre (24 images, inputs ignorés : la gaine dit « figé », ce qui est vrai). | rien. |
| A2 | `Neutral` → `Fighting` | 4 + 44, éclats 30 | Aucune pose ne change. | éclatement | Dégel : la gaine éclate (9 cristaux par joueur) et chaque joueur souffle une bouffée à I1. | par une première action au même pas : ses effets s'ajoutent. |
| A3 | touche finale → `Over` | bouffée toutes les 60 | Pose figée (état final), aucune retouche. | périodique | Une bouffée calme (×0,8) toutes les 60 images à partir de la 20e ; le givre posé gagne les deux corps (3 aiguilles au plus par segment). | — |
| A4 | `Idle` qui dure | bouffée toutes les 75 | Pose `Idle` exacte. | périodique, paliers de givre | Une bouffée (×0,8) à 60, 135, 210… images d'âge ; givre posé à 20, 40, 60 images, puis plus rien ne pousse. | par n'importe quel état : la casse du givre (D1). |

## Non précisé dans les fichiers

- Dessin des poses du Sabre et de la lame : celles du kit 1 (tableau « Poses de référence »).
- Hauteur de la bouche sur la tête : choix de dessin (0,9 rayon vers l'avant, 2 px sous le centre).
- Comportement de l'haleine et du givre dans les autres arènes que le Sabre et le bac à sable : non précisé ; le kit suppose un sol à y = 0 pour poser les cristaux.
- Passage `Run` → `Idle`, vitesse du double saut, pose d'impact de la touche : mêmes hypothèses que le kit 1.

## Preuve : le skill cap ne bouge pas

- **Boîte.** Le kit ne retouche aucune articulation : le dessin du corps est celui de la pose exposée, déjà dans la boîte (contrôle de la démo : 0 image hors boîte sur 3 605, filet jamais utilisé). Les effets ne sont pas le corps.
- **Durées, fenêtres, position.** Le kit ne lit que des vues. Aucun effet ne déplace le joueur ; les traînées et les gaines sont des tracés à côté du corps.
- **Lisible à l'image 1.** Par construction : l'image 1 est la pose exacte d'arrivée, rien ne la retarde ni ne la mélange à la pose de départ. Les effets sont à l'extérieur du corps (bouche, sol, mur, lame) ou fins (aiguilles de 2,2 px, gaine de 0,7 px).
- **Rien de caché.** Les aiguilles et la gaine sont plus fines que le trait du corps (0,7–0,8 px contre 4,3 px) et ne couvrent pas la lame ; le trait de recharge et la barre de vie sont dessinés par-dessus tout. Les cristaux font 1,1 à 1,5 px.
- **Rien d'ajouté.** Doctrine des signaux muets : le givre posé plafonne à 60 images (3 aiguilles) et ne dit rien qu'une pose immobile ne dise déjà ; l'inspiration dure 4 images quelle que soit la préparation (9, ou plus avec feintes) ; la gaine de parade dure 3 images, la fenêtre 7 ; les bouffées de parade ratée naissent toutes avant I5 ; les stalactites cessent de pousser à 6 images, l'accroche peut durer 60. Aucun effet ne commence ni ne finit au moment où une fenêtre se ferme.
- **État exposé seulement.** `pose`, `pose_since`, `landed_at`, `vel`, `facing`, `body_size`, `pos` ; `FighterView` (`guard`, `action`, `action_since`, `attack_level`, `hit_at`, `blocked_at`, `parried_at`, `clashed_at`) ; `MatchView` (`phase`, `phase_since`). L'immobilité d'un segment est calculée à partir des poses de l'historique, donc des vues. Hasard : hachage du numéro de pas.
- **Couleurs.** Gris `#8D99A8`, `#C9D3DD`, `#B4C2D0`, `#AEBBCB`, `#5E6B7D`, lame `#D5DCE4`, flash `#FFFFFF`. Aucun rouge-orangé, aucun jaune. Le gris-bleu froid reste nettement moins saturé que le cyan de J1.

| # | Boîte | Durées / position | Lisible à I1 | Rien caché / ajouté | État seul |
| --- | --- | --- | --- | --- | --- |
| D1–D3 | pose exacte | inchangées | pose exacte | givre ≤ 3 aiguilles, bouffée hors du corps | `pose`, `facing`, historique |
| D4–D8 | pose exacte (étirement et écrasement du kit) | inchangées | pose exacte | bouffées, couronne et étoile hors du corps | `pose_since`, `landed_at` |
| D9–D11 | pose exacte | dash 9, recharge intacts ; bouffées à I1, I4, I7 (rythme fixe du guide) | corps tendu | trait de recharge au-dessus | `pose`, `dash_dir` |
| D12–D13 | boîte de 48 | glissade 30 + freinage intacts | accroupi bas | sillon sur le sol, ne couvre pas le corps | `body_size`, `vel.x` |
| D14–D17 | pose exacte | 8 et 60 images intactes ; stalactites fixes après 6 | main au mur, poussée, suspension | gravure et empreinte sur le mur | `pose`, `facing` |
| C1–C5 | pose exacte | garde instantanée, préparation 9, feinte +6 intactes | gardes et préparations exactes | inspiration de 4 images, aucun compte | `guard`, `action`, `action_since` |
| C6–C9 | pose exacte | 3 + 15 intactes | coup exact | trace gelée de 3 images, grise | `action`, `attack_level` |
| C10–C12 | pose exacte | 7, 18 et 24 intactes | parade, déséquilibre, désarmé exacts | gaine 3 images, bouffées avant I5 | `action`, `parried_at` |
| C13–C14 | pose exacte | 120 et 150 px faits par la simulation | garde et récupération exactes | traînées au sol | `blocked_at`, `clashed_at` |
| C15–C16 | pose exacte | arrêt sur image de 4 intact, effets gelés | impact exact, flash du guide | gaine vraie (le temps est gelé) | `hit_at`, `phase` |
| A1–A4 | pose exacte | neutre 24 intact | garde exacte | gaine vraie (entrées ignorées), bouffées périodiques fixes | `phase`, `phase_since`, `pose_since` |
