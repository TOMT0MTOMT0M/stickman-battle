# 0015 — Le Roi de la plateforme dans `sb_sim` : module, état, vues, replays

- Statut : Proposé (écrit en autonomie le 19 décembre 2026, à valider par Tom ; la partie B attend Hugo)
- Date : 2026-12-19
- Décideurs : Tom (tech lead) pour la partie A ; Hugo pour toutes les règles de la partie B

## Contexte

Le jalon 4 (spec 006, tâche 10) demande le premier jeu de groupe : le Roi de la plateforme, de 2 à 8 joueurs (fiches du prototype, p. 6 et 7, seule source des règles). `sim-dev`, `godot-dev` et `sb_replay` ont besoin de savoir où vit le jeu, ce qu'il expose et quel numéro il porte, avant le code.

Deux choses sont nouvelles par rapport au Sabre (ADR 0009) :

- Un **solide qui change pendant la partie**. L'ADR 0006 (section 4) met les solides dans `Arena`, constante lue une seule fois par Godot. La plateforme du Roi rétrécit : elle ne peut pas y rester.
- Un **nombre de joueurs variable**. `sb_replay` ne sait dire qu'un nombre exact par jeu (`required_players`, ADR 0008 et 0009 point 8).

Consigne de Tom pour la session du 19 décembre : **aucune question de game design n'est tranchée ici, et aucun choix (P) de la spec 006 n'est pris à la place de Hugo.** L'ADR a donc deux parties. La partie A propose ce qui ne dépend d'aucune règle. La partie B dit, règle par règle, ce que la fiche fixe et ce qui manque. Chaque valeur de la partie B a été relue dans le PDF de la fiche, pas recopiée de la spec.

Lu dans le code le 19 décembre, sans rien exécuter :

- `Obstacles<'a> { solids: &'a [Rect] }` (`collision.rs`) accepte une tranche de n'importe quelle durée de vie. Un jeu peut donc donner au kit un solide construit à chaque pas depuis son état, sans toucher au kit ni à `Arena`.
- Le kit accroche au plafond dès que `jump.held`, `on_ceiling`, en l'air, boîte debout (`movement.rs`, `hang`). Le **dessous de la plateforme est un plafond** pour un joueur passé dessous. La spec 006 (critère 3) dit l'accroche « sans objet (aucun plafond) » : c'est faux, voir le point 7.
- `SIM_VERSION` vaut 3. `KitTuning` n'a qu'un champ (`dash_cooldown`).

## Décision

### Partie A : décisions techniques proposées

1. **Module et nom.** `crates/sb_sim/src/games/platform.rs`, type `PlatformKing`. « Platform » seul désignerait à la fois le jeu et son solide. Les fichiers figés gardent les noms de la spec : `platform.sbr`, `FROZEN_PLATFORM_RUN`.
2. **Ni `StepInput`, ni `PlayerView`, ni `Pose`, ni `Arena`, ni le trait `MiniGame` ne changent.** Le jeu ajoute ses vues à côté de `PlayerView`, comme le Sabre.
3. **État** : petit, clonable, sans flottant, sans `HashMap`.

```rust
pub struct PlatformKing {
    step: u32,
    rng: Rng,                  // the seed stays in the state even if no rule draws yet
    players: Vec<Contender>,   // 2 to 8, slot order, never shortened: an eliminated player keeps its slot
    ledge: Ledge,              // prev_left, left, prev_right, right, in units; top and thickness are constants
    over_at: u32,              // step at which the round ended, 0 = in progress
}
struct Contender { body: PlayerState, eliminated_at: u32, /* + fields of each rule, added by its task */ }
```

   Somme de contrôle : règles de l'ADR 0002 (pas, tirage, joueurs par emplacement, puis le reste ; déstructuré sans `..`). Taille estimée à 8 joueurs : 64 octets de kit et une trentaine d'octets de jeu par joueur, soit moins de 1 Ko. C'est une estimation ; le plafond de 4 096 octets est vérifié par un test (critère 20).
4. **La plateforme est dans l'état, pas dans l'arène.** À chaque pas, le jeu construit un `Rect` depuis `ledge` et le passe au kit (`Obstacles { solids: &[rect] }`). Le kit ne sait rien du Roi.
5. **Vues.** Godot lit la plateforme **à chaque image**, comme un joueur, et non dans l'arène lue au lancement. Cela complète la section 4 de l'ADR 0006 sans la changer : l'arène reste lue une fois (cadre), un solide mobile est de l'état exposé par une vue.

