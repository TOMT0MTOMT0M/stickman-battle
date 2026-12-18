# Kit 1 — Aiguillage

Page de démonstration : `kit-1-aiguillage.html` (s'ouvre en `file://`, sans réseau).

## Parti pris

Gare de triage de Taïchet-Orbitale, an 2340, −40 °C, trois heures du matin. Rien n'y glisse : une aiguille est sur une voie ou sur l'autre, jamais entre les deux. L'École de triage de Taïchet, fondée par le maître aiguilleur Ilarion Vyssotsky-Kern (*Traité des aiguilles froides*, 2291, chapitre « Du mensonge de l'interpolation »), enseigne trois lois qu'on applique ici au stickman :

1. **Loi du talon.** Une aiguille qui ne dépasse pas sa voie n'est pas verrouillée. La pose d'arrivée est posée entière à l'image 1, puis la course la dépasse un peu (le *talonnage*), revient en deçà et se verrouille : +25 %, +12 %, −6 %, +2 % du trajet, puis la pose exacte à l'image 5.
2. **Loi de la lanterne.** La tête est la lanterne du poste : elle ne talonne jamais. Même quand tout le corps claque, la lanterne reste où la simulation la met.
3. **Codex de Zima-7 : « Corde, jamais d'arc ».** Un aiguilleur ne dessine pas de courbe. Les trajectoires visibles (lame, mains) sont des segments droits, des rails, qui se rétractent depuis leur origine.

