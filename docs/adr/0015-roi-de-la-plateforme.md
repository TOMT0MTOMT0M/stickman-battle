# 0015 — Le Roi de la plateforme dans `sb_sim` : module, état, vues, replays

> **Nom du jeu (Hugo, 20/12/2026)** : Hugo renomme ce jeu **« Last Stand »** (ex-« Roi de la plateforme »). Les nouvelles phrases disent « Last Stand » ; le titre et les anciennes phrases gardent « Roi ». Le fichier et les identifiants du code ne changent pas (`games/platform.rs`, `PlatformKing`, `ArenaId::Platform`, `platform.sbr`, `FROZEN_PLATFORM_RUN`).

- Statut : Accepté par Tom le 21 décembre 2026 (partie A, avec les décisions des points 7, 8 et 11 ci-dessous ; écrit en autonomie le 19 décembre 2026). **Mise à jour du 20 décembre 2026 : Hugo a répondu aux questions de règles (réponses 1 à 25 et 27 à 32 du PDF « Questions pour Hugo »). La partie B n'attend plus Hugo, sauf les points ouverts listés plus bas.**
- Date : 2026-12-19 (partie B mise à jour le 2026-12-20)
- Décideurs : Tom (tech lead) pour la partie A ; Hugo pour toutes les règles de la partie B (réponses du 20/12/2026 appliquées)

## Contexte

Le jalon 4 (spec 006, tâche 10) demande le premier jeu de groupe : le Roi de la plateforme, de 2 à 8 joueurs (fiches du prototype, p. 6 et 7, seule source des règles). `sim-dev`, `godot-dev` et `sb_replay` ont besoin de savoir où vit le jeu, ce qu'il expose et quel numéro il porte, avant le code.

Deux choses sont nouvelles par rapport au Sabre (ADR 0009) :

- Un **solide qui change pendant la partie**. L'ADR 0006 (section 4) met les solides dans `Arena`, constante lue une seule fois par Godot. La plateforme du Roi rétrécit : elle ne peut pas y rester.
- Un **nombre de joueurs variable**. `sb_replay` ne sait dire qu'un nombre exact par jeu (`required_players`, ADR 0008 et 0009 point 8).

Consigne de Tom pour la session du 19 décembre : **aucune question de game design n'est tranchée ici, et aucun choix (P) de la spec 006 n'est pris à la place de Hugo.** (Le 20 décembre, Hugo a tranché ces questions : la partie B recopie ses valeurs, marquées « Hugo, 20/12 ».) L'ADR a donc deux parties. La partie A propose ce qui ne dépend d'aucune règle. La partie B dit, règle par règle, ce que la fiche fixe et ce qui manque. Chaque valeur de la partie B a été relue dans le PDF de la fiche, pas recopiée de la spec.

Lu dans le code le 19 décembre, sans rien exécuter :

- `Obstacles<'a> { solids: &'a [Rect] }` (`collision.rs`) accepte une tranche de n'importe quelle durée de vie. Un jeu peut donc donner au kit un solide construit à chaque pas depuis son état, sans toucher au kit ni à `Arena`.
- Le kit accroche au plafond dès que `jump.held`, `on_ceiling`, en l'air, boîte debout (`movement.rs`, `hang`). Le **dessous de la plateforme est un plafond** pour un joueur passé dessous. La spec 006 (critère 3) disait l'accroche « sans objet (aucun plafond) » : c'était faux, voir le point 7 ; Hugo a depuis interdit l'accroche sous la plateforme (réponse 19).
- `SIM_VERSION` vaut 3. `KitTuning` n'a qu'un champ (`dash_cooldown`).

## Décision

### Partie A : décisions techniques proposées

