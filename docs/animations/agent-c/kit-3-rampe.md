# Kit 3 — Rampe

> Dans le noir, la main arrive avant la lumière.

## Parti pris

Quand la marche manque, on ne regarde pas : on **attrape**. Ce kit raconte les transitions par le toucher. Le corps est celui du jeu, sauf deux libertés minuscules et bornées par la boîte (la pointe des pieds qui sonde, une inclinaison de tête de 0,05 rad au plus). Tout le reste passe par la **main libre** et par des **traces de contact** :

- **La main-ancre** : au début d'une transition, la main libre reste accrochée au point du monde où elle était, comme à une rampe que personne ne voit. Le corps s'en va, le bras s'étire jusqu'à sa longueur (31,68 px), puis la main **lâche** et revient à la pose du jeu en 3 images avec un léger dépassement. Au lâcher, un **décroché** : trois petits traits pâles au point quitté.
- **Le pied qui cherche** : en l'air, la pointe du pied (le petit trait de 5 px) s'incline vers le bas, jusqu'à toucher le bord de la boîte et jamais au-delà ; elle se repose en 2 images à l'atterrissage.
- **Le braille** : chaque contact (pied au sol, main au mur ou au plafond, lame contre lame) laisse une cellule de braille grise de 2 × 3 points. Les lettres écrivent le mot M-A-R-C-H-E, une lettre par contact, choisie par le numéro du pas où le contact a lieu (même lettre pour les deux joueurs).

## Généalogie (inventée, et assumée comme vraie)

- **L'Atelier des Aveugles de Nantes-Haut** (1946-1961), où la chorégraphe **Isaure Pelléas** faisait animer des danseurs les yeux bandés, en ne dessinant que ce que leurs mains touchaient. Son traité, *La Main d'avance* (1952), commence par : « Le corps tombe ; la main, elle, reste polie. »
- **Le principe de l'ancre d'Héron**, que Pelléas attribuait sans preuve à Héron d'Alexandrie : une main qui tient quelque chose reste immobile dans le monde, pas dans le corps.
- **La règle de la rampe absente** : on ne dessine jamais la rampe, seulement la main qui la tient. (Dessiner la rampe, c'est mentir sur le décor.)
- **La loi du décroché** : une main ne lâche jamais en silence ; elle signe trois traits.
- **L'orthographe des pas** : Pelléas faisait graver dans les marches de son atelier, en braille, le mot que les pieds écrivaient en les touchant. Le mot était toujours MARCHE ; on prétend qu'à la fin de sa vie elle en avait compté six mille.

## Rêvé, puis jeté (trop loin pour le point 3)

| Idée | Pourquoi elle est jetée |
| --- | --- |
| Dessiner la rampe (une barre grise qui apparaît à chaque transition) | Ressemble à une surface ou à un appui : règle du décor du guide. |
| Les pieds aussi ancrés dans le monde (le pied reste sur la marche quand le corps part) | Les jambes sortiraient de la boîte. |
| La main libre qui attrape l'adversaire au choc | Dessine un contact qui n'existe pas dans le jeu (les stickmen se traversent). |
| La lame reste ancrée un instant après la parade | La lame porte la garde : elle ne bouge jamais d'elle-même. |
| La pointe du pied plonge sous le sol pour « trouver » la marche | Sort de la boîte par le bas. |
| Le braille écrit le temps de recharge du dash | Information en plus, cachée dans un motif : interdit. |
| Une lettre de braille tirée au hasard | Hasard : deux joueurs verraient deux lettres. |

## Conventions

Mêmes conventions que le kit 1 (repère, i1 = âge 0, `main0` éloignée, `main1` proche, poses de base du Sabre : voir `kit-1-estomac.md`, « Poses de base du Sabre »). En plus :

- **Ancre** `[main, tenue T]` : pendant `T` images, la cible de la main est le point du monde où elle se trouvait à la dernière image de la pose de départ (pose recalculée, posée à `prev_pos` du pas de départ), ramené dans le repère du corps à chaque pas ; le calcul du coude (`two_bone`) ramène la main à la longueur du bras, qui se tend vers le point s'il est trop loin. Puis lâcher en 3 images : cible = pose du jeu × `outBack((a − T + 1)/3)` (dépassement d'environ 10 %), et décroché au point quitté pendant 4 images (3 traits de 1,5 → 4,5 px, gris pâle).
- **Geste** `[main, x, y, entrée, tenue, sortie]` : la main va vers le point local (x, y) en `entrée` images (linéaire), y reste `tenue` images, revient en `sortie` images.
- **Sonde du pied** θ (rad, positif vers le bas) : la pointe passe de `(5, 0)` à `(5·cos θ, 5·sin θ)` depuis la cheville, avec θ borné par `asin((−2,16 − cheville.y)/5)` : la pointe ne descend jamais sous le bas de la boîte, trait compris.
- **Tête qui écoute** : inclinaison du cou et de la tête `headLean` + ε, |ε| ≤ 0,05 rad (la tête bouge de 0,7 px au plus).
- **Cellule de braille** : points de 0,75 px de rayon espacés de 2,4 px ; l'encre monte en 2 images, tient `L` images, les points rapetissent en 3 images. Gris `#8A90A0` (gris pâle `#C9CFDB` pour les contacts de lames). Lettre : `MARCHE[pas de départ mod 6]`.
- Au Sabre, seule la main éloignée s'ancre ou fait un geste ; la main proche et la lame ne bougent jamais.