```rust
impl PlatformKing {
    pub fn new(players: usize, seed: u64) -> Self;        // panics outside 2..=8
    pub fn player_count(&self) -> usize;
    pub fn arena(&self) -> &'static Arena;                // ArenaId::Platform = 3
    pub fn player_view(&self, slot: usize) -> PlayerView;
    pub fn contender_view(&self, slot: usize) -> ContenderView;
    pub fn platform_view(&self) -> PlatformView;
    pub fn round_view(&self) -> RoundView;
}

/// Units, y downwards, like `PlayerView`.
pub struct PlatformView {
    pub prev_left: i32,   // edges at the end of the previous step: Godot interpolates as for `prev_pos`
    pub prev_right: i32,
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
    pub next_left: i32,   // edges after the announced change; equal to `left` and `right` when none is announced
    pub next_right: i32,
    pub change_at: u32,   // step at which the announced change takes effect, 0 = none
}
pub struct ContenderView { pub eliminated_at: u32 /* 0 = in play; + fields of each rule */ }
pub struct RoundView { pub steps_left: u16, pub in_play: u8, pub over_at: u32 }
```

   La bande annoncée est `[left, next_left[` et `[next_right, right[`. Cette forme ne suppose rien : rétrécissement symétrique ou non, d'un coup ou progressif, annonce de n'importe quelle durée. Pour un changement d'un coup, le jeu met `prev_* = *` au pas du changement (rien à interpoler, même règle que la réapparition de l'ADR 0006). Les signaux ponctuels restent des numéros de pas. Les énumérations ont des numéros explicites qui ne changent plus une fois écrits. Les champs propres à une règle (action, charge, accroche, dernier touché, bonus) sont ajoutés par la tâche de cette règle, pas ici.