1. **Module et nom.** `crates/sb_sim/src/games/platform.rs`, type `PlatformKing`. « Platform » seul désignerait à la fois le jeu et son solide. Les fichiers figés gardent les noms de la spec : `platform.sbr`, `FROZEN_PLATFORM_RUN`.
2. **Ni `StepInput`, ni `PlayerView`, ni `Pose`, ni `Arena`, ni le trait `MiniGame` ne changent.** Le jeu ajoute ses vues à côté de `PlayerView`, comme le Sabre.
3. **État** : petit, clonable, sans flottant, sans `HashMap`. Les règles de Hugo du 20/12 ajoutent à `Contender` : le pas de la dernière sortie de la plateforme (départage des éliminations simultanées), le nombre de poussées, la perte de contrôle en l'air restante (18 pas), et les derniers touchants du même pas (plusieurs attaquants possibles).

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

   **Note du 21/12/2026 (tâche 11, squelette, points 3 et 4)** : le code ne garde pas de champ `ledge` dans l'état. La plateforme ne dépend que du numéro du pas, qui est dans l'état et dans la somme : `games::last_stand::platform_at(step)` la calcule à chaque pas, comme le multiplicateur de la mort subite. Le jour où une règle la fera dépendre d'un événement (pause, bot, palier décalé), il faudra un champ dans l'état et dans la somme, et monter `SIM_VERSION` (ADR 0002).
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
pub struct RoundView { pub steps_left: u16, pub in_play: u8, pub over_at: u32 /* + état de mort subite et son multiplicateur de projection (spec 006, critère 7 ; Hugo, 20/12, série 2, n° 18) */ }
```

   La bande annoncée est `[left, next_left[` et `[next_right, right[`. Cette forme ne suppose rien : rétrécissement symétrique ou non, d'un coup ou progressif, annonce de n'importe quelle durée. Pour un changement d'un coup, le jeu met `prev_* = *` au pas du changement (rien à interpoler, même règle que la réapparition de l'ADR 0006). Les signaux ponctuels restent des numéros de pas. Les énumérations ont des numéros explicites qui ne changent plus une fois écrits. Les champs propres à une règle (action, charge, accroche, dernier touché, bonus) sont ajoutés par la tâche de cette règle, pas ici.
6. **`ArenaId::Platform = 3`**, numéro réservé. L'arène porte `frame` et `bounds` ; `solids` est **vide** (le chemin existant de Godot ne dessine alors rien, sans cas particulier) ; `spawn` vaut le milieu du dessus de la plateforme de départ et ne sert pas au jeu. Les valeurs de `frame` et de `bounds` attendent T7 et H12. `sb_replay::arena_number` reçoit le numéro 3, que le compilateur réclame.
7. **Coupures du kit par filtrage de l'entrée**, comme le Sabre (ADR 0009 point 4). Le Roi retire Défense de l'entrée donnée au kit, à chaque pas : le kit ne démarre jamais de dash, `KitTuning` ne change pas, le Roi passe `SHEET_TUNING`. **Accroche sous la plateforme** : la fiche l'interdit (p. 6), le kit la permet. Le filtrage (retirer `jump.held` quand le corps touche un plafond) a deux défauts lus dans le code : il coupe aussi la gravité réduite au sommet pour ce pas (`apex_left`), et il laisse passer le cas d'une boîte qui se relève pendant le pas (contacts relus dans le kit). Le moyen sûr est un drapeau du kit. **Règle décidée par Hugo le 20/12 (réponse 19) : pas d'accroche sous la plateforme.** **Mécanisme décidé par Tom (21/12)** : deux drapeaux de `KitTuning`, l'accroche au plafond et le bunnyhop (que Hugo coupe en plus du dash, réponse 2), actifs dans `SHEET_TUNING` et au Sabre, coupés au Last Stand. Le dash reste coupé par filtrage de Défense.
8. **Paramètre de vitesse du kit : décidé par Tom le 21/12 (T1).** Mécanisme décrit pour que Tom puisse répondre : `KitTuning` gagnerait un champ, un pourcentage de la vitesse de course, 100 dans `SHEET_TUNING` et dans le réglage du Sabre. `KitTuning` est déjà un argument de `movement::step` et non de l'état : le Roi passerait une valeur par joueur et par pas. À 100, la division tombe juste et toutes les sommes existantes doivent rester identiques (`FROZEN_LONG_RUN`, `FROZEN_SABRE_RUN`, replay de référence, replays figés). Hugo a répondu (réponse 6 d, 20/12) : demi-vitesse **au sol comme en l'air**. Tom a répondu oui (21/12) : le champ est ajouté avec les deux drapeaux du point 7.
9. **Ordre d'un pas** (squelette, celui du Sabre) : `step += 1` ; plateforme (`prev_*`, puis le changement dû à ce pas, avant tout déplacement) ; chaque joueur en jeu dans l'ordre des emplacements, entrée filtrée puis kit ; actions du jeu ; coups résolus pour tous à la fois, d'après les positions d'après le déplacement (squelette : la réponse à H5 peut le changer) ; éliminations ; fin de manche. Contrainte technique : **aucun résultat ne dépend de l'ordre des emplacements** ; quand deux écritures visent le même champ au même pas, la règle de départage est écrite dans la spec avant le code. Un éliminé garde son corps figé (`prev_pos = pos`), ses entrées sont ignorées (provisoire : H12 dit ce que devient un éliminé). Après la fin, seul `step` avance. Les produits (multiplicateur de charge) passent par un `i64` intermédiaire (ADR 0002).
10. **Replays** (complète l'ADR 0008 et le point 8 de l'ADR 0009) : jeu numéro **2** (`PLATFORM_GAME_ID`), options vides (longueur 0), **2 à 8 joueurs**. `GameSetup` gagne `player_range() -> (u8, u8)` : bac à sable (1, 8), Sabre (2, 2), Roi (2, 8). L'erreur `GamePlayerCount { game, expected, got }` reste telle quelle pour un jeu à nombre exact ; un jeu à plage rend une erreur nouvelle, `GamePlayerRange { game, min, max, got }`, dans les quatre types d'erreur. Les tests de la spec 003 ne changent donc pas. L'ordre des contrôles de contenu ne change pas. La version du format reste 1 : la structure des octets est la même, un programme ancien refuse le jeu 2 par l'erreur existante « jeu inconnu » (même raisonnement que l'ADR 0013).
11. **`SIM_VERSION`, `last_stand.sbr`, `FROZEN_LAST_STAND_RUN`** (noms décidés par Tom le 21/12 : le code prend le nom « Last Stand » ; lire ces noms partout où cet ADR écrit `platform`) : même règle que le point 9 de l'ADR 0009. **Tom (21/12) : la version passe de 8 à 9 avec les règles du Last Stand**, même si aucune somme existante ne change. Depuis que `crates/sb_replay/tests/data/last_stand.sbr` existe (tâche 21, 21/12), toute règle du Roi qui change une somme monte la version et suit la procédure de l'ADR 0002, avec `last_stand.sbr` (régénéré par `SB_REPLAY_RECORD=1 cargo test -p sb_replay --test frozen_replays`) et `FROZEN_LAST_STAND_RUN` (`crates/sb_sim/tests/last_stand.rs`) en plus dans la liste. La tâche 21 a ajouté ces deux noms à la liste de l'ADR 0002. Le regroupement des montées de version reste la question T11.
12. **Le jeu ne sait rien du réseau.** Aucune information de déconnexion n'entre dans `sb_sim` (ADR 0014 ; décision de Tom du 19 décembre : une déconnexion finit la session du groupe). **À revoir (Hugo, 20/12, réponses 22 et 24) :** Hugo veut qu'un bot reprenne le stickman d'un joueur parti, que la manche continue et que les points du bot comptent pour le joueur parti. Cela demande que la simulation sache quels emplacements sont repris par un bot. Cette partie du point 12 tient seulement pour le prototype (arrêt de la partie pour tous, toléré par Hugo). Décision pour l'architecte et Tom, tâche 25 de la spec 006.

    **Note du 27/12/2026 (ADR 0021, spec 013)** : revu, et le point 12 tient en entier. La simulation ne sait **pas** quels emplacements sont repris par un bot : le bot est une fonction pure de l'état, `bot_input(slot)`, dont `sb_net` donnera le résultat au jeu comme une entrée ordinaire. `is_active(slot)` dit si les entrées d'un joueur comptent encore.
    - **Aujourd'hui** : les deux fonctions sont dans `games/last_stand.rs` et `games/last_stand/bot.rs`, mais `sb_net` ne les appelle pas. Un départ arrête la partie pour tous.
    - **Quand les tâches réseau et la tâche 16 (pont) de la spec 013 seront faites** (après tous les mini-jeux, Tom, 25/12/2026) : le bot reprend et la manche continue. L'écart avec la réponse de Hugo est repoussé, pas annulé.

### Partie B : fixé par la fiche et par Hugo (20/12/2026)

« Fixé » : la valeur est écrite dans la fiche (page dite) ou décidée par Hugo le 20 décembre 2026 (numéro de réponse du PDF « Questions pour Hugo »). « Reste ouvert » : ce qui manque encore pour coder la règle. Avant le 20/12, toute valeur marquée (P) dans la spec 006 ou contredite par un autre document était « en attente » ; Hugo a répondu à toutes ces questions (sauf celles listées en fin de section).

| Règle | Fixé (fiche p. ; Hugo, 20/12) | Reste ouvert | Réponse |
|---|---|---|---|
| Joueurs | « De 2 à 8 joueurs » (p. 6) | Rien | — |
| Kit | « course, saut et double saut. Pas de dash ni d'accroche au plafond » (p. 6). **Hugo (20/12) : dash et bunnyhop coupés ; glissade au sol, glissade et saut contre le flanc gardés.** Pas d'accroche sous la plateforme. Coyote (environ 0,1 s) aussi quand le sol disparaît | Moyen de couper le bunnyhop et l'accroche sous la plateforme (point 7, Tom) ; valeur du coyote tranchée : 5 pas, celle du kit (Hugo, 20/12, série 2, n° 25) | 2, 19, 20, série 2 n° 25 |
| Plateforme de départ | 1 400 px de large, « centrale », « toujours plate » (p. 6 et 7). **Hugo (20/12) : 16 px d'épaisseur, dessus à 560 px du haut de l'écran, à ajuster en test.** Marge visible autour de la plateforme | Dimensions exactes du cadre élargi (Tom, T7 tranché sur le principe) | 11, 18 |
| Rétrécissement | 15 % de la largeur de départ, soit 210 px, « par les bords » (p. 6). **Hugo (20/12) : un palier toutes les 10 s ; 105 px retirés de chaque côté, d'un coup.** La contradiction avec le GDD (15 s) est tranchée à 10 s | Rien | 3 |
| Largeur minimale | 300 px (p. 6) ; « À 50 s, la plateforme rétrécit d'un coup jusqu'à la largeur minimale » (p. 7), soit le pas 3 000. **Hugo (20/12) : le palier final à 300 px est annoncé aussi** | Rien | 3 |
| Annonce | « bord annoncé en rouge à 30 % 1 s avant » (p. 6), soit 60 pas. **Hugo (20/12) : le bord qui va disparaître passe en rouge pâle (30 %) 1 s avant** | Rien | 3 |
| Départs | « répartis à égale distance sur la plateforme » (p. 7). **Hugo (20/12) : places tirées au sort (même tirage partout), à égale distance, un espace libre aux deux bouts, tout le monde regarde vers le centre** | Rien. **Hugo (20/12, 2e série, n° 19) : on coupe la plateforme en N + 1 parts égales ; un joueur au centre regarde d'un côté tiré au sort** | 12, série 2 n° 19 |
| Élimination | « Passer sous le bas de l'écran élimine » (p. 7). **Hugo (20/12) : le joueur éliminé éclate en traits** | Bas de l'écran du cadre élargi. Côtés et haut (P : aucune limite) | 11 |
| Fin du temps | La fiche disait « À 70 s, s'il reste plusieurs joueurs, ils partagent la première place » (p. 7), soit le pas 4 200. **Hugo (20/12, 2e série, n° 18) : règle nouvelle, la mort subite : à 70 s, s'il reste plusieurs survivants, les coups repoussent plus fort jusqu'à ce qu'il n'en reste qu'un ; projection ×1,5 à 70 s, puis +0,25 toutes les 5 s ; annonce « MORT SUBITE », la musique monte ; pas de première place partagée** | Plafond éventuel du multiplicateur, cumul avec la charge (P : les deux se multiplient) | série 2 n° 18 |
| Égalité | La fiche : « Deux joueurs qui tombent à la même image sont à égalité » (p. 7). **Hugo (20/12) : pas d'égalité ; départage par celui qui a quitté la plateforme le plus tard, puis par le plus de poussées, puis par un tirage identique sur toutes les machines** | Rien. **Hugo (20/12, 2e série, n° 24) : on compte la dernière sortie de la plateforme ; une poussée est un coup qui a fait tomber quelqu'un** | 1 c, série 2 n° 24 |
| Classement | « le dernier debout gagne » (p. 6) ; « Les points suivent l'ordre d'élimination » (p. 7). **Hugo (20/12) : points de la place + 1 par poussée ; le classement de la manche suit l'ordre d'élimination, les poussées ne font qu'ajouter des points. 3 manches avec points cumulés** | Moment du codage de l'enchaînement (jalon 4 ou 6) | 1 a, 1 b, 10 |
| Bonus | 1 point « au dernier joueur qui l'a touché dans les 3 s avant sa chute » (p. 7), soit 180 pas. **Hugo (20/12) : les 3 s sont comptées jusqu'au passage sous l'écran ; un coup paré ne compte pas comme une touche ; une parade qui fait tomber l'attaquant rapporte le bonus à celui qui a paré ; deux attaquants qui touchent en même temps ont tous les deux le bonus** | Rien | 17, 21 d |
| Coup : durées | Préparation 6, actif 4, récupération 12 (100, 67 et 200 ms, p. 6) | Rien (coup permis en l'air : oui, la fiche ne l'interdit pas) | — |
| Coup : portée | « 90 px devant soi » (p. 7). **Hugo (20/12) : zone sur toute la hauteur du corps ; coup haut au-dessus de la tête, coup bas sous les pieds ; direction prise à l'appui ; un coup peut toucher plusieurs joueurs ; deux joueurs qui se frappent en même temps sont touchés tous les deux, sans choc** | **Hugo (20/12, 2e série, n° 21) : coup haut jusqu'à 48 px au-dessus de la tête, coup bas jusqu'à 48 px sous les pieds** (bandes de 48 px sur 90 px de large : P) ; origine des 90 px | 5, série 2 n° 21 |
| Projection | « 900 px/s vers l'extérieur et 300 px/s vers le haut » ; « toujours la même, quel que soit le nombre de coups reçus » (p. 7). **Hugo (20/12) : « extérieur » = le sens où regarde l'attaquant ; la propulsion remplace la vitesse du joueur ; 900 et 300 sont bien les valeurs du coup normal ; le joueur touché n'a plus de contrôle en l'air pendant 0,3 s (18 pas), puis il le retrouve** | Rien. **Hugo (20/12, 2e série, n° 22) : pendant les 0,3 s sans contrôle, ni double saut, ni coup, ni parade** | 4, 9, 14, 15, série 2 n° 22 |
| Trois coups | Normal : « poussée horizontale ». Vers le haut : 1 000 px/s vers le haut et 200 px/s vers l'extérieur. Vers le bas en l'air : 800 px/s vers le bas (p. 7). **Hugo (20/12) : pour le coup vers le bas, l'attaquant est en l'air ; Bas + coup au sol donne un coup normal ; la cible tombe tout droit, sans vitesse horizontale** | Rien | 16 |
| Coup chargé | « maintenir Action jusqu'à 0,6 s multiplie la projection jusqu'à 1,8, mais on avance à moitié vitesse et on est visible en train de charger » (p. 7). **Hugo (20/12) : jusqu'à 0,6 s, linéaire de ×1 à ×1,8 ; le coup ne part pas tout seul, il faut lâcher le bouton ; au maximum la charge est gardée tant qu'on tient ; mi-vitesse au sol comme en l'air ; le coup chargé peut être paré** | Mécanisme de la demi-vitesse (T1) | 6 |
| Parade | Fenêtre 7 (120 ms) ; ratée : 18 « vulnérable » (300 ms) (p. 7). **Fenêtre de 14 pas depuis `SIM_VERSION` 11 (Tom, 25/12/2026, (P) à confirmer par Hugo ; alternative 9) ; ratée inchangée.** **Hugo (20/12) : même bouton qu'au Sabre (clic droit / B), le bouton du dash ne fait rien ; on ne bouge pas pendant une parade ratée ; coup et parade au même instant : la parade part ; on ne peut pas parer de dos** | Rien | 7 c, 13, 21 a, 21 b |
| Parade réussie | « L'attaquant est projeté à sa place » (p. 7). **Hugo (20/12) : l'attaquant paré reçoit la projection qu'aurait reçue sa victime, dans le sens opposé, sans étourdissement** | Rien. **Hugo (20/12, 2e série, n° 23) : l'attaquant paré va au bout de sa récupération** | 7 a, série 2 n° 23 |
| Accroche au rebord | « un joueur qui tombe près du bord s'y accroche automatiquement jusqu'à 1 s, puis remonte avec Saut. Un coup vers le bas le décroche. » (p. 7). **Hugo (20/12) : accroche à 24 px du flanc, de 16 px au-dessus à 48 px au-dessous du dessus de la plateforme ; au bout d'1 s le joueur lâche ; accroche interdite 0,5 s après un coup ; la remontée compte comme le premier saut, le double saut reste disponible ; pas d'accroche sous la plateforme** | Autres coups et rétrécissement qui décrochent (P : oui) | 8, 19 |
| Autres effets | La fiche ne dit rien de l'arrêt sur image, de l'invincibilité ni de l'étourdissement. **Hugo (20/12) : l'action d'une cible touchée est annulée ; perte de contrôle en l'air de 0,3 s** | Arrêt sur image : non demandé (P : aucun) | 9, 21 c |
| Éliminés | « Les éliminés regardent simplement la fin de la manche » (p. 7). **Hugo (20/12) : éclatement en traits à l'élimination ; marge visible pour les voir tomber** | Rien dans la simulation (corps figé) ; affichage | 11 |
| Déconnexion | « un bot simple reprend le stickman […] Les autres peuvent voter une pause » (p. 7). **Hugo (20/12) : le bot reprend tout de suite ; vote de pause de 60 s au plus ; on n'attend pas un joueur éliminé ; la manche continue avec le bot, les points du bot comptent pour le joueur parti ; aucune pénalité au départ ; arrêter la partie pour tous toléré dans le prototype seulement** | Mécanisme (point 12 de la partie A) ; hors de `sb_sim` pour l'instant. **27/12/2026 : mécanisme décidé (ADR 0021), bot écrit dans `sb_sim`, pas en service en ligne : note du point 12** | 22, 24 |
| Réseau | « rollback à 8 joueurs, avec les mêmes réglages que le sabre » (p. 7) : 2 images de délai, 8 de prédiction (p. 6). **Hugo (20/12) : rollback partout, plan B seulement là où il ne tient pas, jeu par jeu ; essai d'autres réglages avant le plan B** (ADR 0016) | Rien ; ADR 0014 | 27, 30, 31 |

Après le 20 décembre, la fiche et Hugo fixent toutes les règles du Last Stand, sauf les points listés dans « Questions ouvertes ». Le tableau ne contient plus de (P) tranché : ceux qui restent sont écrits « P » dans la colonne de droite.

### Ce qui est codable aujourd'hui

Question posée : la tâche peut-elle être codée **en entier** avec les valeurs de la fiche et les réponses de Hugo du 20/12, sans aucun choix (P) ?

| Tâche | Verdict (20/12) | Ce qui reste |
|---|---|---|
| 11, squelette | **Oui, après deux petites décisions** | Plus de formule ni de regard à décider (2e série, n° 19) ; cadre élargi : stickmen de 110 px, marge d'environ 10 %, bas éliminatoire qui descend avec le cadre (n° 20), valeurs exactes à écrire ; départage sur la dernière sortie (n° 24) ; mécanisme de la coupure du bunnyhop et de l'accroche sous la plateforme (Tom, point 7) |
| 12, coups | **Oui** | Tâche 11 ; zones haute et basse fixées à 48 px (2e série, n° 21), perte de contrôle fixée (n° 22) |
| 13, parade | **Oui** | Tâche 12 ; l'attaquant paré va au bout de sa récupération (2e série, n° 23) |
| 14, accroche | **Oui** | Tâche 12 ; valeurs de Hugo (à ajuster en test) |
| 15, coup chargé | **Oui, après T1** | Tâche 12 ; mécanisme de la demi-vitesse (T1) |
| 16, `sb_replay` | **Oui** | Tâche 11 pour la variante `PlatformKing` ; la plage de joueurs par jeu (`player_range`, `GamePlayerRange`) est codable seule. Sa dépendance à la tâche 8 de la spec 005 est levée (`docs/a-relire-hugo.md`) |
| 21, match entier et fichiers figés | **Non** | Tâches 11 à 16 ; sa partie déconnexion suppose le bot (tâche 25 à écrire, Hugo réponses 22 et 24), pas la fin de partie. **27/12/2026 : faite le 21/12 avec l'arrêt pour tous ; la partie avec un bot est dans la spec 013, tâches 14 et 15** |

Les règles ne bloquent plus. Seules deux décisions de Tom (T1, mécanisme du kit pour le bunnyhop et l'accroche sous la plateforme) et les points ouverts ci-dessous retiennent encore le code.

Le plus court chemin vers la tâche 11 : la décision de Tom sur le mécanisme du kit, plus les trois petits trous, tranchés par la 2e série (positions de départ : n° 19 ; cadre élargi : n° 20, valeurs exactes encore à écrire ; sortie de plateforme : n° 24, dernière sortie).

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
- Difficile : le pont a un troisième jeu à distinguer et un solide à dessiner depuis une vue. Les vues par joueur ne sont pas fixées : `godot-dev` peut commencer les poses depuis les réponses de Hugo du 20/12, avec les dimensions des zones haute et basse (48 px, 2e série, n° 21) et la récupération de l'attaquant paré (n° 23).
- Risque accepté : un bac à sable sur `ArenaId::Platform` est valide et inutile (rien de solide).
- Hugo a répondu (20/12, réponse 20) : le délai de grâce pour sauter (coyote, environ 0,1 s) s'applique aussi quand le sol disparaît. Hugo (2e série, n° 25) : le délai de grâce reste à 5 pas, la valeur du kit. Reste à écrire dans la spec avant la tâche 11 : si le jeu relit les contacts après le changement de largeur, car la réponse en dépend.
- Chaque réglage du Roi après le replay figé montera `SIM_VERSION` et réenregistrera tous les fichiers figés, ceux du bac à sable et du Sabre compris (ADR 0009, conséquences).

## Questions ouvertes

Les questions H1 à H14 de la spec 006 sont tranchées par Hugo le 20/12/2026 (réponses recopiées dans la spec). T1 à T11 restent posées, sauf T7 (tranchée sur le principe par la réponse 11) et T10 (principe tranché par la réponse 22 c). Les questions que la spec ne posait pas sont ci-dessous, avec la réponse de Hugo.

Pour Hugo (toutes répondues le 20/12/2026 ; réponses du PDF « Questions pour Hugo » n° 12 à 21) :

- Bouton de la parade au Roi : la fiche n'en nomme aucun, et la p. 1 ne connaît que quatre boutons. Le bouton parade de l'ADR 0013, ou Défense, libre puisque le dash est coupé ?
  **Réponse de Hugo (20/12)** : le même bouton qu'au Sabre (clic droit / B) ; le bouton du dash ne fait rien. (Réponse 13.)
- La projection remplace-t-elle la vitesse de la cible, ou s'y ajoute-t-elle ?
  **Réponse de Hugo (20/12)** : elle remplace la vitesse que le joueur avait. (Réponse 14.)
- « Coup normal (poussée horizontale) » et « 900 px/s vers l'extérieur et 300 px/s vers le haut » : la ligne « Projection » du tableau est-elle bien le coup normal ?
  **Réponse de Hugo (20/12)** : oui, 900 px/s vers l'extérieur et 300 px/s vers le haut sont bien les valeurs du coup normal. (Réponse 15.)
- « Coup vers le bas en l'air » : est-ce l'attaquant qui est en l'air ? Que donne Bas avec Action au sol ? La cible garde-t-elle sa vitesse horizontale ?
  **Réponse de Hugo (20/12)** : pour le coup vers le bas, c'est l'attaquant qui est en l'air ; Bas + coup au sol donne un coup normal ; la cible tombe tout droit, sans vitesse horizontale. (Réponse 16.)
- « Dans les 3 s avant sa chute » : la chute est-elle l'élimination ou le moment où le joueur quitte la plateforme ?
  **Réponse de Hugo (20/12)** : les 3 s sont comptées jusqu'au passage sous l'écran (l'élimination) ; un coup paré ne compte pas comme une touche ; **une parade qui fait tomber l'attaquant rapporte le bonus à celui qui a paré (Hugo)**. (Réponse 17.)
- Départs « à égale distance » : avec un joueur sur chaque bord ou non ? Vers où regardent-ils ?
  **Réponse de Hugo (20/12)** : places tirées au sort (le même tirage partout), à égale distance, avec un espace libre aux deux bouts ; tout le monde regarde vers le centre au départ. (Réponse 12.) **2e série (n° 19)** : on coupe la plateforme en N + 1 parts égales ; un joueur placé au centre regarde d'un côté tiré au sort.
- Épaisseur de la plateforme et hauteur de son dessus dans le cadre : elles règlent le temps de chute avant l'élimination.
  **Réponse de Hugo (20/12)** : 16 px d'épaisseur, dessus à 560 px du haut de l'écran, valeurs à ajuster en test. (Réponse 18.)
- Tolérance de bord quand le sol disparaît sous les pieds à un rétrécissement.
  **Réponse de Hugo (20/12)** : le délai de grâce pour sauter (coyote, environ 0,1 s) s'applique aussi quand le sol disparaît. (Réponse 20.)
- Choix (P) de la spec sans question : déplacement libre pendant une parade ratée ; Action et parade au même pas ; action de la cible annulée par un coup ; départage du « dernier touché » entre deux attaquants du même pas.
  **Réponse de Hugo (20/12)** : a) on ne bouge pas pendant une parade ratée ; b) coup et parade appuyés au même instant : la parade part ; c) l'action d'une cible touchée est annulée ; d) deux attaquants qui touchent en même temps ont tous les deux le bonus. (Réponse 21.)

Pour Tom :

- Accroche sous la plateforme : Hugo l'interdit (réponse 19, 20/12). Moyen : filtrage de l'entrée malgré son trou, ou drapeau dans `KitTuning` (à voir avec T1) ? Même question pour le bunnyhop coupé (réponse 2).
- ~~Noms proposés : `games/platform.rs`, `PlatformKing`, `ArenaId::Platform = 3`.~~ Tom (21/12) : `games/last_stand.rs`, `LastStand`, `ArenaId::LastStand = 3`, `GamePlayerRange`.
- Liste de la procédure de l'ADR 0002 (accepté) : une note pour y ajouter `last_stand.sbr` et `FROZEN_LAST_STAND_RUN` au moment de la tâche 21 ? **Fait** avec la tâche 21 (21/12).
- ~~La spec 006 se contredit (en-tête contre section « Questions pour Hugo »).~~ Corrigé le 20/12/2026 : l'en-tête et la section disent maintenant la même règle (une règle tranchée par Hugo se code avec sa valeur ; un (P) restant se code seulement s'il est écrit dans la spec et copié dans `docs/decisions-jour.md`).
- La tâche 21 et le critère 25 supposaient une partie qui continue après une déconnexion : Hugo a tranché le 20/12 (réponses 22 et 24) : un bot reprend, la manche continue, les points du bot comptent pour le joueur parti, et l'arrêt de la partie pour tous n'est toléré que dans le prototype. Le critère 25 est marqué en conséquence ; la tâche 25 (bot) est à spécifier. *(27/12/2026 : devenue la spec 013 ; bot pas encore en service.)*
- Le point 12 de la partie A (« le jeu ne sait rien du réseau ») est à revoir avec le bot. *(27/12/2026 : revu, il tient ; la tâche 25 est devenue la spec 013. Voir la note du point 12.)*
- Enchaînement de 3 manches avec points cumulés (Hugo, réponse 10) : dans quel jalon, et où vit le cumul (hors de `sb_sim` ?) ?
- ~~Cadre élargi (réponse 11) : dimensions, écart à l'ADR 0003 (T7).~~ Tom (21/12) : 1 676 × 943 px, ADR 0003 mis à jour.

Points ouverts pour Hugo après le 20/12, tous tranchés dans la 2e série (`docs/questions/2026-12-20-reponses-hugo-serie2.md`) : survivants à 70 s (n° 18 : mort subite, pas de première place partagée) ; positions de départ et regard du joueur central (n° 19) ; cadre et bas éliminatoire (n° 20) ; zones haute et basse des coups (n° 21 : 48 px) ; ce que la perte de contrôle de 0,3 s interdit (n° 22 : tout) ; récupération de l'attaquant paré (n° 23 : il va au bout) ; « quitté la plateforme le plus tard » et « poussée » (n° 24) ; délai de grâce (n° 25 : 5 pas) ; bot quand il reste moins de 2 humains (n° 26 : la manche s'arrête, le dernier humain gagne, les autres classés dans l'ordre de sortie).

Restent ouverts, sans bloquer le code : plafond du multiplicateur de la mort subite et son cumul avec la charge (P : les deux se multiplient, pas de plafond) ; largeur et haut des bandes des coups haut et bas (P : 90 px de large, 48 px d'épaisseur) ; valeurs exactes du cadre élargi (environ 1 676 × 943 px en 1080p, calculées depuis les 110 px) ; deux sorties au même pas (P : ordre des emplacements).
