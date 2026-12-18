# Kit 3 — Attelage

Page de démonstration : `kit-3-attelage.html` (s'ouvre en `file://`, sans réseau).

## Parti pris

Au triage de Tchita-Nord, en 2340, les wagons s'accouplent seuls dans le noir : on n'entend que le claquement des attelages, l'un après l'autre, le long du convoi. La Société des attelagistes de Tchita (Pavel Oumarov-Sne, *Le jeu d'attelage comme pensée*, 2337) a tiré de ce bruit une théorie du mouvement :

1. **La locomotive ne recule jamais.** Dans un corps qui change d'état, une partie porte la lecture de l'état d'arrivée. Ici, c'est exactement ce que la colonne « Ce qui doit se lire » du guide de style nomme pour cet état (la lame pour une garde, les jambes pour un atterrissage, les bras ouverts pour une chute, tout le corps pour un désarmement). Elle est en place à l'image 1, entière, puis ses tampons se compriment d'un rien (106 % à l'image 2).
2. **Un wagon par image.** Les autres segments sont des wagons, attelés avec du jeu. Chacun reste sur sa voie de départ jusqu'à son rang, puis arrive à 80 %, se comprime à 108 % (théorème des tampons d'Oumarov-Sne : « un attelage qui ne cogne pas n'a rien tiré ») et se pose à 98 % puis 100 %.
3. **La chaîne se voit.** Pendant qu'un wagon attend, trois maillons le relient à la locomotive ; quand il arrive, ses deux plaques de tampon s'allument deux images.

Groupes du convoi : jambes (les deux pieds), hanche (position et raccourci du torse), buste (inclinaison), tête (inclinaison et raccourci du cou), bras proche (main et lame), bras éloigné.

## Règles communes du kit

- **Repère, images.** Comme le kit 1 ; I1 = pas où l'état d'arrivée apparaît. Poses d'arrivée : `skeleton.rs` pour le mouvement, tableau « Poses de référence » du kit 1 pour le Sabre.
- **Courbe d'attelage.** Locomotive (rang 0) : I1 100 %, I2 106 %, I3 et après 100 %. Wagon de rang r : 0 % (pose de départ) de I1 à Ir, puis 80 % à I(r+1), 108 % à I(r+2), 98 % à I(r+3), 100 % ensuite. Le pourcentage est la part du trajet du groupe, de sa position dessinée à l'image d'avant la transition jusqu'à sa position dans la pose d'arrivée de l'image courante (le cycle de course continue).
- **Rangs.** Tableau ci-dessous, colonne « convoi » : L = locomotive, 1, 2, 3 = rangs.
- **Chaîne.** Tant qu'un wagon attend : trois maillons (disques de 0,8 px `#5F6B80`) régulièrement espacés entre le joint de la locomotive et celui du wagon.
- **Tampons.** Aux images I(r+1) et I(r+2) d'un wagon qui a bougé d'au moins 2 px (ou d'un buste, d'une tête) : deux plaques de 4,8 px (`#8E9BB0`, 1 px), perpendiculaires à son mouvement, à 2,5 ± 1,6 px devant le joint.
- **Wagons du décor.** Rectangles pleins de 6 × 3,2 px `#4C5870`, attelés par un trait de 9 px `#5F6B80`.
- **Source de l'état, hasard, arrêt sur image.** Comme le kit 1. Le départ d'un convoi est la pose **dessinée** à l'image d'avant (wagons en retard compris), recalculée depuis l'historique des vues après un rollback. Pendant `HitStop`, l'âge ne compte pas : le convoi est figé.
- **Filet de boîte.** Si un wagon en retard ferait sortir la tête, le cou, le torse ou les jambes de la boîte, l'écart du corps est réduit vers la pose d'arrivée (jamais vers la pose de départ) ; les bras gardent leur retard. Dans la démo : 90 images réduites sur 3 605, 0 image hors boîte.
- **Interruption.** Un nouvel état démarre un nouveau convoi depuis la pose dessinée de l'image d'avant : les wagons encore en route repartent de là où ils sont, sans saut. Les effets déjà nés finissent leur vie.
- **Recouvrement.** Trait de recharge du dash et barre de vie du Sabre dessinés après tous les effets.

## Transitions

« Trajet » : déplacement du joint entre les poses de départ et d'arrivée (px), mesuré dans la démo. Les numéros d'image indiquent quand chaque groupe atteint 80 % puis 108 %.

### Déplacement

| # | Départ → arrivée | Durée | Convoi et images clés (articulations) | Courbe | Effets dessinés | Interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| D1 | `Idle` → `Run` | 7 | Jambes L, hanche L (−5 ; +2,3) : course à I1. Buste rang 1 : 2,3° à I1, 9,6° (80 %) à I2, 12,2° (108 %) à I3, 11,5° à I5. Tête rang 2 : I3 80 %. Bras proche rang 2 (trajet 16,4 px) : I3 13 px, I4 17,7 px, I5 16,1. Bras éloigné rang 3 (11,5 px) : I4 80 %, I5 108 %, I6 98 %. | attelage | Chaîne hanche → bras pendant I1–I3 ; tampons à l'arrivée de chaque wagon. | par `Jump` à I2 : nouveau convoi depuis la pose dessinée (bras encore à l'arrêt). |
| D2 | `Run` → `Idle` | 7 | Jambes et hanche L : arrêt à I1. Buste rang 1 (11,5° → 2,3°) : I2 4,1°, I3 1,6°. Tête rang 2. Bras proche rang 2 (16 px), bras éloigné rang 3 (19 px) : les bras encore lancés arrivent en dernier, se comprimant de 1,5 px au-delà. | attelage | Chaîne, tampons aux mains. | par `Run` : D1 repart des bras en route. |
| D3 | `Run` droite → `Run` gauche | 2 | Plaque tournante : le dessin est retourné à I1 avec une largeur ×0,6 (profil), ×0,85 à I2, ×1 à I3. Les groupes non porteurs ne descendent pas sous 80 % pendant le demi-tour. | marche à 3 paliers | Arc de plaque tournante : demi-ellipse de 28 × 3 px sous les pieds, 4 images. | par un autre demi-tour : la largeur repart à ×0,6. |
| D4 | `Run` → `Jump` | 5 | Jambes, hanche, buste et bras proche L (le guide : « corps tendu, bras vers le haut ») : étirement maximal à I1, bras proche levé (trajet 45,6 px), puis 106 % à I2. Tête et bras éloigné (50,5 px) rang 1 : I2 40,4 px, I3 54,5 px, I4 49,5 px. | attelage + étirement du kit | Chaîne vers le bras éloigné à I1, tampons à I2–I3. | par `DoubleJump` : D5 depuis la pose dessinée. |
| D5 | `Jump` → `DoubleJump` | 6 | Boule L (jambes, hanche, buste, torse ×0,6) à I1. Tête rang 1 (I2). Bras proche rang 1 (46 px) : I2 36,8, I3 49,7. Bras éloigné rang 2 (44,7 px) : I3, I4. | attelage | Chaînes, tampons. | par un dash-saut : D9. |
| D6 | `Jump` → `Fall` | 5 | Bras L (« bras écartés ») : main éloignée 32,7 px, main proche 12,2 px à I1. Hanche L. Jambes rang 1, buste rang 1 (0° → −5°) à I2, tête rang 2 à I3. | attelage | Tampons aux pieds à I2–I3. | par `WallSlide`/`Ceiling` : D14/D16. |
| D7 | `Fall` → `Land` | 5 (+ écrasement 6) | Jambes, hanche L : accroupi écrasé (hauteur ×0,78) à I1. Bras proche L (« mains vers le sol », 56,2 px) à I1. Buste rang 1 (−4,6° → 11,5°) : I2 8,2°, I3 12,7°. Bras éloigné rang 1 (58,6 px). Tête rang 2 (I3). | attelage + écrasement linéaire | Tampons sous les deux pieds à I1–I2 (plaques horizontales de 6 px à 3 et 4,8 px sous la cheville). | par `Run`/`Jump` : nouveau convoi, l'écrasement continue (`landed_at`). |
| D8 | `Fall` → `Run` | 7 | Rangs de `Run` (comme D1) : jambes et hanche L, écrasées ; buste rang 1 ; tête et bras proche rang 2 ; bras éloigné rang 3. | attelage + écrasement | Tampons sous les pieds, chaînes. | comme D7. |
| D9 | `Run` → `Dash` | 4 | Tout le corps et le bras proche L (« corps tendu en une ligne, bras en arrière »), inclinaison bornée à 0,2 rad (`skeleton.rs`). Bras éloigné rang 1 (22,7 px) : I2 18,2, I3 24,5. | attelage | Trois wagons derrière le corps à hauteur de hanche (20, 30, 40 px derrière), 5 images, durée fixe. | par un dash-saut : D4/D5. |
| D10 | `Dash` → `Run` | 7 | Rangs de `Run`. Les bras, encore jetés en arrière, arrivent à I3 (proche) et I4 (éloigné) et cognent à 108 %. | attelage | Chaînes, tampons. | par `Jump` : D4. |
| D11 | `Dash` → `Fall` | 5 | Bras L (39,9 px) à I1 ; jambes rang 1, buste rang 1 (11° → −5°) ; tête rang 2. | attelage | Tampons aux pieds. | par `DoubleJump` : D5. |
| D12 | `Run` → `Slide` | 5 | Tout le corps L (« accroupi très bas, compact ») : boîte de 48 dès I1, hanche (−6 ; −9), torse ×0,4. Bras proche rang 1 (41,5 px), bras éloigné rang 2 (49,4 px). | attelage | Chaînes de la hanche aux mains, tampons. | par `Jump` : D4. |
| D13 | `Slide` → `Run` | 7 | Rangs de `Run` : jambes et hanche debout à I1 (hanche +25,6 px vers le haut d'un coup) ; buste rang 1 (6° → 11°) ; tête et bras proche rang 2 ; bras éloigné rang 3. | attelage | Chaînes, tampons. | par `Slide` : D12. |
| D14 | `Jump` → `WallSlide` | 6 | Bras proche L (« une main contre le mur », 11,7 px) et jambes, hanche, buste L. Tête rang 1. Bras éloigné rang 2 (55,8 px) : I3 44,6 px, I4 60,3. | attelage | Chaîne vers le bras libre I1–I2, tampons à I3–I4. | par `WallJump` : D15. |
| D15 | `WallSlide` → `WallJump` | 5 (+ étirement 5) | Jambes, hanche, buste, bras proche L (poussée). Tête et bras éloigné (59,8 px) rang 1. | attelage + étirement | Chaîne, tampons. | par un second saut mural : nouveau convoi. |
| D16 | `Jump` → `Ceiling` | 6 | Mains L (« suspendu ») au plafond, hanche et buste L. Tête rang 1. Jambes rang 2 : elles balancent en retard, 80 % à I3, 108 % à I4 (pieds 0,5 à 0,7 px au-delà), puis posées. | attelage | Chaîne main → pied I1–I2, tampons aux pieds. | par `Fall` : D17. |
| D17 | `Ceiling` → `Fall` | 5 | Bras L (33 et 13 px) à I1 ; jambes rang 1 ; buste rang 1 (0° → −5°) ; tête rang 2. | attelage | Tampons aux pieds. | par `DoubleJump` : D5. |

### Combat (Duel au sabre)

| # | Départ → arrivée | Durée | Convoi et images clés (articulations) | Courbe | Effets dessinés | Interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| C1 | GH → GL | 7 | Lame et bras proche L (64,4 px, lame 1° → 43°), jambes et hanche L (accroupi, hanche +13,5 px vers le bas) : GL lisible à I1. Buste rang 1 (2,3° → 11,5°) : I2 9,6°, I3 12,2°. Tête rang 2. Bras éloigné rang 3 (65,7 px) : I4, I5. | attelage | Chaîne lame → bras libre I1–I3, tampons. | par GH : C2 depuis la pose dessinée. |
| C2 | GL → GH | 7 | Lame au-dessus de la tête et bras proche L, jambes et hanche L. Buste rang 1, tête rang 2, bras éloigné rang 3. | attelage | Idem. | par une préparation : C3. |
| C3 | GH → PH | 5 | Lame (1° → 140°) et bras proche L, buste L (« corps armé », 2° → −3°), jambes et hanche L. Tête rang 2 (I3). Bras libre rang 2 (33,3 px, part vers l'avant) : I3 26,6, I4 36,0, I5 32,6. | attelage | Chaîne lame → main libre I1–I2, tampons à I3–I4. | par une feinte : C5. |
| C4 | GL → PL | 5 | Lame (43° → 163°), bras proche, buste (11° → 7°), jambes, hanche L. Tête et bras libre (25,2 px) rang 2. | attelage | Idem. | par une feinte : C5. |
| C5 | PH → PL (feinte) | 5 | À l'image du changement de garde : lame et bras proche (47,2 px), buste (−3° → 7°), jambes, hanche L. Tête et bras libre rang 2. La lame change de voie à I1 : la feinte se voit. | attelage | Chaîne, tampons. | par une autre feinte : nouveau convoi depuis la pose dessinée. |
| C6 | PH → AH | 3 actives | Lame et bras proche L (44,3 px, lame 140° → −2°), fente des jambes L. Buste rang 1 (−3,4° → 11,5°) : I2 8,5°, I3 12,7°. Tête rang 2 (I3). Bras libre rang 3 : n'a pas le temps d'arriver avant la récupération (I4) ; le convoi de C8 repart de sa position dessinée. | attelage | Chaîne lame → bras libre, tampons du buste à I2–I3. | par la récupération à I4 : C8. |
| C7 | PL → AL | 3 | Lame (163° → 26°), bras proche et jambes L ; buste rang 1, tête rang 2, bras libre rang 3. | attelage | Idem. | idem. |
| C8 | AH → RH | 7 | Lame (−2° → 57°) et bras proche L, jambes et hanche L ; buste rang 1 (11° → 13°), tête rang 2, bras libre rang 3 (15,7 px). | attelage | Chaîne, tampons. | par une touche reçue : C15 (convoi gelé). |
| C9 | RH → GH | 7 | Garde L (lame 57° → 1°, bras proche 52,3 px, jambes, hanche) ; buste rang 1 (12,6° → 2,3°) : I2 4,4°, I3 1,5°. Tête rang 2. Bras libre rang 3 (55,5 px). | attelage | Chaîne, tampons. | par une attaque : C3. |
| C10 | GH → PA, puis réussite | 5 | Lame verticale et bras proche L, buste L (« léger recul », 2° → −5°), jambes, hanche L. Tête rang 2, bras libre rang 2 (47 px). Réussite : neutre au pas suivant, nouveau convoi (C9-like). | attelage | À `parried_at` : deux plaques de tampon horizontales (8 px, à ±1,6 px) sur le milieu de la lame, 3 images. | par PM : C11. |
| C11 | PA → PM | 5 | Lame (−90° → 72°) et bras proche L, buste L (« déséquilibre », −5° → −8°), jambes, hanche L. Tête et bras libre (41,1 px, jeté en arrière) rang 2 : I3 32,9, I4 44,4, I5 40,3. | attelage | Chaîne, tampons. | par le neutre : C9-like. |
| C12 | AH → DI | 4 | Tout ce que le guide nomme est L : pas en arrière (jambes, hanche +8,5 px), buste en arrière (11° → −10°), bras libre qui part (44,2 px), lame vers l'arrière et le bas (−2° → 126°). Seule la tête est rang 1 (I2). | attelage | Tampons de la tête. | par le neutre après 24 images. |
| C13 | `blocked_at` | 9 | Défenseur en GH, aucun groupe ne bouge ; recul de 120 px fait par la simulation en un pas. | marche | Convoi poussé : trois wagons apparaissent un par image (I1, I2, I3) aux 1/4, 2/4 et 3/4 du trajet du recul, chacun pendant 9 images ; deux plaques verticales de 8 px sur la lame du défenseur, 3 images. | par un saut mural au pas suivant : D15. |
| C14 | `clashed_at` | 9 | Les deux joueurs : récupération au pas suivant (C8). Reculs de 150 px. | attelage | Deux plaques verticales de 12 px (à ±2 px) au milieu des deux pointes, 4 images ; trois wagons sur le recul de chacun. | rien. |
| C15 | `hit_at` | 1 + arrêt sur image 4 | Pose d'impact IM : **tous les groupes L**, aucun wagon en retard (le guide veut l'impact à l'image 0). Flash blanc à I1. I2 à I5 : figée. | aucune | Flash blanc ; convoi figé. | rien (simulation gelée). |
| C16 | `Jump` + GH → DP → DA | 2 par étape | DP : les deux mains et la lame L (« lame tenue à deux mains »), tête rang 1. DA : idem, lame sous les pieds à I1. | attelage | Tampons de la tête. | par l'atterrissage : D7 avec ses rangs. |

### Autres moments

| # | Départ → arrivée | Durée | Convoi et images clés (articulations) | Courbe | Effets dessinés | Interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| A1 | IM → GH (place de départ, `Neutral`) | 7 | Garde L (lame, bras proche, jambes, hanche) à I1 ; buste rang 1 (−7° → 2°), tête rang 2, bras libre rang 3 : ils quittent la pose d'impact une image après l'autre. | attelage | Réattelage : trois wagons sous les pieds, écartés de 14 px puis rapprochés de 2 px par image, 6 images. | rien (entrées ignorées). |
| A2 | `Neutral` → `Fighting` | 2 | Aucun groupe ne bouge. | — | Deux plaques verticales de 6 px sur la garde des deux lames, 2 images : « attelé ». | par une action au même pas : son convoi. |
| A3 | touche finale → `Over` | 7 | Le dernier convoi (sortie de l'impact) se termine, puis plus rien. | attelage | Aucun. | — |
| A4 | `Idle` qui dure | 5, toutes les 100 images après 120 | Un à-coup traverse le corps, un wagon par image : buste +0,02 rad à t = 0–1, tête +0,05 rad à t = 1–2, main proche +1,2 px vers le bas à t = 2–3, main éloignée +1,2 px à t = 3–4. | créneaux d'une image | Aucun. | par n'importe quel état. |

## Non précisé dans les fichiers

- Ce qui « doit se lire » pour `Idle`, `Run` (le guide dit « direction et vitesse ») et la garde en l'air : le kit met jambes et hanche en locomotive.
- Poses du Sabre, lame, passage `Run` → `Idle`, vitesse du double saut, impact de touche : mêmes hypothèses que le kit 1.

## Preuve : le skill cap ne bouge pas

- **Boîte.** Les wagons en retard mélangent deux poses qui sont chacune dans la boîte ; le mélange peut en sortir, et le filet le ramène alors vers la pose d'arrivée. Contrôle de la démo : 0 image hors boîte sur 3 605 (90 réduites). Seuls les bras, en retard ou non, sortent de la boîte (ADR 0003).
- **Durées, fenêtres, position.** Le kit ne lit que des vues ; la position dessinée est `pos`, les wagons du décor sont des effets.
- **Lisible à l'image 1.** La règle de la locomotive est le cœur du kit : tout ce que le guide de style demande de lire pour l'état d'arrivée est au rang 0, donc exact à I1. Seuls les segments que le guide ne cite pas arrivent en retard (tête, bras libre, parfois buste ou jambes). Une garde haute ne ressemble jamais à une préparation à I1 : la lame est locomotive dans les deux cas. L'impact de touche n'a aucun wagon.
- **Rien de caché.** Chaînes de 0,8 px, plaques de 1 px, wagons de 6 × 3,2 px au sol ou derrière le corps ; ni la lame, ni le trait de recharge, ni la barre de vie ne sont couverts (ces deux derniers sont dessinés en dernier).
- **Rien d'ajouté.** Le retard dépend du rang, jamais d'une fenêtre : aucun wagon n'arrive « quand la préparation finit ». Les wagons du dash durent 5 images, pas 9. Le retard des bras ne donne aucune information : ils n'ont pas de hitbox (ADR 0003) et la zone de coup est celle de la simulation.
- **État exposé seulement.** `pose`, `pose_since`, `landed_at`, `vel`, `facing`, `body_size`, `FighterView` et `MatchView` (`phase`). La pose dessinée de l'image d'avant est recalculée depuis l'historique des vues, donc identique sur deux machines aux mêmes vues. Aucun hasard.
- **Couleurs.** `#8E9BB0`, `#5F6B80`, `#4C5870`, `#B9C4D2`, lame `#D5DCE4`, flash `#FFFFFF`. Aucun rouge-orangé, aucun jaune.

| # | Boîte | Durées / position | Lisible à I1 | Rien caché / ajouté | État seul |
| --- | --- | --- | --- | --- | --- |
| D1–D3 | filet sur 1 à 2 images | inchangées | jambes en course ou arrêt à I1 ; profil retourné à I1 | chaînes fines | `pose`, `facing`, historique |
| D4–D8 | filet ponctuel, écrasement du kit | étirement 5, écrasement 6 | corps tendu + bras proche levé, boule, bras ouverts, accroupi + main au sol à I1 | tampons fins | `pose_since`, `landed_at` |
| D9–D11 | dash borné à 0,2 rad | dash 9, recharge intacts ; wagons 5 images | corps tendu et bras en arrière à I1 | trait de recharge au-dessus | `pose`, `dash_dir` |
| D12–D13 | corps entier locomotive en glissade : boîte de 48 tenue à I1 | 30 images intactes | accroupi bas à I1 | — | `body_size`, `vel.x` |
| D14–D17 | corps dans la boîte | 8 et 60 intactes | main au mur, poussée, mains au plafond à I1 | — | `pose`, `facing` |
| C1–C5 | lame peut sortir | garde instantanée, préparation 9, feinte +6 intactes | lame (et accroupi) à I1 | aucun retard lié à la préparation | `guard`, `action`, `action_since` |
| C6–C9 | idem | 3 + 15 intactes | lame à I1 | bras libre en retard sans hitbox | `action`, `attack_level` |
| C10–C12 | idem | 7, 18, 24 intactes | lame + buste à I1, désarmé entier à I1 | plaques 3 images | `action`, `parried_at` |
| C13–C14 | idem | 120 et 150 px faits par la simulation | aucune pose ne change | wagons au sol | `blocked_at`, `clashed_at` |
| C15–C16 | impact sans retard | arrêt sur image 4 intact | impact entier à I1 | rien pendant l'arrêt | `hit_at`, `phase` |
| A1–A4 | corps dans la boîte | neutre 24 intact | garde à I1 | à-coups d'une image, sans valeur | `phase`, `pose_since` |
