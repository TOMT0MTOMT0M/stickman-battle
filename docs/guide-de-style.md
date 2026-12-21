# Stickman Battle — Guide de style, animations et interface

Dec 17, 2026 · @tom

Ce doc rassemble les décisions prises en relisant les maquettes Nano Banana du 17/12. Il sert de référence pour coder le rendu, les animations et les écrans.

## Guide de style

Une couleur veut dire une seule chose, partout. Le stickman fait 130 px à l’écran en 1080p, avec une petite tête pleine, et tout ce qui n’est ni un joueur, ni un danger, ni un objectif reste plus discret qu’eux.

### Le stickman

Valeurs mesurées sur la planche 01b, la référence retenue par Tom.

| Élément | Valeur | Remarque |
| --- | --- | --- |
| Hauteur à l’écran | 130 px en 1080p | 96 px de simulation × zoom 130/96 (ADR 0003). Exception Last Stand : 110 px (zoom 110/96), pour garder une marge d'environ 10 % de chaque côté de la plateforme (Hugo, 20/12, série 2, n° 20) |
| Trait | environ 4,5 % de la hauteur, soit 6 px | Arrondi aux extrémités, épaisseur constante |
| Tête | disque plein, diamètre environ 18 % de la hauteur | Identique dans toutes les poses |
| Cou | environ 6 % | Un vrai trait visible entre tête et épaules |
| Torse | environ 37 % | Un seul trait droit |
| Jambes | environ 39 % | Genou marqué par une légère cassure |
| Bras | environ 33 % de l’épaule à la main | Coude marqué |
| Membres du côté éloigné | même teinte assombrie d’environ 30 %, opaque | Dessinés en premier, jamais en transparence |
| Pieds | petit trait vers l’avant | Aide à lire les appuis |
| Boîte de collision | 28 × 96 px de simulation debout, 28 × 48 en glissade | Le dessin du corps reste dedans (ADR 0003) |

### Couleurs des joueurs

En vision normale, toutes les têtes sont rondes. En mode daltonien, chaque couleur a sa forme de tête (les trois modes sont protanopie, deutéranopie et tritanopie ; chacun change la palette des joueurs et la teinte du danger, et les formes de tête restent en plus : Hugo, 20/12, série 2, n° 34), répartie pour que deux couleurs qui se confondent n’aient jamais la même forme. La forme suit la couleur choisie au lobby, pas le numéro de joueur : J1 à J8 désignent ici les couleurs (ADR 0005).

| Joueur | Couleur | Code | Tête en mode daltonien |
| --- | --- | --- | --- |
| J1 | cyan | #22D3EE | rond |
| J2 | bleu | #3B82F6 | triangle |
| J3 | violet | #8B5CF6 | losange |
| J4 | magenta | #EC4899 | carré |
| J5 | vert | #22C55E | carré |
| J6 | turquoise | #0EA5A4 | rond |
| J7 | rose | #F98BC2 | triangle |
| J8 | lavande | #C4B5FD | carré |

Chacun choisit sa couleur au lobby, premier arrivé premier servi.

### Couleurs réservées

| Rôle | Rendu | Code |
| --- | --- | --- |
| Sol, murs, plateformes | blanc cassé plein | #F2F2F2 |
| Danger (tue au contact) | rouge-orangé plein, toujours porté par une forme reconnaissable (scie, pics, laser) | #FF5A1F |
| Alerte (tue dans moins d’1 s) | contour rouge-orangé plein + remplissage à 30 % | #FF5A1F |
| Objectif, cible | jaune | #FFD23F |
| Interface | blanc et gris | — |

Le joueur peut choisir la teinte du danger dans les options (rubrique daltonisme ; chacun des trois modes en change aussi la teinte, série 2, n° 34), mais une seule à la fois : la règle « une seule teinte réservée au danger » reste vraie (Hugo, 20/12, réponse 67). Le rouge-orangé reste celle par défaut.

Le rouge-orangé vire à l’olive pour un daltonien rouge-vert : c’est pour ça que le danger garde toujours une forme à lui. Le remplissage seul d’une alerte paraît brun sur le fond sombre et saumon sur le blanc, d’où le contour plein.

### Fonds

Fond gris foncé teinté avec un motif léger, la teinte changeant selon le jeu (planche des fonds de Hugo, n° 3).