6. **`ArenaId::Platform = 3`**, numéro réservé. L'arène porte `frame` et `bounds` ; `solids` est **vide** (le chemin existant de Godot ne dessine alors rien, sans cas particulier) ; `spawn` vaut le milieu du dessus de la plateforme de départ et ne sert pas au jeu. Les valeurs de `frame` et de `bounds` attendent T7 et H12. `sb_replay::arena_number` reçoit le numéro 3, que le compilateur réclame.
7. **Coupures du kit par filtrage de l'entrée**, comme le Sabre (ADR 0009 point 4). Le Roi retire Défense de l'entrée donnée au kit, à chaque pas : le kit ne démarre jamais de dash, `KitTuning` ne change pas, le Roi passe `SHEET_TUNING`. **Accroche sous la plateforme** : la fiche l'interdit (p. 6), le kit la permet. Le filtrage (retirer `jump.held` quand le corps touche un plafond) a deux défauts lus dans le code : il coupe aussi la gravité réduite au sommet pour ce pas (`apex_left`), et il laisse passer le cas d'une boîte qui se relève pendant le pas (contacts relus dans le kit). Le moyen sûr est un drapeau du kit. **Mécanisme non décidé** : question pour Tom, à traiter avec T1 puisque les deux touchent `KitTuning`.
8. **Paramètre de vitesse du kit : réservé, pas décidé (T1).** Mécanisme décrit pour que Tom puisse répondre : `KitTuning` gagnerait un champ, un pourcentage de la vitesse de course, 100 dans `SHEET_TUNING` et dans le réglage du Sabre. `KitTuning` est déjà un argument de `movement::step` et non de l'état : le Roi passerait une valeur par joueur et par pas. À 100, la division tombe juste et toutes les sommes existantes doivent rester identiques (`FROZEN_LONG_RUN`, `FROZEN_SABRE_RUN`, replay de référence, replays figés). Ce à quoi le pourcentage s'applique (sol, air, vitesses au-dessus de la course) dépend de H6. Rien n'est écrit dans le kit avant la réponse de Tom.
9. **Ordre d'un pas** (squelette, celui du Sabre) : `step += 1` ; plateforme (`prev_*`, puis le changement dû à ce pas, avant tout déplacement) ; chaque joueur en jeu dans l'ordre des emplacements, entrée filtrée puis kit ; actions du jeu ; coups résolus pour tous à la fois, d'après les positions d'après le déplacement (squelette : la réponse à H5 peut le changer) ; éliminations ; fin de manche. Contrainte technique : **aucun résultat ne dépend de l'ordre des emplacements** ; quand deux écritures visent le même champ au même pas, la règle de départage est écrite dans la spec avant le code. Un éliminé garde son corps figé (`prev_pos = pos`), ses entrées sont ignorées (provisoire : H12 dit ce que devient un éliminé). Après la fin, seul `step` avance. Les produits (multiplicateur de charge) passent par un `i64` intermédiaire (ADR 0002).
10. **Replays** (complète l'ADR 0008 et le point 8 de l'ADR 0009) : jeu numéro **2** (`PLATFORM_GAME_ID`), options vides (longueur 0), **2 à 8 joueurs**. `GameSetup` gagne `player_range() -> (u8, u8)` : bac à sable (1, 8), Sabre (2, 2), Roi (2, 8). L'erreur `GamePlayerCount { game, expected, got }` reste telle quelle pour un jeu à nombre exact ; un jeu à plage rend une erreur nouvelle, `GamePlayerRange { game, min, max, got }`, dans les quatre types d'erreur. Les tests de la spec 003 ne changent donc pas. L'ordre des contrôles de contenu ne change pas. La version du format reste 1 : la structure des octets est la même, un programme ancien refuse le jeu 2 par l'erreur existante « jeu inconnu » (même raisonnement que l'ADR 0013).
11. **`SIM_VERSION`, `platform.sbr`, `FROZEN_PLATFORM_RUN`** : même règle que le point 9 de l'ADR 0009. La version reste à 3 tant que le Roi n'a pas de replay figé : ajouter un jeu ne change aucune somme existante. Dès que `crates/sb_replay/tests/data/platform.sbr` existe (tâche 21), toute règle du Roi qui change une somme monte la version et suit la procédure de l'ADR 0002, avec `platform.sbr` (régénéré par `SB_REPLAY_RECORD=1 cargo test -p sb_replay --test frozen_replays`) et `FROZEN_PLATFORM_RUN` (`crates/sb_sim/tests/platform.rs`) en plus dans la liste. L'ADR 0002 est accepté : sa liste n'est pas modifiée ici, elle se lit avec ces deux ajouts jusqu'à l'accord de Tom. Le regroupement des montées de version reste la question T11.
12. **Le jeu ne sait rien du réseau.** Aucune information de déconnexion n'entre dans `sb_sim` (ADR 0014 ; décision de Tom du 19 décembre : une déconnexion finit la session du groupe).

### Partie B : fixé par la fiche, en attente

« Fixé » : la valeur est écrite dans la fiche, à la page dite. « En attente » : ce qui manque pour coder la règle. Est en attente toute valeur marquée (P) dans la spec 006 et toute valeur contredite par un autre document. « Sans question » : le manque n'est couvert par aucune question H ou T de la spec.

| Règle | Fixé par la fiche (page) | En attente | Bloqué par |
|---|---|---|---|
| Joueurs | « De 2 à 8 joueurs » (p. 6) | Rien | — |
| Kit | « course, saut et double saut. Pas de dash ni d'accroche au plafond » (p. 6) | Glissade au sol, bunnyhop, glissade et saut muraux contre le flanc : gardés ou coupés. Moyen de couper l'accroche sous la plateforme | H2 ; point 7 (Tom) |
| Plateforme de départ | 1 400 px de large (p. 6) ; « centrale » (p. 6) ; « toujours plate » (p. 7) | Épaisseur, hauteur du dessus, cadre | T7, H12 ; épaisseur et hauteur sans question |
| Rétrécissement | 15 % de la largeur de départ, soit 210 px, « toutes les 10 s », 600 images ; « par les bords » (p. 6) | 10 s ou 15 s : le GDD dit 15 s, la réponse S3 (10 s) est provisoire et non validée par Hugo. Répartition entre les deux bords. D'un coup ou progressif | H3 |
| Largeur minimale | 300 px (p. 6) ; « À 50 s, la plateforme rétrécit d'un coup jusqu'à la largeur minimale » (p. 7), soit le pas 3 000 | Position des bords (répartition) | H3 |
| Annonce | « bord annoncé en rouge à 30 % 1 s avant » (p. 6), soit 60 pas | Sens de « rouge à 30 % ». Annonce aussi à 50 s | H3 |
| Départs | « répartis à égale distance sur la plateforme » (p. 7) | Formule (un joueur sur chaque bord ou non), ordre des emplacements, regard | H14 ; formule et regard sans question |
| Élimination | « Passer sous le bas de l'écran élimine » (p. 7) | Où est le bas de l'écran (cadre). Boîte entière ou pieds. Côtés et haut | T7, H12 |
| Fin du temps | « À 70 s, s'il reste plusieurs joueurs, ils partagent la première place » (p. 7), soit le pas 4 200 | Rien | — |
| Égalité | « Deux joueurs qui tombent à la même image sont à égalité » (p. 7) | Place du joueur suivant (1, 2, 2, 4 ou 1, 2, 2, 3) | H1 |
| Classement | « le dernier debout gagne » (p. 6) ; « Les points suivent l'ordre d'élimination » (p. 7) | Barème. Bonus dans le classement ou à part. Une manche ou trois | H1, H11 |
| Bonus | 1 point « au dernier joueur qui l'a touché dans les 3 s avant sa chute » (p. 7), soit 180 pas | « Chute » : l'élimination ou la sortie de la plateforme. Borne comprise ou non. Un attaquant paré est-il « touché » | H1 ; sens de « chute » sans question |
| Coup : durées | Préparation 6, actif 4, récupération 12 (100, 67 et 200 ms, p. 6) | Coup permis en l'air ou non (la fiche ne dit « en l'air » que pour le coup vers le bas) | H5 |
| Coup : portée | « 90 px devant soi » (p. 7) | Origine des 90 px (milieu du corps ou bord de la boîte), hauteur de la zone, zones des coups vers le haut et vers le bas, plusieurs cibles, coups croisés | H5 ; origine sans question |
| Projection | « 900 px/s vers l'extérieur et 300 px/s vers le haut » ; « toujours la même, quel que soit le nombre de coups reçus » (p. 7) | Sens de « extérieur ». Vitesse **remplacée ou ajoutée**. Contrôle de la cible ensuite | H4, H9 ; remplacée ou ajoutée sans question |
| Trois coups | Normal : « poussée horizontale ». Vers le haut : 1 000 px/s vers le haut et 200 px/s vers l'extérieur. Vers le bas en l'air : 800 px/s vers le bas (p. 7) | Direction lue à l'appui ou au coup actif. « En l'air » : l'attaquant ou la cible. Bas et Action au sol. Vitesse horizontale de la cible après un coup vers le bas | H4, H5 ; les trois derniers sans question |
| Coup chargé | « maintenir Action jusqu'à 0,6 s multiplie la projection jusqu'à 1,8, mais on avance à moitié vitesse et on est visible en train de charger » (p. 7) : 36 pas, 1,8 au plus, demi-vitesse | Courbe. Début du compte (appui ou fin de préparation). Départ automatique. En l'air. Parable. Mécanisme de la demi-vitesse | H6, T1 |
| Parade | Fenêtre 7 (120 ms) ; ratée : 18 « vulnérable » (300 ms) (p. 7) | **Bouton** : la fiche n'en nomme aucun. Au sol, en l'air. Ce que « vulnérable » interdit. De dos. Action et parade au même pas | H7 ; bouton sans question |
| Parade réussie | « L'attaquant est projeté à sa place » (p. 7) | Quelle projection (sens, charge). Récupération de l'attaquant | H7 |
| Accroche au rebord | « un joueur qui tombe près du bord s'y accroche automatiquement jusqu'à 1 s, puis remonte avec Saut. Un coup vers le bas le décroche. » (p. 7) : 60 pas au plus | Toutes les distances de « près du bord ». Fin des 60 pas. Remontée. Délai après un coup. Autres coups. Rétrécissement | H8 |
| Autres effets | La fiche ne dit rien de l'arrêt sur image, de l'invincibilité ni de l'étourdissement | Tout | H9 |
| Éliminés | « Les éliminés regardent simplement la fin de la manche » (p. 7) | Rien dans la simulation (corps figé) ; affichage | H12 |
| Déconnexion | « un bot simple reprend le stickman […] Les autres peuvent voter une pause » (p. 7) | Non suivi : la session finit pour le groupe (Tom, 19 décembre). Hors de `sb_sim` | H10 |
| Réseau | « rollback à 8 joueurs, avec les mêmes réglages que le sabre » (p. 7) : 2 images de délai, 8 de prédiction (p. 6) | Rien ; ADR 0014 | — |

