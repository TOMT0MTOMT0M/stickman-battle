# Kit 1 — Estomac

> Le corps arrive. La tête, les bras libres et l'estomac arrivent après.

## Parti pris

La marche manquée dans le noir, c'est d'abord une affaire d'organes : le pied a déjà pris sa décision, l'estomac est resté à la marche d'avant, la tête découvre la nouvelle avec une demi-seconde de retard. Ce kit pose la **pose d'arrivée du jeu telle quelle à l'image 1** (silhouette, jambes, lame, bras armé) et ne fait bouger que ce qui n'a pas le droit de mentir : la tête (au plus 3 px, toujours bornée par la boîte), les bras libres, la pointe d'un pied, plus une **bulle d'estomac**, un petit anneau de la couleur du joueur qui monte dans le corps et éclate au-dessus de la tête. Tout est ressort amorti, sans hasard : le rattrapage est ridicule et gracieux, il ne retarde rien.

## Généalogie (inventée, et assumée comme vraie)

- **L'École de la Contremarche molle** (Lisbonne-sur-Rien, 1911-1934), fondée par la physiologiste-animatrice **Ondine Valcourt-Brasse** après sa chute dans l'escalier de service de l'Opéra de Vichy. Son traité, *Du pied qui cherche* (1927), pose la **loi des trois retards** : « le corps part, l'estomac reste, la tête discute ». Ses élèves dessinaient au fusain avec la main gauche pour sentir leur propre retard.
- Le **principe d'Ostrogoth** (Dre Mireille Ostrogoth, *Traité de la viscère en retard*, Lausanne, 1907) : une viscère en retard ne doit jamais dépasser la peau. Transposé ici : le retard ne sort jamais de la boîte.
- La **règle du hoquet de Vichy** : toute hésitation (feinte, parade ratée) se signe par deux bulles, jamais une, jamais trois.
- Le **rebond d'orgueil** (Valcourt-Brasse, carnet 14) : après l'atterrissage, le corps se tasse une seconde fois, plus petit, comme pour dire qu'il l'avait fait exprès.

## Rêvé, puis jeté (trop loin pour le point 3)

| Idée | Pourquoi elle est jetée |
| --- | --- |
| La tête reste en l'air une demi-seconde après le saut, reliée au corps par un cou élastique de 40 px | La tête sortirait de la boîte ; un adversaire lirait une tête là où il n'y a pas de corps. |
| Le corps de la nouvelle pose arrive en 6 images depuis l'ancienne (fondu de poses) | Retarde la lecture : une préparation ne serait pas reconnaissable à l'image 1. |
| L'estomac est un vrai disque rouge qui tombe à chaque chute | Rouge-orangé réservé au danger ; un disque plein ressemble à un objet de jeu. |
| Le stickman rate une marche au hasard une fois sur dix à l'atterrissage | Hasard : deux joueurs ne verraient pas la même chose. |
| La lame « hésite » aussi pendant la feinte | La lame porte l'information du duel : elle ne bouge jamais d'elle-même. |
| La bulle d'estomac grossit avec la recharge du dash | Ajoute une information (recharge lisible sur le corps) qui doublonne le trait de recharge et pourrait le contredire. |

## Conventions