| Jeu | Fond | Motif | Thème |
| --- | --- | --- | --- |
| Flow | bleu nuit #1B2233 | grille | toits de ville au crépuscule |
| Sword Art | prune #2A1F30 | points | arène flottante dans un ciel virtuel |
| Last Stand | prune #2A1E2C sur la maquette ; vert sapin #1C2A26 proposé par la planche | diagonales | ring de sumo |
| Par défaut, menus | gris bleuté #1E2230 | grille (Hugo, 20/12) | — |

### Règles du décor

- Jamais de rouge, d’orange, d’ambre ni de jaune dans le décor ou l’interface.
- Le décor utilise des teintes peu saturées du fond, un peu plus claires ou plus sombres que lui, en aplats nets. Il reste toujours plus discret que les plateformes, les joueurs, les dangers et les objectifs.
- Un élément de décor ne doit jamais ressembler à un signal de jeu, comme une flèche qui indiquerait une direction.
- Il ne doit pas non plus ressembler à une surface où l’on peut se tenir : dans un thème de toits, les immeubles du fond sont petits, sombres et lointains.
- Le vide doit se voir. Sous une plateforme d’où l’on peut tomber, il n’y a rien.
- Pas de grandes masses blanches : sols et plateformes sont fins.
- Aucun effet de flou, de halo ni de tremblement par défaut. Les particules légères sont autorisées (Hugo, question S7), comme la poussière du dash, en aplats gris, prévue après le jalon 1.

## Animations

Les animations sont nerveuses : la pose change dès l’image où la touche est pressée. Les durées sont en images de simulation (60 par seconde, 1 image = 16,7 ms), tirées des fiches du prototype et de l’étude game feel. L’affichage interpole entre deux images pour rester fluide à 144 ou 240 Hz.

### Règles communes

- Étirement au saut et écrasement à l’atterrissage : 4 à 6 images.
- Démarrage et arrêt : pleine vitesse en 3 images, sans glisse.
- Correction de rollback : un stickman recalé glisse vers sa vraie position sur 2 à 3 images, jamais de téléportation.
- Les accessoires cosmétiques restent petits et ne cachent jamais une pose ni un coup.

### Mouvement

| Animation | Durée | Ce qui doit se lire | Correction notée sur les planches |
| --- | --- | --- | --- |
| Course | continue, pleine vitesse en 3 images | Direction et vitesse | — |
| Saut | 21 images de montée, étirement 4 à 6 | Corps tendu, bras vers le haut | — |
| Double saut | — | Boule (genoux contre la poitrine), nettement différente du premier saut, bien visible dès son premier instant (Hugo, 20/12) | — |
| Atterrissage | 4 à 6 images | Écrasement, mains vers le sol | — |
| Dash | 9 images (150 ms), recharge 90 images | Corps tendu en une ligne dans la direction, bras en arrière, jambes serrées, 3 bouffées de poussière grises (question S7, hors du jalon 1), trait de recharge sous les pieds, avec un contour sombre pour se voir sur le sol clair (Hugo, 20/12) | Même boîte de collision que debout, 28 × 96 : l’inclinaison du dessin est limitée pour que le corps reste dedans (ADR 0003) |
| Glissade le long d’un mur | tant qu’on pousse vers le mur | De côté, la main plaquée contre le mur, de la poussière qui part du mur, on descend (Hugo, 20/12) | Sur la planche, il est face au mur comme s’il grimpait : à éviter |
| Saut mural | direction vers le mur ignorée 8 images | Poussée franche hors du mur | — |
| Accroche au plafond | jusqu’à 60 images | Suspendu, déplacement main sur main | La planche est statique : il faut le mouvement de main |
| Glissade au sol | 30 images, puis freinage | Accroupi très bas, compact, pieds devant, pas plus large qu’un stickman debout | La première planche le montrait couché : refusé |

### Duel au sabre

Le duel repose sur la lecture des poses : un joueur doit distinguer en un coup d’œil une garde, une préparation et un déséquilibre.