Trois règles seulement sont entièrement fixées : le nombre de joueurs, la fin à 70 s et l'égalité de deux chutes à la même image. Aucune ne fait un jeu à elle seule.

### Ce qui est codable aujourd'hui

Question posée : la tâche peut-elle être codée **en entier** avec les seules valeurs de la fiche, sans aucun choix (P) ?

| Tâche | Verdict | Ce qui bloque |
|---|---|---|
| 11, squelette | **Non** | H1 (égalités), H2 (kit), H3 (période, répartition, annonce), H12 et T7 (cadre, donc bas de l'écran), H14 (ordre des départs). Sans question : formule et regard des départs, épaisseur et hauteur de la plateforme, accroche sous la plateforme. Sans hauteur ni cadre, on ne peut même pas poser un joueur sur la plateforme |
| 12, coups | **Non** | Tâche 11 ; H4, H5, H9 ; H1 pour le bonus. Sans question : vitesse remplacée ou ajoutée, « en l'air » de qui, sens de « chute » |
| 13, parade | **Non** | Tâche 12 ; H7. Sans question : le bouton |
| 14, accroche | **Non** | Tâche 12 ; H8 : aucune distance n'est dans la fiche |
| 15, coup chargé | **Non** | Tâche 12 ; H6 ; T1 (et le kit ne se touche pas cette session) |
| 16, `sb_replay` | **En partie** | Aucune valeur de design : le numéro 2, les options vides et la plage de 2 à 8 viennent de la fiche et du point 10. Mais la variante du Roi a besoin du type `PlatformKing`, donc de la tâche 11. Seule la plage de joueurs par jeu (`player_range`, `GamePlayerRange`, bac à sable et Sabre inchangés, anciens fichiers relus) est codable seule. Sa dépendance à la tâche 8 de la spec 005 est levée (`docs/a-relire-hugo.md`) |
| 21, match entier et fichiers figés | **Non** | Tâches 11 à 16 ; « règles finales » ; sa partie déconnexion suppose une politique que Tom a écartée |

**Aucune tâche de règles ne passe.** La seule pièce codable sans prendre un choix (P) est la moitié générique de la tâche 16, qui n'a pas d'utilisateur tant que le Roi n'existe pas. Écrire à part les constantes fixées (6, 4, 12, 7, 18, 36, 180, 4 200) donnerait du code mort : non recommandé.

Le plus court chemin vers la tâche 11 : les réponses à H1, H2, H3, H12, H14 et T7, plus les quatre manques sans question (départs, épaisseur, hauteur, accroche sous la plateforme).

## Alternatives écartées

- **Couper le dash par un drapeau de `KitTuning`** : on perd une coupure visible dans le réglage du kit, qui ne dépend pas d'un filtre à ne jamais oublier. Écartée, car le Sabre filtre déjà ses entrées et le kit n'a pas à changer pour ça. Elle reste ouverte pour l'accroche sous la plateforme, où le filtrage a un trou (point 7).
- **Une plateforme faite de plusieurs solides constants**, des tranches retirées à chaque palier : on perd une arène constante, lue une seule fois par Godot comme le veut l'ADR 0006, et aucune vue nouvelle. Écartée, car les paliers seraient figés dans la géométrie (chaque réponse à H3 redessine l'arène), l'état garderait quand même la liste des tranches en place, les joints entre tranches passeraient sous les pieds, et un rétrécissement progressif serait impossible.
- **`Arena` avec des solides qui changent, relue par Godot à chaque image** : on perd un seul chemin de lecture pour tous les solides. Écartée, car `Arena` est hors de l'état (le rollback ne la sauvegarde pas) et la changer demande l'accord de Tom (ADR 0006).
- **`ArenaId::Platform` avec la plateforme de départ dans `solids`** : on perd un bac à sable jouable sur la plateforme du Roi, utile pour régler le ressenti. Écartée, car Godot la dessinerait deux fois ou aurait besoin d'un cas particulier, et la constante serait fausse dès le premier palier.
- **Champs du Roi dans `PlayerView` et `Pose`** : on perd une seule vue à lire. Écartée pour la raison de l'ADR 0009 : `PlayerView` grossirait à chaque jeu.
- **Retirer les éliminés du `Vec`** : on perd un état et des boucles plus courts. Écartée, car l'emplacement sert d'indice aux entrées, aux vues et au classement.
- **Changer le champ `expected` de `GamePlayerCount` en plage** : on perd une seule erreur au lieu de deux. Écartée, car les tests de la spec 003 lisent ce champ et ne doivent pas changer (critère 31).