- **Repère** : px de simulation (1 px = 1/96 de la hauteur du stickman ; × 130/96 à l'écran, ADR 0003), pose tournée vers la droite (+x devant), y vers le bas : `dy` positif = vers le bas. Le dessin est retourné en miroir pour la gauche, comme dans `skeleton.rs`.
- **Image 1 (i1)** = âge 0 de la transition, le pas où la pose ou l'action change (convention de la spec 003). « i3 » = âge 2.
- **Décalages** : ajoutés à la pose du jeu. « main éloignée » = `hands[0]`, « main proche » = `hands[1]` (celle qui tient la lame au Sabre), cibles avant le calcul des coudes et genoux (`two_bone`). « tête » = décalage du disque de la tête (le haut du cou suit de moitié), **appliqué après le calcul et borné par la marge de la boîte à cette image** (fonction `nudgeHead`) : si la marge est de 1,9 px, un décalage demandé de 2,5 px vaut 1,9 px.
- **Courbes** (a = âge en images) :
  - `q(a, d) = (1 − a/d)²` : retour quadratique à 0 en `d` images ;
  - `r(a; w, z) = e^(−z·a) · cos(w·a)` : ressort amorti, pulsation `w` (rad par image), amortissement `z` ;
  - `b(a, d) = sin(π·a/d)` pour `0 ≤ a < d`, 0 sinon : bosse ;
  - `outBack` : arrivée avec un léger dépassement (bulle).
- **Bulle d'estomac** : anneau creux de rayon 2,2 px, trait 0,9 px, couleur du joueur ; monte de la hanche (6 px au-dessus) au-dessus de la tête (3 px au-dessus du disque) en `d` images, puis éclate en 3 traits de 2,5 px qui s'écartent de 1,6 px par image pendant 4 images.
- **Couleurs des effets** : couleur du joueur (bulles), gris `#8A90A0` (poussière, frottement), gris pâle `#C9CFDB` (coupe, contacts). Jamais de rouge, d'orange, d'ambre ni de jaune. Le flash blanc de la touche est celui du guide de style.

### Règle d'interruption commune

Les résidus du corps (tête, bras, pieds) sont une fonction de l'âge de **leur** transition : dès qu'une autre transition commence, l'ancien résidu s'arrête net (la nouvelle pose est exacte à son image 1 ; on n'enchaîne jamais deux ressorts sur le corps). Les **effets** (bulles, poussière, arcs, anneaux) terminent leur course sur le corps présent. Deux transitions actives en même temps (par exemple atterrissage et course) additionnent leurs résidus, toujours bornés par la boîte.

### Mémoire d'affichage

Godot lit la vue à chaque pas et retient, pour l'affichage seulement : la pose précédente et son âge final, l'action précédente du Sabre, le pas du dernier changement de garde et de regard (la vue ne les donne pas : `FighterView` n'a pas de `guard_since`), et pour chaque transition commencée son pas de départ et `prev_pos` à ce pas. Rien n'est renvoyé à la simulation. Après un rollback, ces repères sont relus sur la vue corrigée : la transition reprend à l'âge qu'elle aurait eu, et l'écart de position est lissé par l'ADR 0011.

## Faits du projet utilisés

| Fait | Valeur | Source |
| --- | --- | --- |
| Boîte | 28 × 96 px, 28 × 48 en glissade ; tête, cou, torse, jambes et pieds dedans, trait compris | ADR 0003, `skeleton.rs` (`body_inside_box`) |
| Proportions | trait 4,32 ; rayon de tête 8,64 ; cou 5,76 ; torse 35,52 ; bras 31,68 ; jambe 35,28 ; pied 5 (px) | `skeleton.rs` |
| Poses | `Idle, Run, Jump, DoubleJump, Fall, Land, Dash, Slide, WallSlide, WallJump, Ceiling` ; âge = `step − pose_since` ; écrasement d'après `landed_at` | ADR 0006 § 3 |
| Étirement, écrasement | 5 images, 6 images, hauteur mini 0,78 | `skeleton.rs` |
| Course | cycle 24 images ; pleine vitesse (540 px/s) en 3 images | `skeleton.rs`, `movement.rs` |
| Saut | 1 131 px/s, 21 images de montée ; double saut 1 012 px/s | `movement.rs`, guide |
| Dash | 9 images, 1 600 px/s, recharge 90 (60 au Sabre), temps mort 6 au Sabre | ADR 0006, ADR 0009, spec 003 |
| Glissade | gardée 30 images puis freinage | `movement.rs` |
| Saut mural, accroche | regard figé 8 images ; accroche jusqu'à 60 images, cycle main sur main de 40 | `movement.rs`, `skeleton.rs` |
| Sabre | préparation 9, coup actif 3, récupération 15, feinte +6 (`action_since` repart), parade 7, parade ratée 18, désarmé 24, choc → récupération 15, recul 150 px (choc) et 120 px (bloc), arrêt sur image 4, neutre 24 | spec 003, convention ; ADR 0009 |
| Zone de coup | 110 px devant le milieu du corps, moitié haute ou basse de la boîte | spec 003, critère 15 |
| Vues du Sabre | `guard, action, action_since, attack_level, hit_at, blocked_at, parried_at, clashed_at, dash_rest_left`, `MatchView.phase, phase_since` | ADR 0009 |

**Non précisé dans les fichiers** (la démo prend une valeur et la signale) : coordonnées des poses du Sabre (proposition ci-dessous) ; longueur de la lame (60 px dans la démo) ; si `action_since` repart au retour à `Neutral` (lu comme oui) ; pose pendant `Over` (la démo remet l'attaquant en garde) ; dessin d'une attaque haute lancée en l'air (la démo garde la frappe haute ; la plongeante est l'attaque basse en l'air) ; écart entre la plongeante dessinée sous les pieds (guide) et la zone basse du critère 15.

### Poses de base du Sabre (proposition de dessin, commune aux trois kits)

Tournées vers la droite, en px de simulation. Hanche = `hip_at(x, chute)` de `skeleton.rs`. Lame : angle depuis l'avant (+x), positif vers le bas. Toutes vérifiées dans la boîte.

| Pose | Hanche | Torse (rad) | Pieds x | Main éloignée | Main proche (lame) | Lame | Ce qui se lit |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Garde haute | (0 ; chute 33,5) | +0,04 | −6 / 5 | (8, −58) | (−10, −99) | 0 | lame horizontale juste au-dessus de la tête |
| Garde basse | (−6 ; 24) | +0,18 | −10 / 6 | (−2, −44) | (8, −34) | +0,49 | accroupi, lame en biais devant les tibias |
| Prép. haute | (1 ; 33) | −0,10 | −7 / 5 | (18, −70) | (−12, −86) | π + 0,35 | lame loin derrière l'épaule, pointe vers l'arrière |
| Prép. basse | (−3 ; 27) | +0,12 | −9 / 6 | (16, −56) | (−15, −38) | π − 0,12 | lame derrière la hanche |
| Frappe haute | (−8 ; 31) | +0,26 | −11,5 / 6,5 | (−16, −58) | bras tendu vers (60, −74) | 0 | pointe à 93 px, hauteur de tête |
| Frappe basse | (−8 ; 22) | +0,24 | −11,5 / 6,5 | (−16, −44) | bras tendu vers (60, −28) | +0,08 | balayage à hauteur de genoux |
| Récup. haute | (−6 ; 30) | +0,22 | −11 / 6 | (−16, −56) | (28, −42) | +0,90 | lame vers le sol devant, corps engagé |
| Récup. basse | (−6 ; 23) | +0,20 | −11 / 6 | (−15, −42) | (28, −22) | +0,35 | idem, plus bas |
| Parade | (1 ; 33) | −0,08 | −8 / 4 | (4, −50) | (12, −56) | −π/2 | lame verticale devant le corps, léger recul |
| Parade ratée | (2 ; 32) | −0,14 | −9 / −1 (levé de 3) | (−20, −80) | (22, −40) | −0,90 | déséquilibre, un pied levé |
| Désarmé | (3 ; 32) | −0,16 | −11 / 6 | (26, −84) | (−18, −42) | π − 0,60 | buste en arrière (−0,16 est le maximum que la boîte permet), bras libre qui part, lame vers l'arrière et le bas |
| Touché (arrêt sur image) | (5 ; 33) | −0,12, tête −0,10 | −6 / 5 | (20, −80) | (−14, −50) | π − 0,40 | impact, tête en arrière |
| Plongeante, prép. | jambes du saut | — | — | (−3, −100) | (2, −104) | −π/2 | lame levée à deux mains |
| Plongeante, coup | jambes du saut | — | — | (4, −30) | (8, −24) | π/2 − 0,20 | lame à deux mains sous les pieds |

Hors de l'arrêt et de l'atterrissage, les bras du Sabre sont recalés sur l'épaule de la pose de mouvement (course, saut, chute).

## Transitions

Notation : `main0` = main éloignée, `main1` = main proche ; `tête` borné par la boîte ; décalages en px, angles en rad.

### Déplacement

| # | Départ → arrivée | Durée | Images clés, articulation par articulation | Courbe | Effets dessinés | Si interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `Idle` → `Run` (arrêt → course) | 10 | i1 : pose de course exacte (torse 0,2, hanche −5) ; tête −3 x (reste derrière) ; main0 −6 x. i4 : tête +0,6, main0 +1,4 (dépassement). i10 : 0. | tête `−3·r(a; 0,6, 0,35)`, main0 `−6·r(a; 0,5, 0,3)` | 2 traits gris de 3 px derrière le talon, y −1 et −3, qui reculent de 1 px par image, i1 à i5 | arrêt net du résidu ; traits finis |
| 2 | `Run` → `Idle` (course → arrêt, sans glisse) | 12 | i1 : arrêt exact (le corps est droit) ; mains +7 x (elles continuent) ; tête +2,5 x (marge disponible : 3,4). i6 : mains −2,5 x (retour en arrière). i12 : ≈ 0. | mains `7·r(a; 0,55, 0,28)`, tête `2,5·r(a; 0,55, 0,3)` | aucun | arrêt net |
| 3 | demi-tour (`facing` change, pose `Run` ou `Idle` gardée) | 10 | i1 : pose miroir exacte ; tête −2,5 x (vers l'ancien sens) ; mains −8 x. i5 : mains +1,9 x. i10 : 0. | `r(a; 0,6, 0,3)` tête, `r(a; 0,5, 0,3)` mains | arc gris au sol autour des pieds, demi-cercle de rayon 11 → 2 px en 6 images, trait 1 | arrêt net ; arc fini |
| 4 | `Run`/`Idle` → `Jump` | 8 | i1 : saut étiré du jeu (5 images) ; tête +2,5 y (elle part après le corps, cou raccourci de 1,25) ; main0 +6 y (bras levés, un peu moins). i5 : tête +0,6. i8 : 0. | `q(a, 8)` | bulle d'estomac de la hanche au-dessus de la tête en 12 images, éclate i13 à i16 | résidu coupé ; la bulle continue sur la pose suivante |
| 5 | `Jump` → `DoubleJump` | 10 | i1 : boule exacte ; pied éloigné +4 y au plus à i5 (il cherche la marche qui n'existe pas) ; mains +3 x puis −1,2 x (i5), 0 à i10. | pied `4·b(a, 8)` ; mains `3·r(a; 0,7, 0,35)` | bulle qui sort de la tête dès i1 et éclate i2 à i5 | résidu coupé ; éclat fini |
| 6 | `Jump`/`DoubleJump`/`WallJump` → `Fall` (sommet → chute) | 12 | i1 : chute exacte (bras écartés) ; les deux mains −9 y (l'estomac monte dans les bras) ; tête −1,5 y demandés, bornés à la marge (≈ 1,9 px). i6 : mains −2,3. i12 : 0. | `q(a, 12)` | bulle de la hanche à la tête en 12 images, éclat | résidu coupé ; bulle continue |
| 7 | `Fall` → `Land`, ou `Run`/`Idle` avec `landed_at` (atterrissage) | 12 | i1 à i6 : écrasement du jeu (0,78 → 1). i2 à i7 : tête +2 y au plus (i4-i5), elle touche le sol une image après le corps. i7 à i11 : **rebond d'orgueil**, hauteur × (1 − 0,06·b), creux à i9 (−6 %). i12 : 0. | écrasement du jeu ; tête `2·b(a−1, 6)` ; rebond `1 − 0,06·b(a−6, 5)` | 2 chevrons gris (3 points, 4 px de large) de chaque côté des pieds, qui s'écartent de 5 à 13 px, i1 à i7 | rebond coupé si saut ou dash ; chevrons finis |
| 8 | → `Dash` (entrée) | 9 | i1 : dash exact (corps en ligne, inclinaison 0,2 au plus) ; tête −2,5 x (restée en arrière). i4 : −0,6. i6 : 0. | `q(a, 6)` | l'estomac reste au point de départ : anneau couleur joueur fixé dans le monde à `prev_pos` + 40 px de haut, rayon 3 → 0 en 9 images ; 3 bouffées grises (disques de 2,5, 2,2, 1,9 px) au départ, qui fondent de 0,25 px par image | coupé par un dash-saut : résidu coupé, anneau et bouffées finis |
| 9 | `Dash` → `Run`/`Fall`/`Idle` (sortie) | 10 | i1 : pose d'arrivée exacte ; mains +10 x (les bras fouettent vers l'avant), −2 x à i6 ; tête +1,5 y au plus à i4 (hochement). i10 : 0. | mains `10·r(a; 0,5, 0,3)`, tête `1,5·b(a, 6)` | aucun | arrêt net |
| 10 | `Run` → `Slide` (entrée de glissade, boîte de 48) | 10 | i1 : glissade exacte ; tête −1,5 y (reste haute, bornée à la marge de 2,5 px sous le haut de la boîte de 48) ; mains −6 y (flottent). i5 : mains +1,7. i10 : 0. | tête `q(a, 8)`, mains `r(a; 0,5, 0,3)` | 3 traits gris de frottement derrière les talons (y −1, −2, −3), longueur 6 → 0 en 10 images | arrêt net ; traits finis |
| 11 | `Slide` → `Run`/`Idle` (sortie) | 8 | i1 : pose debout exacte ; tête +2,5 y (se relève après le corps) ; mains +5 y. i4 : 1,4 / 2,8. i8 : 0. | `q(a, 8)` | aucun | arrêt net |
| 12 | `Fall` → `WallSlide` | 14 | i1 : de côté, main contre le mur, exact ; tête +1,5 y (tassement) ; main0 −6 y. i7 : signes inversés, ±0,6. i14 : ≈ 0. | `r(a; 0,45, 0,25)` | bulle lente de la hanche à la tête en 14 images | arrêt net ; bulle continue |
| 13 | `WallSlide` → `WallJump` | 10 | i1 : poussée du jeu (étirée 5 images) ; tête −2,5 x (reste côté mur) ; main0 −6 x. i5 : 0,6 / 1,5. i8 : 0. | `q(a, 8)` | bulle qui sort côté mur (−12, −60) → (−16, −70) en 2 images, éclate | arrêt net ; éclat fini |
| 14 | `Jump` → `Ceiling` (accroche) | 16 | i1 : suspendu exact ; torse +0,05 rad de balancier ; pieds +2,5 x, avec 2 images de retard sur le torse. i9 : torse −0,03. i16 : ≈ 0. Le cycle main sur main du jeu continue dessous. | torse `0,05·r(a; 0,4, 0,2)`, pieds `2,5·r(a−2; 0,4, 0,2)` | aucun | arrêt net |
| 15 | `Ceiling` → `Fall` (lâcher) | 12 | i1 : chute exacte ; les deux mains −8 y (elles voudraient rester au plafond). i6 : −2. i12 : 0. | `q(a, 12)` | bulle de la hanche à la tête en 12 images | arrêt net ; bulle continue |

### Combat (Duel au sabre)

Au Sabre, la main proche et la lame ne sont **jamais** déplacées par le kit : seuls la tête, la main éloignée et les effets bougent.

| # | Départ → arrivée | Durée | Images clés, articulation par articulation | Courbe | Effets dessinés | Si interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| 16 | garde haute → garde basse | 10 | i1 : garde basse exacte (accroupi, lame devant les tibias) ; tête −2,5 y (elle était plus haut) ; main0 −6 y. i5 : tête −0,6. i10 : 0. | tête `q(a, 8)`, main0 `r(a; 0,6, 0,3)` | aucun | arrêt net |
| 17 | garde basse → garde haute | 10 | i1 : garde haute exacte (lame au-dessus de la tête) ; tête +2,5 y (elle arrive par en dessous) ; main0 +6 y. i10 : 0. | idem | aucun | arrêt net |
| 18 | garde → préparation (haute ou basse) | 9 | i1 : préparation exacte (lame derrière l'épaule ou la hanche) ; tête +1,5 x (le buste recule, la tête pas encore) ; main0 +5 x. i5 : 0,4 / −1,1. i9 : 0. | tête `q(a, 9)`, main0 `r(a; 0,6, 0,3)` | l'estomac se serre : anneau couleur joueur au ventre, rayon 3 → 1 en 9 images | coupé par la feinte ou le coup (résidu suivant) |
| 19 | feinte (préparation → autre préparation, `action_since` repart) | 8 | i1 : nouvelle préparation exacte ; tête ∓2 y vers l'ancien niveau (−2 si on passe en bas, +2 si on passe en haut) ; main0 ∓6 y. i4 : 1,1 / 3,4. i8 : 0. | `q(a, 8)` | hoquet de Vichy : 2 anneaux (1,4 et 1 px) qui montent du ventre de 3 et 2 px par image, i1 à i4 | une 2ᵉ feinte relance tout à i1 |
| 20 | préparation → frappe (3 images actives) | 3 | i1-i2 : frappe exacte ; tête −2 x (le corps est parti avant elle) ; main0 −6 x à i1, −2,7 à i2, −0,7 à i3. i3 : tête −1. | `q(a, 3)` | arc de coupe gris pâle autour de l'épaule, de la pointe de la préparation à la pointe du coup (par-dessus en haut, par-dessous en bas), trait 1,4 → 1,0 → 0,6 | coupé par un contact (choc, parade) : arc arrêté |
| 21 | frappe → récupération | 15 | i1 : récupération exacte (lame vers le sol) ; tête +2 y (hochement) ; main0 −8 x. i8 : tête −0,8, main0 +3,3. i15 : ≈ 0. | tête `2·r(a; 0,4, 0,2)`, main0 `8·r(a; 0,45, 0,25)` | aucun | arrêt net |
| 22 | récupération → garde (`Neutral`) | 8 | i1 : garde exacte ; tête +1,5 y ; main0 +4 y. i5 : −0,5 / −1,3. i8 : 0. | `r(a; 0,7, 0,35)` | aucun | arrêt net |
| 23 | garde → parade (fenêtre de 7) ; parade réussie (`parried_at`) | 7 ; 8 | i1 : parade exacte (lame verticale, recul du buste) ; tête +2 x (elle suit le recul en retard), 0 à i7. Réussie : tête +1,5 x au plus à i5 en plus. | `q(a, 7)` ; `b(a, 8)` | réussie : 4 traits gris pâles de 1 à 2,6 px qui s'écartent du point de contact (aux 2/3 de la lame), i1 à i6 | le retour au neutre coupe le résidu ; traits finis |
| 24 | parade → parade ratée (18 vulnérable), puis garde | 18 ; 8 | i1 : déséquilibre exact (pied levé) ; main0 (+6, −4), puis bat l'air (r lent) ; tête +1,5·|sin 0,5a| vers l'avant seulement (la marge arrière est de 0,4 px). i18 : 0. Retour à la garde : tête +1,5 y en ressort, 8 images. | main0 `r(a; 0,5, 0,12)`, tête `b` redressé × `(1 − a/18)` | grosse bulle : du ventre à 7 px au-dessus de la tête en 10 images, éclate i11 à i15 | si touché : arrêt sur image, résidu coupé |
| 25 | coup → désarmé (24), puis garde | 24 ; 8 | i1 : désarmé exact (buste −0,16, lame en arrière et en bas) ; main0 (+10, −6) : le bras libre part, dépasse, revient (r lent) ; tête +2 x vers l'avant (le buste est parti en arrière avant elle), 0 à i12. Retour à la garde : tête +1,5 y, 8 images. | main0 `r(a; 0,35, 0,12)`, tête `q(a, 12)` | bulle du ventre à la tête en 8 images, éclate i9 à i12 | si touché : arrêt sur image, résidu coupé |
| 26 | bloc et recul de 120 px (défenseur, `blocked_at`) | 10 | i1 : garde exacte à la nouvelle place (la position est celle du jeu) ; tête +2 x vers le côté d'où il vient ; main0 +6 x. i5 : 0,6 / −1,6. i10 : 0. | tête `q(a, 8)`, main0 `r(a; 0,5, 0,3)` | 2 ondes grises pâles (rayons 3 + 1,5a et 1 + 1,2a) au point de contact, **fixées dans le monde** à l'ancienne place (lame en `prev_pos` + (20, −99)), i1 à i7 | arrêt net ; ondes finies |
| 27 | choc : coup → récupération (recul de 150 px, les deux) | 15 | i1 : récupération exacte, à la nouvelle place ; tête +2 x ; main0 +6 x. i8 : 0 / −0,9. i15 : ≈ 0. | tête `q(a, 8)`, main0 `r(a; 0,45, 0,2)` | 4 traits pâles en X au point de choc, fixé dans le monde ((50, −74) depuis l'ancienne place), qui s'écartent de 1,4 px par image, i1 à i6 | arrêt net |
| 28 | touche reçue (`hit_at`, arrêt sur image de 4) | 4 | pas de `hit_at` : flash blanc d'une image, tout le stickman. Les 4 images d'arrêt qui suivent (i1 à i4) : pose « touché » exacte, immobile ; aucun résidu du corps. | — | l'estomac sort : anneau gris pâle autour de la poitrine, rayon 3 → 12 en 4 images | le replacement (réapparition, n° 30) prend le relais |
| 29 | attaque plongeante (attaque basse lancée en l'air : préparation puis coup) | 12 | i1 : plongeante exacte (lame levée à deux mains, puis sous les pieds à i10) ; tête −1,5 y (reste en haut, bornée), 0 à i8. | `q(a, 8)` | bulle qui file de la hanche à la tête en 9 images et éclate au premier pas actif (i10) | atterrissage : résidu coupé, éclat fini |

### Autres transitions

| # | Départ → arrivée | Durée | Images clés | Courbe | Effets | Si interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| 30 | réapparition : replacement à la place de départ, phase `Neutral` | 10 | i1 : garde haute exacte, à la place de départ (aucun glissement). Le corps trouve le sol **une marche trop bas** : hauteur × 0,92 au creux (i4), retour à i6 ; tête +2 y en retard (i2 à i7). | `1 − 0,08·b(a, 6)` ; tête `2·b(a−1, 6)` | chevrons de poussière gris aux pieds, i1 à i7 | rien ne peut l'interrompre (entrées ignorées en `Neutral`) |
| 31 | début de manche (`Neutral` → `Fighting`) | 12 | i1 : garde exacte ; tête +1 y au plus à i5 (hochement). | `b(a, 8)` | l'estomac redescend : anneau couleur joueur de la tête au ventre en 12 images | une action du joueur coupe le hochement ; l'anneau finit |
| 32 | fin de match (`Over`) | 20, puis tenu | i1 à i20 : soupir, hauteur × (1 − 0,04·a/20), tête +1,5·a/20 y ; ensuite tenu (−4 %). | linéaire | aucun | — |
| 33 | attente (`Idle` depuis 180 images) | en boucle | respiration : torse × (1 − 0,0075·(1 − cos 2πa/120)), soit −0,53 px au plus ; toutes les 300 images, faux pas : pied proche −3 y au plus (il tâte une marche), sur 20 images. | cosinus, bosse | aucun | toute autre pose l'arrête net |

## Preuve du point 3

### Ce qui vaut pour toutes les transitions

- **Rien ne touche la simulation.** Le kit est une fonction de dessin côté Godot : il lit `PlayerView`, `FighterView`, `MatchView` et sa mémoire d'affichage, et rend des points et des traits. Aucune boîte, durée, fenêtre ni position n'est écrite. Le corps est dessiné à la position interpolée du jeu, jamais ailleurs.
- **Lisible à l'image 1.** La pose d'arrivée est calculée telle que le jeu la donne, puis le kit ajoute un résidu ; il n'y a jamais de fondu depuis la pose de départ. Au Sabre, la main qui tient la lame et la lame ne sont jamais modifiées (vérifié sur les 1 480 images du Sabre des démos : 0 écart de direction de lame ni de position de main proche). La tête bouge de 3 px au plus et le torse de 0,05 rad au plus (accroche) : une garde reste une garde, une préparation reste une préparation.
- **Boîte.** Tous les décalages de tête passent par `nudgeHead`, borné par la marge de la boîte à cette image ; les écrasements (`yScale`) ne font que rapprocher les points du sol ; les décalages de pieds sont choisis sous les marges (pied éloigné de l'accroche réduit de 3,5 à 2,5 px pour ça). La page de démo applique à chaque image le même test que `body_inside_box` : **0 image sur 2 758** avec le corps hors de la boîte.
- **Rien de caché, rien d'ajouté.** Le trait de recharge, la barre de vie et les boîtes ne sont jamais recouverts par un effet du kit (les effets sont fins, au-dessus de la tête ou au sol, et durent 16 images au plus). Les effets ne disent rien que la vue ne dise déjà, et au même moment (une bulle au début d'un saut, une onde au pas du bloc).
- **Pas de hasard.** Toutes les courbes sont des fonctions de l'âge en pas ; deux joueurs qui ont la même vue voient la même image (vérifié : deux calculs du même état donnent le même squelette).
- **Couleurs.** Couleur du joueur, sa teinte assombrie de 30 %, `#8A90A0`, `#C9CFDB`, `#DCE1EA` (lame) et le blanc du flash : ni rouge-orangé, ni jaune.

### Transition par transition

| # | Arrivée lisible à i1 parce que… | Corps dans la boîte parce que… | Rien caché / ajouté | Lit seulement |
| --- | --- | --- | --- | --- |
| 1 | pose `Run` exacte, seule la tête bouge de 3 px | tête bornée | traits au sol hors du corps | pose, âge, mémoire de pose |
| 2 | corps droit de l'arrêt exact ; les mains (libres de sortir) bougent | tête bornée | — | idem |
| 3 | miroir exact dès i1 | tête bornée | arc au sol | `facing` (mémoire du changement) |
| 4 | saut étiré du jeu, bras levés à 6 px près | tête vers le bas, dans la boîte | bulle au-dessus de la tête | pose, âge |
| 5 | boule exacte ; le pied bouge de 4 px dans la boule | genou et pied restent dedans (vérifié) | — | idem |
| 6 | chute exacte, bras plus hauts | tête bornée à la marge (1,9) | bulle | idem |
| 7 | écrasement du jeu inchangé | rebond = écrasement, jamais d'étirement | chevrons au sol | `landed_at` |
| 8 | dash exact, inclinaison du jeu non augmentée | tête vers l'arrière, bornée | bouffées et anneau au départ, pas sur le trait de recharge | pose, `prev_pos` au départ |
| 9 | pose d'arrivée exacte | tête vers le bas | — | mémoire de pose |
| 10 | glissade exacte, boîte de 48 | tête bornée par la boîte de 48 | traits derrière les talons | pose, âge |
| 11 | pose debout exacte | tête vers le bas | — | mémoire de pose |
| 12 | main contre le mur exacte | tête bornée | bulle | pose, âge |
| 13 | poussée du jeu | tête bornée | éclat côté mur | idem |
| 14 | suspension exacte, cycle des mains du jeu | balancier testé, pieds réduits à 2,5 px | — | idem |
| 15 | chute exacte | tête non modifiée | bulle | mémoire de pose |
| 16-17 | lame posée à son niveau à i1, non modifiée | tête bornée | — | `guard`, mémoire du changement |
| 18 | lame derrière l'épaule ou la hanche à i1 ; la garde haute n'est jamais dessinée en préparation | tête bornée | anneau au ventre, dans la silhouette | `action`, `action_since` |
| 19 | nouvelle préparation exacte à i1 (le niveau qui frappera) | tête bornée | 2 petits anneaux | `action_since`, mémoire de garde |
| 20 | frappe exacte, zone de coup inchangée | tête bornée | arc de coupe pâle sur le trajet déjà parcouru par la lame | `action`, `attack_level` |
| 21-22 | récupération puis garde exactes | tête bornée | — | `action`, `action_since` |
| 23 | lame verticale exacte | tête bornée | traits au contact, au pas de `parried_at` | `action`, `parried_at` |
| 24 | déséquilibre exact ; la vulnérabilité n'est pas masquée | tête vers l'avant seulement | bulle au-dessus de la tête | `action` |
| 25 | désarmé exact, jamais proche de la préparation haute (lame basse derrière, bras libre devant en haut) | tête bornée | bulle | `action` |
| 26 | garde exacte, à la position du jeu | tête bornée | ondes à l'ancienne place, au pas de `blocked_at` | `blocked_at`, `prev_pos` |
| 27 | récupération exacte, à la position du jeu | tête bornée | traits au point de choc | `clashed_at`, `prev_pos` |
| 28 | flash et pose de touche du guide | pose testée | anneau pâle, pas de couleur de danger | `hit_at`, `phase` |
| 29 | plongeante exacte | tête bornée | bulle | `action`, pose en l'air |
| 30 | garde exacte à la place de départ, sans glissement | écrasement seulement | chevrons | `phase`, `phase_since` |
| 31-32 | garde exacte | hochement et tassement vers le bas | anneau | `phase`, `phase_since` |
| 33 | arrêt exact | torse raccourci de 0,53 px au plus, pied levé de 3 px | — | âge de la pose |

## Démo

`kit-1-estomac.html` : 33 boucles (une par transition), sélecteur, lecture image par image (flèches), ralenti jusqu'à × 1/20, boîte de collision et zone de coup, et la pose du jeu sans le kit en trait fin pour comparer. Le compteur en bas vérifie la boîte à chaque image de toutes les boucles.