| Animation | Durée | Ce qui doit se lire |
| --- | --- | --- |
| Garde (une seule) | instantanée | Main de la lame sous l'épaule, lame en oblique devant le corps, pointe vers l'adversaire. Il n'y a plus de garde haute ni de garde basse (spec 005) |
| Préparation | 9 images (150 ms) | Épée tirée loin en arrière par-dessus l'épaule, corps armé. Différente de la garde. Part de la garde sans saut de la lame |
| Coup | 3 images actives, puis 15 de récupération | Coup à hauteur de tête et de buste (zone sur la moitié haute du corps). Pose refaite (spec 009) : main devant l'épaule, bras plié, bras libre qui pend (les bras étaient bizarres et trop hauts) : validée par Hugo (20/12, série 2, n° 11) |
| Parade | fenêtre de 7 images | Lame verticale devant le corps, léger recul |
| Étourdi (attaquant paré) | 30 images (500 ms), **figé sur place** | Déséquilibre net, distinct de toutes les autres poses. Ne doit jamais ressembler à une préparation |
| Parade ratée | 18 images vulnérable, **immobile** (Hugo, 20/12, série 2, n° 7) | Déséquilibre léger. Bras libre à 6 px au plus hors de la boîte |
| Invincible (après une touche) | 30 images | Le joueur passe en semi-transparence 10 fois par seconde (cycle de 6 images), sans couleur : ni rouge-orangé ni jaune (Hugo, 20/12, série 2, n° 9). Attaquer met fin à l'invincibilité |
| Attaque plongeante | en l'air | Lame tenue à deux mains vers le bas, sous les pieds, **lame de 58 px** (seule exception aux 48 px, Hugo, 20/12, série 2, n° 12). Pose refaite (spec 009) : mains devant le corps et bas, lame verticale le long de l'avant, qui passe sous les pieds sans croiser le corps (la lame traversait le corps) : validée par Hugo (série 2, n° 11) |
| Choc | recul de 150 px de simulation | Les deux lames se heurtent, les deux reculent en glissade rapide vers l'arrière. Recul du buste (0,10 rad) et de la tête (0,06 rad) |

Lame de 48 px de simulation, sauf pour l'attaque plongeante (58 px). Elle saute d'une pose à l'autre, sans fondu, pour montrer l'instant exact de chaque action (sauf au début de la préparation). Les bras libres dépassent de la boîte de 6 px au plus. Trois accents d'animation sont gardés tels quels : une poussée avant le saut (qui reste discrète), une fente pendant l'attaque, un choc au désarmement (Hugo, 20/12, réponses 74 à 79 ; série 2, n° 13). Les retouches du trait de recharge du dash, de la boule du double saut et de la glissade au mur sont validées (série 2, n° 14). Il n'y a plus de feinte ni de bloc. Règles complètes : `docs/fiche-sabre.md`.

### Coups, touches et morts

| Moment | Rendu |
| --- | --- |
| Touche | Arrêt sur image de 3 à 5 images (4 dans le sabre), flash blanc d’une image sur le stickman touché, puis recul visible. Son sec et claquant |
| Coup qui gagne la manche | Ralenti de 0,5 s, plus un « ding » aigu |
| Coup chargé (Last Stand) | La puissance monte pendant 36 images, puis reste au maximum tant qu'on tient ; le coup part au relâchement du bouton. Avance à demi-vitesse, pose de charge bien visible (accroupi, bras tiré en arrière) |
| Bord qui va disparaître (Last Stand) | Rouge-orangé pâle (30 %) pendant la seconde qui précède le palier, palier final à 300 px compris |
| Mort subite (Last Stand) | À 70 s, s'il reste plusieurs survivants : annonce « MORT SUBITE » et la musique monte (Hugo). Placement au centre, en grand, et texte blanc (jamais rouge-orangé : le rouge-orangé reste le danger) : (P), Hugo ne les a pas précisés. Les coups repoussent plus fort (×1,5 puis +0,25 toutes les 5 s) (Hugo, 20/12, série 2, n° 18) |
| Élimination (Last Stand) | Une marge visible autour de la plateforme laisse voir le joueur tomber ; il éclate en traits comme à la mort |
| Accroche au rebord (Last Stand) | Jusqu’à 60 images, suspendu d’une main au bord |
| Mort | Image 0 : vraie pose d’impact (recul, tête en arrière) et flash blanc. Puis le corps éclate en ses propres traits (tête, torse, membres coupés aux articulations), qui s’éparpillent et ont totalement disparu à 500 ms. Les débris gardent la couleur du joueur et ne touchent rien. Son grave |
| Victoire de manche ou de soirée | Pose ou danse équipée (cosmétique) : danse, bras levés, révérence |

### Fantômes et replays