## Conséquences

- Facile : `godot-dev` connaît la forme de la plateforme et de la bande annoncée avant les règles ; aucune réponse de Hugo sur le rétrécissement ne change `PlatformView`. Le kit, `Arena` et les types de l'ADR 0006 ne bougent pas. Les duels et leurs replays ne changent pas.
- Difficile : le pont a un troisième jeu à distinguer et un solide à dessiner depuis une vue. Les vues par joueur ne sont pas fixées : `godot-dev` ne peut pas commencer les poses avant les réponses.
- Risque accepté : un bac à sable sur `ArenaId::Platform` est valide et inutile (rien de solide).
- Non tranché, à écrire dans la spec avant la tâche 11 : un bord qui disparaît sous les pieds laisse-t-il la tolérance de bord du kit (5 images) ? Selon que le jeu relit ou non les contacts après le changement, la réponse diffère.
- Chaque réglage du Roi après le replay figé montera `SIM_VERSION` et réenregistrera tous les fichiers figés, ceux du bac à sable et du Sabre compris (ADR 0009, conséquences).

## Questions ouvertes

Les questions H1 à H14 et T1 à T11 de la spec 006 restent posées telles quelles. S'y ajoutent celles que la spec ne pose pas.

Pour Hugo :

- Bouton de la parade au Roi : la fiche n'en nomme aucun, et la p. 1 ne connaît que quatre boutons. Le bouton parade de l'ADR 0013, ou Défense, libre puisque le dash est coupé ?
- La projection remplace-t-elle la vitesse de la cible, ou s'y ajoute-t-elle ?
- « Coup normal (poussée horizontale) » et « 900 px/s vers l'extérieur et 300 px/s vers le haut » : la ligne « Projection » du tableau est-elle bien le coup normal ?
- « Coup vers le bas en l'air » : est-ce l'attaquant qui est en l'air ? Que donne Bas avec Action au sol ? La cible garde-t-elle sa vitesse horizontale ?
- « Dans les 3 s avant sa chute » : la chute est-elle l'élimination ou le moment où le joueur quitte la plateforme ?
- Départs « à égale distance » : avec un joueur sur chaque bord ou non ? Vers où regardent-ils ?
- Épaisseur de la plateforme et hauteur de son dessus dans le cadre : elles règlent le temps de chute avant l'élimination.
- Tolérance de bord quand le sol disparaît sous les pieds à un rétrécissement.
- Choix (P) de la spec sans question : déplacement libre pendant une parade ratée ; Action et parade au même pas ; action de la cible annulée par un coup ; départage du « dernier touché » entre deux attaquants du même pas.

Pour Tom :

- Accroche sous la plateforme : filtrage de l'entrée malgré son trou, ou drapeau dans `KitTuning` (à voir avec T1) ?
- Noms proposés : `games/platform.rs`, `PlatformKing`, `ArenaId::Platform = 3`, `GamePlayerRange`.
- Liste de la procédure de l'ADR 0002 (accepté) : une note pour y ajouter `platform.sbr` et `FROZEN_PLATFORM_RUN` au moment de la tâche 21 ?
- La spec 006 se contredit : son en-tête dit qu'aucune règle qui dépend d'un (P) n'est codée avant Hugo, sa section « Questions pour Hugo » dit que tout est codé au plus simple en attendant. La consigne du 19 décembre suit l'en-tête ; la spec est à corriger.
- La tâche 21 et le critère 25 supposent une partie qui continue après une déconnexion : à réécrire depuis le choix de l'option 3.