### Règle d'interruption commune

Une nouvelle transition **lâche** toute ancre en cours au pas même (la main repart vers la pose, le décroché est signé à l'ancien point) ; la nouvelle transition peut ensuite poser sa propre ancre. Les sondes de pied suivent la pose en cours (une sonde s'arrête quand sa pose change, sauf l'atterrissage qui la repose en 2 images). Les cellules de braille sont posées dans le monde et finissent leur vie quoi qu'il arrive.

### Mémoire d'affichage

Comme le kit 1, plus `prev_pos` au pas de départ de chaque transition (pour l'ancre et le braille). Le point d'ancre est recalculé à partir de l'état présent et de ce repère : après un rollback, il est relu sur la vue corrigée.

## Faits du projet utilisés

Ceux du kit 1 (boîte, proportions dont bras 31,68 px et pied 5 px, poses, durées du kit et du Sabre, zone de coup, vues). **Non précisé dans les fichiers** : idem kit 1.

## Transitions

### Déplacement

| # | Départ → arrivée | Durée | Images clés, articulation par articulation | Courbe | Effets dessinés | Si interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `Idle` → `Run` | 4 + 3 | i1 : course exacte ; main0 ancrée là où elle pendait à l'arrêt ; le corps accélère (180, 360, 540 px/s) et le bras s'étire derrière. i5 à i7 : lâcher, la main reprend le balancier de course. | ancre puis `outBack` 3 images | décroché à i5-i8 | lâcher immédiat, décroché |
| 2 | `Run` → `Idle` | 9 | i1-i2 : arrêt exact ; main1 va vers (16, −52), devant à hauteur de hanche (elle attrape la rampe). i3-i6 : tenue. i7-i9 : retour. | linéaire | une lettre de braille sous les pieds, à (2, +3), 10 images | geste coupé |
| 3 | demi-tour | 5 + 3 | i1 : miroir exact ; main0 ancrée à son ancienne place (de l'autre côté) : le bras croise le corps. i6-i8 : lâcher. | ancre | décroché à l'ancienne place | lâcher immédiat |
| 4 | `Run`/`Idle` → `Jump` | 3 + 3 ; sonde 6 | i1 : saut étiré du jeu ; main0 ancrée en bas (le corps monte à 1 131 px/s : bras tendu vers le sol dès i2). Pointes des deux pieds θ = 0,8 → 0 en 6 images (bornées : à i1, pied à la cheville, θ réel ≈ 0). i4-i6 : lâcher. | ancre ; sonde `0,8·q(a, 6)` | décroché au point d'appel | idem |
| 5 | `Jump` → `DoubleJump` | 6 ; braille 12 | i1 : boule exacte ; pointes θ 0,6 pendant 6 images (le pied pousse sur une marche qui n'existe pas). | constant | cellule de braille **en l'air**, fixée à 30 px au-dessus du point de départ (là où les pieds ont poussé), 12 images | sonde coupée ; braille fini |
| 6 | → `Fall` (sommet → chute) | toute la chute | i1 : chute exacte ; pointe du pied éloigné θ = 0,9·a/8, du pied proche avec 2 images de retard (bornées par la boîte) ; tête qui écoute +0,05·a/6 (vers le bas) ; main0 tâtonne : +3·sin(2πa/12) en y. | linéaire puis tenu ; sinus de 12 images | aucun | coupée par l'atterrissage (n° 7) ou une autre pose |
| 7 | → `Land`/`Run` avec `landed_at` | 2 ; braille 10 | i1 : écrasement du jeu ; pointes à θ 0,45 ; i2 : 0 (les pieds se reposent). | linéaire | 2 lettres consécutives du mot sous les pieds, à (−4, +3) et (6, +3) depuis le point d'atterrissage, 10 images | braille fini |
| 8 | → `Dash` | 3 + 3 | i1 : dash exact (bras en arrière) ; main0 ancrée au départ : à 1 600 px/s le bras est tendu dès i2. i4-i6 : lâcher vers la pose du dash. | ancre | décroché **au point de départ**, 4 images | idem |
| 9 | `Dash` → sortie | 7 | i1 : pose d'arrivée exacte ; main1 vers (22, −60) en 1 image (elle rattrape la rampe devant), tenue 3, retour 3. | linéaire | aucun | geste coupé |
| 10 | `Run` → `Slide` | toute la glissade | i1 : glissade exacte (boîte de 48) ; main0 posée au sol derrière, en (−9, −1,5), et y reste. | tenu | des points de braille au sol aux places passées de la main, un tous les 4 images, 4 au plus (fixés dans le monde) | la sortie (n° 11) prend le relais |
| 11 | `Slide` → `Run`/`Idle` | 3 + 3 ; braille 8 | i1 : pose debout exacte ; main0 ancrée au dernier point de contact au sol (elle pousse), tendue vers le bas. i4-i6 : lâcher. | ancre | lettre de braille au point de poussée (−9, −1), 8 images ; décroché | idem |
| 12 | `Fall` → `WallSlide` | toute la glissade | i1 : main contre le mur exacte ; pointes θ 0,7 (cherchent la marche sous lui). | tenu | colonne de points fixes sur le mur au-dessus de la main, tous les 6 px du monde sur 30 px, rayon 1 → 0,2 en montant : la main laisse son braille en descendant | coupée par le saut mural |
| 13 | `WallSlide` → `WallJump` | 3 + 3 ; braille 12 | i1 : poussée du jeu ; main0 ancrée au mur (bras tendu vers lui) ; i4-i6 : lâcher. | ancre | lettre de braille sur le mur au point de poussée (16, −40), 12 images ; décroché | idem |
| 14 | `Jump` → `Ceiling` | toute l'accroche | i1 : suspension exacte (cycle main sur main du jeu) ; pointes pendantes θ 1,2 (bornées). | tenu | une cellule au plafond sous chaque main ; la lettre change toutes les 20 images (chaque prise), 16 images d'encre par prise | — |
| 15 | `Ceiling` → `Fall` | 3 + 3 | i1 : chute exacte ; **les deux mains** ancrées au plafond (le corps tombe, les bras se tendent vers le haut). i4-i6 : lâcher. | ancre | 2 décrochés au plafond | idem |

### Combat (Duel au sabre)

| # | Départ → arrivée | Durée | Images clés | Courbe | Effets dessinés | Si interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| 16 | garde haute → basse | 3 + 3 | i1 : garde basse exacte (lame devant les tibias) ; main0 ancrée à son ancienne place (plus haut) ; tête qui écoute +0,04·b(a, 6). i4-i6 : lâcher. | ancre ; bosse | décroché | lâcher immédiat |
| 17 | garde basse → haute | 3 + 3 | i1 : garde haute exacte ; main0 ancrée plus bas ; tête +0,04·b. | idem | décroché | idem |
| 18 | garde → préparation | 4 + 3 | i1 : préparation exacte ; main0 ancrée ; pointe du pied avant θ = 0,5·b(a, 9) (il tâte le sol). | ancre ; bosse | décroché à i5 | coupée par la feinte ou le coup |
| 19 | feinte | 2 + 3 | i1 : nouvelle préparation exacte ; main0 tient encore 2 images sa prise de la première préparation, puis lâche (i3 à i5). | ancre | décroché à i3 | une 2ᵉ feinte relance |
| 20 | préparation → frappe | 3 | i1 à i3 : frappe exacte. Rien sur le corps. | — | 2 points pâles aux places de la pointe 1 et 2 images avant (le noir garde la ponctuation du geste) | coupé par un contact |
| 21 | frappe → récupération | 6 + 3 | i1 : récupération exacte ; main0 ancrée derrière (elle tient l'équilibre), le bras s'étire pendant que le buste suit le coup. i7-i9 : lâcher. | ancre | décroché | idem |
| 22 | récupération → garde | 4 | i1 : garde exacte. | — | décroché à l'ancienne place de la main libre | — |
| 23 | garde → parade ; parade réussie | 7 ; 10 + 3 | i1 : parade exacte ; tête −0,04 (elle écoute en arrière), 0 à i7. Réussie : rien sur le corps. | `q(a, 7)` | réussie : cellule de braille **pâle sur la lame**, aux 2/3, 10 images | retour au neutre : tête coupée |
| 24 | parade → parade ratée | 18 | i1 : déséquilibre exact (pied levé) ; main0 tâtonne en cercle : (+5·sin, +3·cos)(2πa/8) × (1 − a/18) ; pointe du pied levé θ 0,6. | sinus amorti | aucun | touche : arrêt sur image |
| 25 | coup paré → désarmé | 13 | i1-i2 : désarmé exact ; main0 va vers (24, −86), devant et en haut (elle attrape le vide). i3-i10 : tenue. i11-i13 : retour. | linéaire | décroché à i11 en (24, −86) | touche : arrêt sur image |
| 26 | bloc et recul de 120 px | 4 + 3 ; braille 12 | i1 : garde exacte à la nouvelle place ; main0 ancrée **à l'ancienne place** : à 120 px, le bras se tend tout droit vers le point d'où il vient. i5-i7 : lâcher. | ancre | lettre pâle au point de contact (20, −99) de l'ancienne place, 12 images ; décroché | idem |
| 27 | choc (recul de 150 px, les deux) | 3 + 3 ; braille 12 | i1 : récupération exacte à la nouvelle place ; main0 ancrée à l'ancienne place. | ancre | lettre pâle au point de choc (50, −74) depuis l'ancienne place ; décroché | idem |
| 28 | touche reçue (arrêt sur image de 4) | 4 | pas de `hit_at` : flash blanc d'une image. Arrêt : pose de touche exacte ; main0 vient à la poitrine (6, −62) en 1 image et y reste. | — | aucun | le replacement prend le relais |
| 29 | attaque plongeante | 12 | i1 : plongeante exacte ; pointes θ 1,0 (bornées) ; tête +0,05·b(a, 12) (regarde en bas). | bosse | aucun | atterrissage (n° 7) |

### Autres transitions

| # | Départ → arrivée | Durée | Images clés | Courbe | Effets | Si interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| 30 | réapparition (replacement, `Neutral`) | 24 | i1 : garde exacte à la place de départ ; pointes θ 0,7 → 0 en 4 images (il cherche la marche) ; main0 se pose en 3 images sur la rampe derrière la hanche (−14, −58) et y reste tout le neutre. | linéaire | i5 : lettre de braille sous les pieds, à (0, +3), 10 images | — (entrées ignorées) |
| 31 | début de manche (`Neutral` → `Fighting`) | 3 | i1 : la main lâche la rampe et revient à la garde en 3 images (`outBack`). | `outBack` | décroché en (−14, −58) | — |
| 32 | fin de match (`Over`) | 6, puis tenu | main0 retourne à la rampe (−14, −58) en 6 images et y reste. | linéaire | aucun | — |
| 33 | attente (`Idle` depuis 180 images) | en boucle | main0 tâtonne lentement : (+4·sin 2πa/90, +2·sin 2πa/45) ; tête qui écoute ±0,04 sur 150 images. | sinus | aucun | toute autre pose l'arrête |

## Preuve du point 3

### Ce qui vaut pour toutes les transitions

- **Rien ne touche la simulation** : fonction de dessin côté Godot ; aucune boîte, durée, fenêtre ni position n'est écrite. L'ancre déplace une **main** du dessin, jamais le corps.
- **Lisible à l'image 1** : torse, hanches, genoux, chevilles et lame sont ceux du jeu. Les seules libertés sur le corps sont la pointe des pieds (5 px, bornée) et une inclinaison de tête de 0,05 rad au plus : écart mesuré sur toutes les images des démos, 5,65 px au plus (une pointe de pied pendante), 0,72 px au plus pour la tête. Au Sabre, la lame et la main qui la tient ne bougent jamais (0 écart sur 1 480 images).
- **Boîte** : la sonde est bornée par le bas de la boîte, la tête bouge de 0,7 px au plus ; les mains peuvent sortir (ADR 0003). Compteur de la démo : **0 image sur 2 758** avec le corps hors de la boîte.
- **Rien de caché** : la main ancrée est un bras de plus en dehors de la silhouette ; elle ne passe jamais devant la lame (la main éloignée est dessinée en premier, assombrie, derrière le corps). Les cellules de braille sont au sol, au mur, au plafond ou sur la lame, en points de 0,75 px, et ne recouvrent ni le trait de recharge (posé 8 px sous les pieds ; le braille sous les pieds s'arrête à 6,2 px) ni la barre de vie.
- **Rien d'ajouté qui avantage** : l'ancre est un point où la main **était** ; le braille marque un contact qui vient d'avoir lieu, au même pas pour les deux joueurs ; la lettre ne dépend que du numéro du pas.
- **Pas de hasard** : tout dépend de l'âge en pas, de `prev_pos` et du numéro de pas.
- **Couleurs** : couleur du joueur et sa teinte assombrie, `#8A90A0`, `#C9CFDB`, blanc du flash : ni rouge-orangé, ni jaune.

### Transition par transition

| # | Arrivée lisible à i1 | Boîte | Rien caché / ajouté | Lit seulement |
| --- | --- | --- | --- | --- |
| 1, 3, 4, 8 | pose du jeu ; seule la main libre est ailleurs | corps du jeu ; sonde bornée | décroché à l'ancienne place | pose, âge, `facing`, `prev_pos` |
| 2, 9 | pose du jeu ; geste de la main proche (hors Sabre) | idem | braille au sol | pose, âge |
| 5, 6 | boule, chute du jeu ; pointes inclinées | sonde bornée, tête ≤ 0,7 px | braille en l'air au point de poussée | pose, âge |
| 7 | écrasement du jeu | idem | braille sous les pieds, au-dessus du trait de recharge | `landed_at`, `prev_pos` |
| 10-11 | glissade puis pose debout du jeu, boîte de 48 respectée | main libre seule dehors | points au sol, passés | pose, `vel` |
| 12-15 | poses du jeu | sonde bornée | braille au mur, au plafond | pose, âge |
| 16-17 | lame à son niveau à i1 | tête ≤ 0,7 px | — | `guard`, mémoire du changement |
| 18-19 | préparation exacte à i1 | pointe bornée | décrochés | `action`, `action_since` |
| 20 | frappe exacte, zone de coup inchangée | corps du jeu | 2 points sur le trajet passé de la pointe | `action`, `attack_level` |
| 21-22 | récupération, garde | corps du jeu | — | `action` |
| 23 | lame verticale | tête ≤ 0,7 px | braille au pas de `parried_at` | `parried_at` |
| 24-25 | déséquilibre, désarmé exacts ; vulnérabilité visible | pointe bornée | — | `action` |
| 26-27 | garde, récupération à la position du jeu | corps du jeu | bras tendu vers l'ancienne place = là où il était ; braille au contact | `blocked_at`, `clashed_at`, `prev_pos` |
| 28 | flash, pose de touche | corps du jeu | main à la poitrine | `hit_at`, `phase` |
| 29 | plongeante exacte | sonde bornée | — | `action`, pose |
| 30-33 | garde ou arrêt exacts | sonde bornée | main sur une rampe non dessinée | `phase`, `phase_since`, âge |

## Démo

`kit-3-rampe.html` : mêmes commandes que le kit 1. Au ralenti × 1/10, l'ancre se voit bien sur « Bloc et recul » : le bras du défenseur se tend vers l'endroit d'où il a été poussé.