- Les fantômes (Flow) sont vraiment semi-transparents, pas seulement assombris, pour qu’on comprenne qu’on ne peut pas les toucher.
- Un seul fantôme à la fois, choisi par le joueur ; par défaut son record ; sans record perso, le meilleur temps des potes, et aucun fantôme s'il n'y en a pas (Hugo, 20/12, série 2, n° 27). Couleur (Hugo, 20/12, série 2, n° 15, qui remplace les réponses 44 et 45) : **son record et celui d'un pote prennent la couleur du joueur à qui ils appartiennent, en transparence** ; **le record du monde est gris neutre, avec une petite couronne au-dessus de la tête**. On n'utilise plus ni blanc ni doré. Une option affiche les noms. Il reste à l'arrivée quand il a fini. Pas de fantôme « créateur » (n° 32).
- En course à plusieurs, on voit les autres joueurs en direct, à 60 % d'opacité, sans contact (Hugo, 20/12, réponse 52 ; série 2, n° 16).
- La question « doré contre jaune » et « blanc contre blanc cassé » est réglée : plus de doré ni de blanc pour les fantômes, donc aucune confusion avec le jaune des objectifs ni avec le blanc cassé des plateformes. Le gris neutre du record du monde est hors de la palette des joueurs (ADR 0005) ; sa valeur et la taille de la couronne restent à fixer (spec 007, questions ouvertes). Son propre fantôme a la même couleur que son stickman : seule la transparence (35 %) les distingue, à juger à la main.

## Interface

L’interface est blanche et grise sur fond sombre, entièrement navigable à la manette. Les maquettes fixent la mise en page ; le tableau de chaque écran dit ce qui change par rapport à elles.

### Règles communes

- **Sélection évidente** : l’élément sélectionné est plus grand, en blanc pur, avec une barre épaisse à gauche ; les autres sont plus petits et atténués en gris clair. La même règle vaut pour tous les contrôles : cases à cocher, sélecteurs, champs de saisie, listes, lignes de joueurs (Hugo, 20/12).
- **« C'est toi »** : un contour **blanc** autour de sa propre ligne (salon, classements) (Hugo, 20/12, série 2, n° 17 ; il avait dit cyan à la réponse 61). Ce n'est pas la sélection : la sélection est plus grande, avec la barre épaisse à gauche. Le blanc pur est déjà dans la palette de l'interface.
- **Transitions** : glissement de 0,2 s entre les menus, fondu au noir de 0,3 s pour entrer dans un jeu (Hugo, 20/12, série 2, n° 42). Pas de flou ni de particules.
- **Icônes de touches** : elles suivent le dernier appareil utilisé (clavier-souris ou manette), sans jamais mélanger les deux sur un même écran. Pack gratuit de Kenney : Xbox, PlayStation, clavier-souris (Hugo, 20/12).
- **Barre d’aide** (« Ⓐ VALIDER Ⓑ RETOUR ») en bas, en gris clair sur le fond sombre.
- **Un joueur est toujours représenté par sa couleur**, et par sa forme de tête en mode daltonien. Sa couleur ne disparaît jamais, même sur une ligne mise en avant.
- **Trois langues** : français, anglais, espagnol. Les libellés doivent tenir dans leur version la plus longue. Si Steam est dans une autre langue, le jeu se met en anglais (Hugo, 20/12, série 2, n° 36). Un texte non validé garde la marque « PROVISOIRE » jusqu'à ce que Hugo le valide (n° 40).
- **Police** : sans-serif arrondie et grasse (écran titre et menu), provisoire jusqu’au nom final.

### Écrans

| Écran | Ce qu’il contient | Ce qui change par rapport à la maquette |
| --- | --- | --- |
| Écran titre (09) | Logo, « APPUIE SUR UNE TOUCHE » | Le stickman qui remplace le « I » doit avoir les bras le long du corps, pour qu’on lise bien un I. Logo définitif seulement quand le nom sera fixé. SKILLSTICK reste provisoire : vérifier les marques (EUIPO, INPI, USPTO) avant la page Steam (Hugo, 20/12). Toute touche passe l'écran sauf Échap |
| Menu principal (10) | JOUER EN LIGNE, SOLO, PROFIL, PASS, OPTIONS, drapeau de langue, carte de profil, stickman avec son cosmétique | Rien : c’est la référence de style. Un clic sur le drapeau montre les deux autres langues |
| Lobby (11) | Party privée ou publique, code à 6 lettres, inviter, 8 joueurs (stickman de couleur, nom, ping, prêt), réglages, choix de couleur, chat, lancer | Plus de réglage « classé » (le jeu est uniquement classé). Réglages : nombre de jeux et règle hasard ou vote en sélecteurs, cases « jeux de chance » et « martèlement » pour les retirer de la rotation. Le chat prend toute la hauteur de la colonne de gauche. Alerte de ping au-delà de 150 ms |
| Règles d’un jeu (12) | Nom, aperçu animé, 2 règles courtes, actions avec leurs touches, joueurs prêts, compte à rebours de 10 s | L’aperçu montre la vraie arène du jeu. Icônes de souris plus grandes, ou « CLIC G » et « CLIC D » écrits. L’écran passe dès que tout le monde est prêt |
| Classement provisoire (13) | Après chaque jeu : rang, joueur, points gagnés (10, 7, 5, 4, 3, 2, 1, 0), évolution du rang, total | La ligne du premier est mise en avant par un contour ou une teinte légère, en gardant sa couleur visible. Pas de podium ici : il est réservé à la fin. À la place, les stickmen alignés selon leur rang |
| Podium (14) | Les 3 premiers sur un podium 2-1-3 avec leur pose équipée, titres de fin, REVANCHE et LOBBY | Le nom de chaque joueur sur son bloc. Titres complets : « ROI DU SABRE », « MEILLEUR ESQUIVEUR », « PREMIER MORT ». Pas de confettis |