Le reste est de la ferronnerie : étincelles froides (carrés d'acier gris-bleu de 1,6 px, jamais une couleur chaude), rails gris doubles, taquets de heurtoir, verrous carrés. Le kit est sec, métallique, staccato ; il ne prend jamais une image à la simulation.

## Règles communes du kit

- **Repère.** Px de simulation, origine au milieu des pieds, y vers le bas, pose dessinée tournée vers la droite puis retournée (comme `skeleton.rs`). L'image 1 d'une transition est le pas où l'état d'arrivée apparaît (spec 001 et convention de la spec 003). « I1 » à « I5 » = images 1 à 5.
- **Poses d'arrivée.** Mouvement : exactement les poses de `crates/sb_godot/src/skeleton.rs` (y compris étirement de 5 images et écrasement de 6). Sabre : tableau « Poses de référence » plus bas, choix de dessin du kit (les fichiers ne donnent que la description du guide de style).
- **Talonnage.** Écart ajouté à la pose de base de l'image courante = k × (pose de base d'arrivée à I1 − pose de base de départ), avec k = +0,25 / +0,12 / −0,06 / +0,02 pour I1 à I4, 0 ensuite. Plafonds par image : mains 6 px, pieds 4 px, hanche 3 px, buste 0,12 rad (6,9°), raccourci du torse 0,08, lame 0,15 rad (8,6°), tête 0. Courbe « talon » : un dépassement sec puis un rebond amorti, sans aucune image d'entre-deux avant la pose.
- **Étincelles froides.** Pour chaque main, pied ou pointe de lame qui a bougé de plus de 8 px entre la pose de départ et la pose d'arrivée : 3 carrés de 1,6 px partent du joint à I1, vitesse 0,7 à 2,1 px par image, gravité 0,16 px/image², durée 9 images. Couleur acier `#A9BCD0`.
- **Rails.** Pour chaque joint qui a bougé de plus de 12 px : deux traits parallèles (écart 1,8 px, épaisseur 0,8 px, `#6E7F92`) du point de départ au point d'arrivée, rétractés depuis le départ en 4 images.
- **Source de l'état de départ.** Godot garde un historique des vues par pas (64 pas suffisent). Le départ d'une transition est la vue du pas `pose_since − 1` (ou `action_since − 1`, ou le pas où la garde a changé, lu par comparaison dans l'historique). Après un rollback, l'historique des pas resimulés est réécrit et l'animation est recalculée à partir de lui : deux machines qui ont les mêmes vues confirmées dessinent la même chose.
- **Pas de hasard.** La direction et la vitesse de chaque étincelle viennent d'un hachage entier de (numéro de pas, emplacement, indice), identique sur les deux machines.
- **Arrêt sur image.** Pendant `HitStop`, les âges des effets ne comptent pas (les étincelles restent figées en l'air) et aucun talonnage n'est dessiné.
- **Horloge muette.** Aucun effet ne dure le temps d'une fenêtre ni ne la compte (préparation, parade, désarmement, récupération, temps mort, recharge) : toutes les durées d'effet sont fixes et sans rapport avec la fenêtre.
- **Filet de boîte.** Si un talonnage ferait sortir la tête, le cou, le torse ou les jambes de la boîte (28 × 96, 28 × 48 si `body_size` est bas), seul l'écart du corps est réduit par dichotomie vers la pose de base ; mains et lame gardent le leur (ADR 0003 : seuls les bras sortent). Dans la démo, le filet agit sur 104 images sur 3 605 et aucune image ne sort de la boîte.
- **Interruption.** Si un nouvel état arrive avant I5, le talonnage en cours est abandonné : la nouvelle transition part de la pose de base de l'état interrompu, pas de la pose talonnée. Les étincelles et les rails déjà lancés finissent leur course (ils sont indexés par leur pas de naissance).
- **Affichage par-dessus.** Le trait de recharge du dash et la barre de vie du Sabre sont dessinés après tous les effets : rien ne les couvre.

## Poses de référence du Sabre (choix de dessin, communes aux trois kits)

Tournées vers la droite, en px de simulation, pieds au sol. Mains : position de la main (après le bras à deux os). Lame : angle depuis l'horizontale avant, positif vers le bas ; longueur 42 px (non précisée dans les fichiers), garde de 10 px, couleur `#D5DCE4`.

| Code | État (`FighterView`) | Hanche | Buste | Main proche (lame) | Main éloignée | Pieds x | Angle lame | Pointe | Tête |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| GH | neutre, garde haute | (0,0 ; −35,7) | 2° | (7,4 ; −99,2) | (−1,6 ; −98,2) | −6 / 6 | 1° | (49,4 ; −98,3) | (2,0 ; −85,5) |
| GL | neutre, garde basse | (−6,0 ; −22,2) | 11° | (13,1 ; −35,0) | (7,1 ; −33,0) | −3 / 5 | 43° | (43,8 ; −6,3) | (3,9 ; −71,1) |
| PH | préparation haute | (−1,0 ; −35,2) | −3° | (−12,1 ; −84,6) | (13,9 ; −68,6) | −8 / 6,5 | 140° | (−44,5 ; −57,8) | (−4,0 ; −85,0) |
| PL | préparation basse | (−4,0 ; −29,2) | 7° | (−13,7 ; −37,4) | (16,3 ; −56,4) | −8 / 6 | 163° | (−54,0 ; −25,4) | (2,0 ; −78,7) |
| AH | coup actif haut | (−5,0 ; −34,2) | 11° | (31,1 ; −75,0) | (−12,9 ; −57,0) | −9 / 6,5 | −2° | (73,0 ; −76,7) | (4,9 ; −83,1) |
| AL | coup actif bas | (−6,0 ; −22,2) | 11° | (25,1 ; −37,0) | (−10,9 ; −49,0) | −3 / 6 | 26° | (62,9 ; −18,7) | (3,9 ; −71,1) |
| RH | récupération haute | (−6,0 ; −34,2) | 13° | (21,8 ; −48,8) | (−6,2 ; −42,8) | −9 / 6,5 | 57° | (44,4 ; −13,5) | (4,9 ; −82,9) |
| RL | récupération basse | (−6,0 ; −23,2) | 10° | (18,4 ; −32,1) | (−5,6 ; −30,1) | −3 / 6 | 11° | (59,5 ; −23,8) | (2,9 ; −72,3) |
| PA | parade | (1,0 ; −35,2) | −5° | (11,2 ; −58,6) | (10,2 ; −52,6) | −8 / 5 | −90° | (11,2 ; −100,6) | (−3,0 ; −84,9) |
| PM | parade ratée | (3,0 ; −35,2) | −8° | (16,0 ; −52,3) | (−16,0 ; −84,3) | −9 / 6 | 72° | (29,3 ; −12,5) | (−4,0 ; −84,6) |
| DI | désarmé | (3,5 ; −35,2) | −10° | (−14,5 ; −46,2) | (7,5 ; −96,2) | −9 / 4 | 126° | (−39,2 ; −12,2) | (−4,9 ; −84,4) |
| IM | touche reçue (de `hit_at` au replacement) | (4,5 ; −35,2) | −7°, tête −14° de plus | (18,2 ; −72,4) | (16,2 ; −80,4) | −6 / 6 | −52° | (44,4 ; −105,3) | (−5,0 ; −83,9) |
| DP | préparation en l'air (plongeante) | jambes de la pose du kit | — | (2,2 ; −99,1) | (−0,8 ; −99,1) | — | −74° | lame levée | — |
| DA | coup actif en l'air | jambes de la pose du kit | — | (2,2 ; −41,1) | (0,2 ; −41,1) | — | 90° | (2,2 ; 0,9), sous les pieds | — |
| DR | récupération en l'air | jambes de la pose du kit | — | (3,2 ; −43,1) | (1,2 ; −43,1) | — | 72° | (16,4 ; −3,2) | — |

En course, les jambes et la hanche viennent de la pose `Run` et seuls les bras et la lame viennent du tableau ; en l'air, la garde garde les jambes de la pose du kit. Garde haute et préparation haute ne se ressemblent pas : lame horizontale au-dessus de la tête, mains en haut, contre lame à 140° derrière l'épaule et main libre tendue devant. Désarmé et préparation haute non plus : main armée basse derrière la hanche, buste à −10°, bras libre jeté en l'air.

## Transitions

Durées en images à 60 par seconde. « Trajet » = déplacement d'un joint entre la pose de départ et la pose d'arrivée (px), mesuré dans la démo.

### Déplacement

| # | Départ → arrivée | Durée | Images clés (articulations) | Courbe | Effets dessinés | Interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| D1 | `Idle` → `Run` | talon 4, effets 9 | Trajets : main proche 16,4, main éloignée 11,5, pied éloigné 10,1, hanche (−5 ; +2,3), buste 2° → 11°. I1 : course posée, mains +4,1 px au-delà, pieds +1,6, buste +2,3° (13,8°), hanche −1,25 px. I2 : +12 % (mains +2,0). I3 : −6 % (mains −1,0, buste −1°). I4 : +2 %. I5 : course exacte (cycle de 24 pas qui continue). | talon | 3 étincelles au pied éloigné et à chaque main ; rails des mains (> 12 px) 4 images. | par `Jump` dès I2 : talonnage abandonné, D4 part de la course de base. |
| D2 | `Run` → `Idle` | talon 4, effets 9 | Trajets : mains 18,9 / 16,1, pieds 4,5 / 7,1, hanche (+5 ; −2,3), buste 11° → 2°. I1 : arrêt posé, mains +4,7 px, pieds +1,8, buste −2°. I2 à I4 : +12 / −6 / +2 %. I5 : arrêt exact. | talon | Étincelles aux mains, rails des mains 4 images. | par `Run` : nouvelle D1 depuis l'arrêt de base. |
| D3 | `Run` (droite) → `Run` (gauche) | 5 | Le dessin est retourné en entier à I1 (regard de la simulation). Trajets locaux < 3,5 px : talon de 0,8 px aux mains, 0,6 aux pieds. | marche (un seul claquement) | Aiguille en V sous les pieds : deux traits de 12 px partant du milieu des pieds, ouverts du côté de l'ancien regard à I1, du nouveau de I2 à I5. | par un autre demi-tour : le V rebascule à la même image. |
| D4 | `Run` → `Jump` | talon 4, étirement 5 | Trajets : mains 50,5 / 45,6, pied éloigné 10,1, buste 11° → 0°. I1 : saut posé avec son étirement maximal (`skeleton.rs`), mains +6 px vers le haut (plafond) ; le corps ne talonne pas (le filet l'annule, la boîte est déjà pleine). I2 : mains +6, pieds +1,2. I3 : −6 %. I4 : +2 %. | talon sur les bras, étirement linéaire du kit | Deux rails verticaux de 10 px sous les pieds, raccourcis à 0 en 5 images ; étincelles aux mains. | par `DoubleJump` : talon abandonné, D5. |
| D5 | `Jump` → `DoubleJump` | talon 4, effets 9 | Trajets : mains 45, pieds 30 à 32, hanche (−6 ; −4,8), buste 0° → 14°. I1 : boule posée, mains +6, pieds +4, buste +4°. I2 : mains +5,5, pieds +3,9. I3 : −6 %. I4 : +2 %. | talon | Couronne de 6 étincelles autour de la hanche (vitesse 2,2, gravité 0,05). | par `Dash` (dash-saut) : D9. |
| D6 | `Jump` → `Fall` (sommet) | talon 4 | Trajets : main éloignée 32,7, main proche 12,2, buste 0° → −5°. I1 : bras ouverts, main éloignée +6 px vers l'extérieur. I2 +3,9. I3 −2,0. I4 +0,7. | talon | Étincelles et rail de la main éloignée. | par `WallSlide` ou `Ceiling` : D14 ou D16. |
| D7 | `Fall` → `Land` | talon 4, écrasement 6, traverses 7 | Trajets : mains 58,6 / 56,2, hanche (−6 ; +13,5), buste −5° → 11°. I1 : accroupi, écrasement maximal (hauteur × 0,78), mains +6 px vers le sol ; corps sans talon (filet). I2 : mains +6. I3 : −6 %. I4 : +2 %. I7 : écrasement fini. | talon sur les bras, écrasement linéaire du kit | Trois traverses de 6 px sous les pieds (à −10, 0, +10 px) qui s'écartent de 1,4 px par image et raccourcissent à 0 en 7 images. | par `Run` ou `Jump` : l'écrasement continue (il dépend de `landed_at`), le talon est abandonné. |
| D8 | `Fall` → `Run` (atterrissage en courant, J20) | talon 4, écrasement 6 | Trajets : mains 32,5 / 26,7, pieds 7,4, buste −5° → 11°. I1 : course écrasée, mains +6. I2 : +3,9. I3 : −1,9. I4 : +0,6. | talon | Traverses comme D7. | comme D7. |
| D9 | `Run` → `Dash` | talon 4, embrayage 9 | Trajets : main proche 46,3, main éloignée 22,7, pied éloigné 13,4. Inclinaison du dash 0,2 rad au plus (skeleton.rs), inchangée. I1 : corps tendu, bras en arrière +6 px, pieds +3,4. I2 : +5,6 / +1,6. I3 : −6 %. I4 : +2 %. | talon | Embrayage : 4 traits horizontaux derrière le corps (à 14, 34, 54, 74 px au-dessus des pieds), longueur 30 × sin(π × âge / 9) ; étincelles aux mains. | par un dash-saut : D5 ou D4 selon la pose. |
| D10 | `Dash` → `Run` | talon 4, effets 9 | Trajets : mains 33, pied éloigné 10,3. I1 : course posée, mains +6, pieds +2,6. I2 +4,0. I3 −2,0. I4 +0,7. | talon | Freinage : 5 étincelles du pied proche vers l'arrière (cône de 0,8 rad, vitesse 2). | par `Jump` : D4 (le bunnyhop se lit dans `landed_at`, rien ne change). |
| D11 | `Dash` → `Fall` (dash en l'air) | talon 4 | Trajets : main proche 39,9, pied proche 10,6, buste 11° → −5°. I1 : bras ouverts, main +6. I2 +4,8. I3 −2,4. I4 +0,8. | talon | Freinage comme D10. | par `DoubleJump` : D5. |
| D12 | `Run` → `Slide` | talon 4, patins tant que dure la glissade | Boîte basse (28 × 48) dès I1. Trajets : mains 49 / 41, pied proche 16,7, hanche (−1 ; +25,6). I1 : accroupi bas, mains +6 vers l'avant ; corps sans talon (filet, boîte de 48). I2 : mains +5,9. I3 : −3,0. I4 : +1,0. | talon sur les bras | Patins : deux rails au sol (y = 3 et 5,5) du point de départ au point courant ; une étincelle au talon toutes les 3 images pendant les 30 images à vitesse gardée. | par `Jump` (saut de glissade) : les patins se rétractent en 10 images. |
| D13 | `Slide` → `Run` | talon 4, rétraction 10 | Trajets : mains 45 / 47, pieds 12 / 8,5, hanche (+1 ; −25,6). I1 : course posée, mains +6, pieds +0,7. I2 +5,7. I3 −2,8. I4 +0,9. | talon | Les patins se rétractent depuis leur début en 10 images. | par `Slide` : nouveaux patins. |
| D14 | `Jump`/`Fall` → `WallSlide` | talon 4, frottement tant que dure la pose | Trajets : main éloignée 55,8, main proche (contre le mur) 11,7. I1 : de côté, main au mur, main éloignée +6. I2 +6. I3 −3,3. I4 +1,1. | talon | Une étincelle de frottement à la main du mur toutes les 4 images, vers le haut. | par `WallJump` : D15. |
| D15 | `WallSlide` → `WallJump` | talon 4, heurtoir 8, étirement 5 | Trajets : main éloignée 59,8, pied proche 12,1, hanche (−3 ; −1,5), buste 0° → 7°. I1 : poussée étirée, mains +6, pieds +3, buste +2°. I2 +6 / +1,4. I3 −6 %. I4 +2 %. | talon | Heurtoir : deux taquets verticaux de 12 px sur le mur à hauteur des pieds pendant 8 images, 4 étincelles vers l'extérieur. | par un second saut mural : `pose_since` repart, nouveau heurtoir. |
| D16 | `Jump` → `Ceiling` | talon 4, caténaire 4 | Trajets : mains 6,3 / 2,5, pieds 6,8 / 8,6, hanche (−1,5 ; +5,6). I1 : suspendu, pieds +2,1. I2 +1,0. I3 −0,5. I4 +0,2. Puis main sur main (cycle de 40 pas). | talon | Caténaire : trait de 1,4 px le long du plafond entre les mains (+10 px de chaque côté), 4 images ; 4 étincelles vers le bas. | par `Fall` (lâcher ou fin des 60 images) : D17. |
| D17 | `Ceiling` → `Fall` | talon 4, effets 14 | Trajets : main éloignée 33, pied proche 8,1. I1 : bras ouverts, main +6, pieds +2. I2 +4. I3 −2. I4 +0,7. | talon | 4 étincelles lentes (0,6 px par image, 14 images) qui tombent des anciennes prises. | par `DoubleJump` : D5. |

### Combat (Duel au sabre)

| # | Départ → arrivée | Durée | Images clés (articulations) | Courbe | Effets dessinés | Interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| C1 | GH → GL (garde changée) | talon 4 | Trajets : mains 65, hanche (−6 ; +13,5), buste 2° → 11°, lame 1° → 43°. I1 : accroupi, mains +6, buste +2°, lame +8,6° (plafond). I2 : mains +6, lame +5°. I3 : lame −3°. I4 : +1°. | talon | 2 étincelles à la garde de la lame ; rails des mains 4 images. | par GH (garde rechangée) : C2 part de GL de base. |
| C2 | GL → GH | talon 4 | Trajets symétriques de C1, lame −42°. I1 : lame au-dessus de la tête, mains +3,9, lame −6°. I2 : −5°. I3 : +3°. I4 : −1°. | talon | 2 étincelles à la garde. | par une préparation : C3. |
| C3 | GH → PH | talon 4, verrou 3 | Trajets : main éloignée 33,3, main proche 24,4, lame 1° → 140°. I1 : lame tirée derrière l'épaule, mains +6, lame +8,6°. I2 : +4, +8,6°. I3 : −2, −8°. I4 : +0,7, +3°. | talon | Verrou : carré de 3,6 px sur la garde pendant 3 images (même durée quelle que soit la préparation restante). | par une feinte : C5. |
| C4 | GL → PL | talon 4, verrou 3 | Trajets : mains 25 / 27, hanche (+2 ; −7), lame 43° → 163°. I1 : lame derrière la hanche, mains +6, pieds +1,3, lame +8,6°. I2 : +3,2. I3 : −1,6. I4 : +0,5. | talon | Verrou 3 images. | par une feinte : C5. |
| C5 | PH → PL (feinte) | talon 4, verrou 3 | Trajets : main proche 47,2, main éloignée 12,4, hanche (−3 ; +6), buste −3° → 7°, lame 140° → 163°. I1 : préparation basse posée à l'image du changement de garde, mains +6, buste +3°, lame +6°. I2 : +5,7. I3 : −2,8. I4 : +0,9. | talon | Rail double de la main proche (47 px) et de la pointe, rétracté en 4 images : la feinte se voit (guide). Nouveau verrou 3 images. | par une autre feinte : même traitement, sans limite de nombre. |
| C6 | PH → AH | talon 3 (puis C8 à I4) | Trajets : main proche 44,3, main éloignée 29,2, buste −3° → 11°, lame 140° → −2°. I1 : coup posé, main proche +6, lame −8,6°. I2 : +5,3. I3 : −2,7. I4 = récupération (C8). | talon | Cordes : trois segments droits de la pointe, de sa place en préparation à sa place en coup, passant **par-dessus** (angle croissant) ; la première corde n'est jamais dessinée, la deuxième s'efface à I3, la dernière à I5. Zone de coup (option) : 110 × 48 px. | par un choc, un bloc ou une parade : ses effets propres s'ajoutent, le talon continue (le coup reste posé). |
| C7 | PL → AL | talon 3 | Trajets : main proche 38,8, lame 163° → 26°. I1 : balayage à hauteur de genoux, main +6, lame −8,6°. I2 : +4,7. I3 : −2,3. | talon | Cordes de la pointe **par-dessous** (angle décroissant). | comme C6. |
| C8 | AH/AL → RH/RL | talon 4 | Trajets : main proche 27,8, lame −2° → 57°. I1 : lame qui retombe, main +6, lame +8,6°. I2 : +3,3. I3 : −1,7. I4 : +0,6. | talon | 3 étincelles à la pointe, qui s'arrêtent au sol. | par une touche reçue : C15 (tout gèle). |
| C9 | RH → GH (neutre) | talon 4 | Trajets : mains 55 / 52, hanche (+6 ; −1,5), buste 13° → 2°, lame 57° → 1°. I1 : garde posée, mains +6, buste −3°, lame −8,6°. I2 : +6, −7°. I3 : −3,3, +3°. I4 : +1,1. | talon | Rails des mains 4 images, étincelles. | par une attaque ou une parade : C3, C10. |
| C10 | GH → PA (parade), puis réussite | talon 4, signal 4, gerbe 10 | Trajets : main éloignée 47, main proche 41, buste 2° → −5°, lame 1° → −90°. I1 : lame verticale devant le corps, mains +6, buste −2°, lame −8,6°. I2 : +5,6. I3 : −2,8. I4 : +0,9. Réussite (`parried_at`) : retour au neutre au pas suivant, avec son propre talon (C9 inversé). | talon | Signal carré : deux taquets horizontaux de 10 px sur le milieu de la lame, 4 images (moins que la fenêtre de 7, sans rapport avec elle). À `parried_at` : gerbe de 10 étincelles sur la lame (vitesse 2, 10 images). | par la parade ratée : C11. |
| C11 | PA → PM (parade ratée) | battements sur 18 | Trajets : main éloignée 41, lame −90° → 72°. L'aiguille ne se verrouille pas : k = 0,3 × cos(âge × π/3) × e^(−âge/7). I1 : +30 % (mains +6, lame +8,6°, plafonds), I2 : +13 %, I4 : −20 %, I7 : +13 %, I10 : −8 %, I13 : +5 %, I16 : −4 %, I19 : 0. | oscillation amortie | Étincelles et rails ; rien d'autre (le déséquilibre est porté par la pose). | par le neutre à I19 : C9-like ; par une touche : C15. |
| C12 | AH → DI (désarmé) | talon 4, gerbe 12 | Trajets : main proche 53,9, main éloignée 44,2, hanche (+8,5 ; −1), buste 11° → −10°, lame −2° → 126°. I1 : pas en arrière, buste en arrière, bras libre en l'air, lame basse derrière ; mains +6, lame +8,6°. I2 : +6. I3 : −3,2. I4 : +1,1. | talon | 8 étincelles qui jaillissent de la garde (vitesse 1,8, 12 images). | par le neutre (24 images plus tard) : C9-like. |
| C13 | défenseur en garde, `blocked_at` | contre-rails 8 | Le défenseur reste en garde (aucune pose ne change). Le recul de 120 px est fait par la simulation en un pas. | marche | Contre-rails : deux traits au sol (y = 3 et 5,5) de l'ancienne à la nouvelle place, rétractés depuis l'ancienne en 8 images ; 6 étincelles sur la lame du défenseur. L'attaquant suit C6 puis C8. | par un saut mural au pas suivant (règle de la fiche) : D15 s'ajoute, les rails finissent. |
| C14 | AH + AH → récupération (choc, `clashed_at`) | gerbe 12, contre-rails 8 | Les deux passent en RH au pas suivant (C8 pour chacun). Recul de 150 px chacun, fait par la simulation. | talon | 12 étincelles au milieu des deux pointes (vitesse 2,2, 12 images) ; contre-rails de 150 px pour chacun, rétractés en 8 images. | par une attaque après la récupération : C3. |
| C15 | `hit_at` (touche reçue) | 1 + arrêt sur image 4 | I1 (pas de `hit_at`) : pose d'impact IM entière (buste −7°, tête −14° de plus, bras projetés), flash blanc d'une image (guide). I2 à I5 (`HitStop`) : pose IM figée, aucun talon, toutes les étincelles figées. | aucune (posée) | Flash blanc (`#FFFFFF`) sur tout le stickman à I1. | rien ne l'interrompt (la simulation est gelée) ; replacement : A1. |
| C16 | `Jump` + GH → DP → DA (plongeante) | talon 4, verrou 3 | DP : mains jointes au-dessus de la tête, lame à −74°, trajet de lame −76° : I1 lame −8,6°, mains +1,3. DA (9 images plus tard) : deux mains à hauteur de hanche, lame à 90° sous les pieds (pointe à +0,9 px sous la plante) ; talon des mains +6. | talon | Verrou 3 images à DP ; cordes droites de la pointe vers le bas à DA. | par l'atterrissage : D7 s'ajoute, la lame reste celle de l'action. |

### Autres moments

| # | Départ → arrivée | Durée | Images clés (articulations) | Courbe | Effets dessinés | Interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| A1 | IM (lieu de la touche) → GH (place de départ, phase `Neutral`) | mise en voie 9 | Pas de talon (phase `Neutral`) : la garde haute est posée exacte à la place de départ. | marche | Mise en voie : deux rails verticaux sous les pieds (à ±6 px), qui montent de 0 à 10 px en 3 images puis redescendent en 6. | rien ne l'interrompt (entrées ignorées pendant le neutre). |
| A2 | phase `Neutral` → `Fighting` | verrou 3 | Aucune pose ne change. | marche | Le verrou (carré de 3,6 px) s'allume sur la garde des deux lames pendant 3 images. | par une première action au même pas : son talon et ses effets s'ajoutent. |
| A3 | touche finale → phase `Over` | — | Fin du flash et de l'arrêt sur image ; pose figée (garde de l'état final), plus aucun talon. | — | Rien : le dernier aiguillage reste en place. | — |
| A4 | `Idle` qui dure (attente) | toutes les 90 images après 120 | À l'âge 120, 210, 300… : hanche à ±1,5 px (côté alterné), buste ±0,7°, posés d'un coup, avec talon de la hanche (+1, +0,5, −0,2, +0,1 px). | talon | Aucun. | par n'importe quel état : D1, D4… |

## Non précisé dans les fichiers

- Longueur, épaisseur et couleur de la lame ; dessin exact des gardes, préparations et coups (le guide ne donne qu'une phrase par pose) : valeurs du tableau « Poses de référence », choix de dessin.
- Dessin de l'attaque plongeante pendant la préparation et la récupération (le guide ne décrit que la lame sous les pieds).
- Pose d'un joueur touché pendant l'arrêt sur image du Sabre : le guide décrit l'impact pour la mort (« recul, tête en arrière ») ; repris ici pour la touche.
- Pas exact où la pose passe de `Run` à `Idle` pendant la décélération de 3 images : la démo passe à `Idle` dès que la direction est relâchée.
- Vitesse du double saut : la démo reprend celle du saut (1 131 px/s).
- Garde pendant la course et les sauts : la démo garde les jambes de la pose du kit et met les bras du Sabre par-dessus.

## Preuve : le skill cap ne bouge pas

Règles tenues par construction, pour toutes les transitions :

- **Boîte.** Le talonnage ne touche que le dessin. Le filet réduit l'écart du corps dès qu'il sortirait ; contrôle automatique de la démo sur les 3 605 images-joueur des 30 scénarios : 0 image avec tête, cou, torse ou jambes hors de la boîte (critère 36 de la spec 001, recopié). Mains et lame sortent, comme l'ADR 0003 le permet.
- **Durées, fenêtres, position.** Le kit ne lit que des vues et n'écrit rien dans la simulation. Aucune position n'est déplacée : les traits au sol et les étincelles sont des effets du monde, le corps reste dessiné à `pos`.
- **Lisible à l'image 1.** La pose d'arrivée est posée entière à I1, puis exagérée dans son propre sens (+25 % au plus, plafonné à 6 px et 8,6° sur la lame). Il n'y a jamais d'image intermédiaire entre départ et arrivée.
- **Rien de caché, rien d'ajouté.** Les effets sont fins (1,6 px, traits de 0,8 à 1,6 px), gris, et le trait de recharge et la barre de vie sont dessinés par-dessus. Aucun effet ne compte une fenêtre.
- **État exposé seulement.** Entrées du kit : `pose`, `pose_since`, `landed_at`, `vel` et `facing` (sens du dessin, `skeleton.rs`), `body_size`, `FighterView` (`guard`, `action`, `action_since`, `attack_level`, `hit_at`, `blocked_at`, `parried_at`, `clashed_at`), `MatchView` (`phase`). Le seul « hasard » est un hachage du numéro de pas.
- **Couleurs.** Gris acier `#A9BCD0`, `#B8C6D6`, `#7D8CA0`, rails `#6E7F92`, lame `#D5DCE4`, flash `#FFFFFF`. Aucun rouge-orangé, aucun jaune.

| # | Boîte | Durées / position | Lisible à I1 | Rien caché / ajouté | État seul |
| --- | --- | --- | --- | --- | --- |
| D1–D3 | filet sur 1 à 2 images, 0 sortie | inchangées | course, arrêt, regard posés à I1 | étincelles 9 images, recharge au-dessus | `pose`, `pose_since`, `facing` |
| D4–D6 | corps sans talon à I1 (filet), bras libres | étirement du kit inchangé (5) | saut, boule, bras ouverts à I1 | rails sous les pieds hors du corps | `pose_since` (étirement), `pose` |
| D7–D8 | corps sans talon, écrasement du kit | écrasement de 6 inchangé | accroupi à I1 | traverses sous le sol | `landed_at` |
| D9–D11 | inclinaison du dash 0,2 rad inchangée, talon des bras seulement dehors | dash de 9 et recharge intacts | corps tendu à I1 | embrayage derrière le corps, trait de recharge au-dessus | `dash_dir`, `pose` |
| D12–D13 | boîte de 48 respectée (filet) | 30 images de glissade intactes | accroupi bas à I1 | patins au sol | `body_size`, `vel.x` |
| D14–D17 | corps dans la boîte | 8 images du saut mural, 60 de l'accroche intactes | main au mur, poussée, suspension, chute à I1 | heurtoir et caténaire sur le décor | `pose`, `facing` |
| C1–C2 | corps dans la boîte, lame peut sortir | garde instantanée | lame au-dessus de la tête ou en biais à I1 | 2 étincelles | `guard` + historique |
| C3–C5 | idem | 9 images de préparation, +6 de feinte intactes ; le verrou dure 3 images quelle que soit la préparation | lame derrière l'épaule ou la hanche à I1 ; la feinte se voit (rail) | aucun compte à rebours | `action`, `action_since`, `guard` |
| C6–C9 | idem | 3 actives, 15 de récupération intactes ; la zone de coup (option) est celle de la spec | coup et récupération à I1 | cordes hors de la zone et grises, sans valeur de jeu | `action`, `attack_level` |
| C10–C12 | idem | fenêtre de 7, 18 et 24 intactes ; signal carré de 4 images, sans rapport avec 7 | lame verticale, déséquilibre, désarmé à I1 | aucun effet ne dit quand la fenêtre se ferme | `action`, `parried_at` |
| C13–C14 | idem | reculs de 120 et 150 px faits par la simulation | garde gardée, récupération à I1 | contre-rails au sol | `blocked_at`, `clashed_at` |
| C15–C16 | impact sans talon | arrêt sur image de 4 intact, effets gelés | impact entier à I1, flash du guide | rien n'est ajouté pendant l'arrêt | `hit_at`, `phase` |
| A1–A4 | corps dans la boîte | neutre de 24 intact | garde exacte | aucun effet pendant `Over` | `phase`, `pose_since` |