### HUD en jeu

| Jeu | Contenu |
| --- | --- |
| Flow | Chrono à la milliseconde en haut au centre, écart avec le fantôme dessous à chaque point de passage, affiché 2 s, médailles en haut à droite (temps du créateur caché « ??? » tant qu’on n’a pas l’or), trait de recharge du dash sous le stickman |
| Sword Art | Score des manches en haut au centre, barre de vie de 3 segments au-dessus de chaque joueur |
| Last Stand | Temps restant et numéro de manche en haut au centre ; à 70 s, s'il reste plusieurs survivants, l'annonce « MORT SUBITE » s'affiche (Hugo, 20/12, série 2, n° 18) ; qu'elle prenne la place du temps est un choix (P) |
| Tous | Rien d’autre sur l’aire de jeu |

### Écrans encore sans maquette

Solo (records en trois classements : les siens, les amis, le monde), profil, pass cosmétique, options (son, image, touches, sensibilité, mode daltonien ; la « config low » y entre : dans Image une partie « Lisibilité » avec l'épaisseur des traits et le fond clair ou sombre, dans Son des sons d'alerte renforcés ; les trois modes daltoniens sont protanopie, deutéranopie et tritanopie ; une seule sensibilité pour Flick, OneTap et Arcane, avec un convertisseur depuis la sensibilité CS ou Valorant : Hugo, 20/12, série 2, n° 33 à 35) et récapitulatif de fin de soirée (XP gagnée, défis du jour).

## Maquettes de référence

Les images validées sont rangées dans le kit, dans `art/nanobanana/refs/`. Elles fixent une direction, pas des assets : le stickman et les animations seront dessinés par le code.

| N° | Image | État |
| --- | --- | --- |
| 01b | Planche du stickman (tête à 18 %) | Validée, référence de toutes les autres |
| 02 | Kit de mouvement | Validée |
| 03 | Code couleur, palette finale | Validée, simulée pour les daltoniens |
| 04 | Poses de sabre | Validée |
| 05 | Mort en éclats | Validée |
| 06 | Flow, toits de ville | Validée (toits de ville). Dans le jeu : un seul fantôme à la fois, choisi par le joueur et seulement en solo (Hugo), à 35 % d’opacité ; supports métalliques sombres |
| 07 | Sword Art, arène flottante | Validée (2e version). Dans le jeu : rendu plat sans perspective, faces intérieures des piliers en blanc, pas d’ombre sous les stickmen |
| 08 | Last Stand, ring de sumo | Validée |
| 09 | Écran titre | Validée |
| 10 | Menu principal | Validée, référence de style de l’interface |
| 11 | Lobby | Validée (cases jeux de chance et martèlement) |
| 12 | Règles d’un jeu | Validée |
| 13 | Classement provisoire | Validée |
| 14 | Podium | Validée |
| 15 | Bang Bang | Validée. Dans le jeu : bande de sol plus fine, noms des joueurs dans le score |
| 16 | Trails | Style validé. Hugo : décor permis (murs intérieurs, zones hachurées), pas de pastilles jaunes. Zones rouge-orangé à trancher (vrai danger ou à retirer) |

Les prompts sont dans `art/nanobanana/prompts-maintenant.md`. Gemini a tendance à dessiner les personnages trop grands : les prompts de jeu visent volontairement un peu plus petit.
