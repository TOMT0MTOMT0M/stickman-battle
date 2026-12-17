# Stickman Battle — Recherches techniques et marché

Dec 17, 2026 · @tom

## En bref

Rien dans ces recherches ne remet en cause la stack Godot + Rust + GGRS + Steam. Elles ajoutent des versions à figer, trois pièges de déterminisme à régler dès le jalon 1 et un calendrier Steam plus serré que prévu.

À intégrer à la session de ce soir :

- [ ] Dans l’ADR 0002, figer Godot 4.7.x, le crate `godot` en 0.5.x, Rust 1.94 au minimum, GGRS 0.13 et le crate `steamworks` en 0.13.
- [ ] Dans la spec 001, activer `overflow-checks = true` en release pour `sb_sim` et convertir les positions avec `div_euclid`.
- [ ] Prévoir dans `sb_sim` une table de sinus en entiers et un générateur aléatoire avec graine stocké dans l’état.
- [ ] Ajouter au jalon 2 une mesure : 9 images simulées et 8 sauvegardes doivent tenir largement sous 16 ms.

À décider ensemble, Tom et Hugo :

- **Calendrier** : le Next Fest de février 2027 est annulé et un jeu ne participe qu’à un seul Next Fest. La cible réaliste est celui d’octobre 2027, avec un Steam Playtest avant.
- **Nom** : vérifier les marques avant de publier quoi que ce soit sous le nom SkillStick.
- **Langues** : le chinois simplifié dès la sortie, vu le poids de la Chine dans le succès de Machine Party.
- **Concurrent à suivre** : Mini Games Arena, pas encore sorti, propose déjà parkour, voitures et éliminations.

## Godot + Rust (godot-rust)

La liaison Rust pour Godot est mature et suivie de près : on part sur **godot 0.5.6** (le crate de godot-rust) avec **Godot 4.7.x**.

| Élément | État au 17 décembre 2026 | Source |
| --- | --- | --- |
| Crate `godot` (godot-rust) | 0.5.6, sortie le 22 novembre 2026 ; la 0.5.0 date de mars 2026 | [crates.io](https://crates.io/crates/godot), [annonce v0.5](https://godot-rust.github.io/dev/march-2026-update/) |
| Versions de Godot prises en charge | Godot 4.6 d’origine et toutes les versions à partir de 4.2 (annonce de la v0.5) | [annonce v0.5](https://scribe.disroot.org/post/8002728) |
| Godot | 4.7 sortie le 18 juin 2026, puis les correctifs 4.7.1 et 4.7.2 | [Godot 4.7](https://godotengine.org/releases/4.7/), [4.7.2](https://godotengine.org/article/maintenance-release-godot-4-7-2/) |
| Rust minimum | 1.94, édition 2024 (Cargo.toml du crate 0.5.2) | [docs.rs](https://docs.rs/crate/godot/0.5.2/source/Cargo.toml) |

Ce qui nous concerne dans la v0.5 :

- **Niveaux de sécurité** : « Strict » en debug, « Balanced » en release, « Disengaged » qui retire les vérifications. On garde Balanced en release : la perte de vitesse est négligeable pour un jeu d’affichage 2D.
- **Modèle mono-thread** : `Gd` n’utilise plus de mutex, car tout passe par le thread principal sans la fonction `experimental-threads`. Ça colle à notre architecture : la simulation tourne dans `sb_sim`, appelée depuis le thread principal par `sb_godot`.
- **Export web** : il est simplifié, mais reste lourd. Ce n’est pas notre cible (Steam d’abord), donc ça ne nous bloque pas.
- **Limite connue** : une même classe ne peut être enregistrée qu’une seule fois. Un seul crate `sb_godot` doit donc exposer toutes les classes à Godot, pas plusieurs extensions.

À figer dans l’ADR 0002 : la version de Godot (4.7.x), celle du crate `godot` (0.5.x) et la version minimale de Rust (1.94). Point à vérifier ce soir : le rechargement à chaud de l’extension (`reloadable = true` dans le fichier `.gdextension`) sous Windows, car il évite de relancer l’éditeur à chaque compilation.

## Rollback à 8 joueurs (GGRS)

GGRS reste le bon choix : il est stable et en version **0.13.0**, prend le nombre de joueurs qu’on lui déclare (la doc ne fixe pas de maximum), gère les spectateurs, et accepte notre propre transport réseau, donc celui de Steam.

| Réglage GGRS | Défaut | Ce qu’on prend | Pourquoi |
| --- | --- | --- | --- |
| `with_num_players` | 2 | 2 à 8 selon le mini-jeu | Le jeu va jusqu’à 8 |
| `with_max_prediction_window` | 8 images | 8 | 133 ms d’avance à 60 images/s ; 0 passerait en lockstep |
| `with_input_delay` | 0 | 2 | Règle de l’étude game feel ; la doc déconseille de dépasser environ 8 |
| `with_check_distance` (sync test) | 2 | 7 en CI | Doit rester sous la fenêtre de prédiction ; 0 ou 1 désactive la comparaison |
| `with_desync_detection_mode` | non précisé | Activé, avec un intervalle | Compare les sommes de contrôle entre joueurs |
| `with_catchup_speed` | 1 | 1 | Vitesse de rattrapage quand un joueur est en retard |

Source : [documentation de SessionBuilder](https://docs.rs/ggrs/latest/ggrs/struct.SessionBuilder.html).

Ce que ça implique pour nous :

- **Transport Steam** : GGRS envoie ses messages comme de l’UDP, sans ordre ni garantie, à travers le trait `NonBlockingSocket` ([doc](https://docs.rs/ggrs/latest/ggrs/)). Steam conseille `ISteamNetworkingMessages` pour ce cas : c’est l’interface proche de l’UDP, où l’on donne le destinataire à chaque envoi ([doc Steam](https://partner.steamgames.com/doc/features/multiplayer/networking)). `sb_net` implémente donc `NonBlockingSocket` par-dessus en mode non fiable.
- **Coût du rollback** : à chaque image affichée, il peut falloir recharger un état puis rejouer jusqu’à 8 images. Le jeu Jumpy, sous Bevy, a dû descendre à 45 images/s parce que ses sauvegardes d’état coûtaient trop cher ([discussion Jumpy](https://www.github.com/fishfolk/jumpy/discussions/519)). Notre état petit et copiable d’un bloc évite ce piège. À mesurer dès le jalon 2 : simuler 9 images et faire 8 sauvegardes doit tenir largement sous 16 ms.
- **Le joueur le plus lent compte** : en pair-à-pair à 8, chaque joueur échange avec les 7 autres. Celui qui a le pire ping fixe la quantité de rollback pour tout le monde, d’où l’alerte au-dessus de 150 ms dans le lobby.
- **Dérive entre machines** : GGRS signale quand une machine est en avance. Mieux vaut ralentir légèrement la boucle avec `frames_ahead()` que sauter des images, ce qui crée un à-coup visible dans un jeu rapide ([doc GGRS](https://docs.rs/crate/ggrs/0.12.0/source/docs/time-synchronization.md)).
- **Prédiction des entrées** : GGRS 0.13 expose un trait `InputPredictor`. Par défaut, il répète la dernière entrée connue, ce qui suffit au départ.

Alternative à garder en tête : [Fortress Rollback](https://docs.rs/crate/fortress-rollback/0.2.2), une version dérivée de GGRS axée sur la vérification. Elle n’est pas encore publiée sur crates.io, donc on reste sur GGRS.

## Steam

Côté technique, tout est disponible en Rust. Côté calendrier, il faut viser le Next Fest de juin 2027 au plus tôt, et plus probablement celui d’octobre 2027.

### Technique

- **Crate `steamworks`** : version 0.13.1. Il expose `networking_sockets` et `networking_utils`, qui sert à lancer l’accès au relais avec `init_relay_network_access()`. L’ancienne interface `networking` est obsolète ([docs.rs](https://docs.rs/crate/steamworks/latest/source/src/networking.rs)).
- **Interface réseau à utiliser** : Steam en propose deux récentes. `ISteamNetworkingMessages`, proche de l’UDP, est celle qui colle à GGRS. Le relais Steam (SDR) fait passer le trafic par le réseau de Valve quand c’est utile, cache l’adresse IP des joueurs et améliore souvent le ping ([doc Steam](https://partner.steamgames.com/doc/features/multiplayer/networking)).
- **Salons** : Steam recommande d’utiliser ces interfaces avec ses salons de matchmaking (Matchmaking & Lobbies). On s’en sert pour les parties privées avec code.
- **App ID 480** : c’est l’application de test publique de Valve (Spacewar), partagée par tous les développeurs. Elle suffit jusqu’au jalon 3, mais ses classements sont publics et pollués. Pour les records de Flow, il faudra notre propre App ID.

### Calendrier et coûts

| Étape | Règle | Source |
| --- | --- | --- |
| Frais d’inscription Steam Direct | 100 $ par jeu, non remboursables, rendus une fois le jeu à 1 000 $ de revenu brut ajusté | [Steamworks](https://partner.steamgames.com/doc/gettingstarted/appfee) |
| Page « Bientôt disponible » | En ligne au moins 2 semaines avant la sortie, envoyée en revue 7 jours ouvrés avant. Valve conseille de la publier dès que la direction artistique et les fonctions principales sont stables | [Steamworks](https://partner.steamgames.com/doc/store/coming_soon) |
| Steam Playtest | Gratuit, avec un App ID enfant à part (temps de jeu, avis et remboursements séparés). Inscription limitée par vagues ou ouverte. Mêmes fonctions Steamworks que le jeu principal | [Steamworks](https://partner.steamgames.com/doc/features/playtest) |
| Next Fest de février 2027 | Annulé d’après la page Steamworks de cette édition | [Steamworks](https://partner.steamgames.com/doc/marketing/upcoming_events/nextfest/feb_2027) |
| Next Fest de juin 2027 | Inscription avant le 25 avril, tout envoyé en revue le 31 mai, festival du 14 au 21 juin. Il faut une démo jouable publique. **Un jeu ne participe qu’à un seul Next Fest** | [Steamworks](https://partner.steamgames.com/doc/marketing/upcoming_events/nextfest/june_2027) |
| Next Fest suivant | Octobre 2027 | Même page |

### Steam Machine et Steam Deck

Valve a étendu son programme « Vérifié » à la Steam Machine. Un jeu vérifié sur Steam Deck l’est automatiquement sur Steam Machine, et les exigences portent surtout sur la configuration de manette par défaut et les réglages graphiques par défaut ([annonce Steamworks](https://steamcommunity.com/groups/steamworks/?l=english)). Notre règle « manette = clavier » et un jeu 2D léger nous mettent dans une bonne position : le badge est à viser dès la sortie.

Le Steam Playtest est la bonne étape pour la « soirée minimale » du jalon 6 : il donne de vrais testeurs sans dépenser notre unique participation au Next Fest.

## Déterminisme en Rust

Notre choix d’entiers en sous-pixels (1 px = 256 unités) est le bon : c’est la solution la plus sûre, et les pièges restants sont connus et se testent.

**Pourquoi pas de flottants.** Rust garantit le comportement IEEE 754 des opérations de base sur `f32` et `f64`, mais pas celui de `sin`, `cos` et des autres fonctions, qui viennent de la bibliothèque mathématique de chaque plateforme et peuvent différer d’une unité près ([renew-fixed](https://docs.rs/crate/renew-fixed/0.1.1)). Box2D a réussi un moteur déterministe en flottants, mais seulement en désactivant le FMA et en réécrivant `atan2` ([blog Box2D](https://box2d.org/posts/2024/08/determinism/)). Les entiers nous épargnent tout ça.

Pièges qui restent avec des entiers :

1. **Débordement debug contre release** : par défaut, Rust s’arrête sur un débordement d’entier en debug et le laisse passer en release. Une partie pourrait donc se dérouler différemment selon le mode de compilation. À régler : `overflow-checks = true` dans le profil release de `sb_sim`, ou des opérations explicites (`saturating_*`, `wrapping_*`).
2. **Trigonométrie** : les angles du sabre, les virages de Trails et les voitures de Project D en auront besoin. On la fait avec une table de sinus en entiers, générée une fois et versionnée, sans `f32` même au chargement.
3. **Hasard** : un générateur pseudo-aléatoire avec graine, stocké dans l’état de la partie pour être sauvegardé et rechargé par le rollback. Jamais `rand::thread_rng`.
4. **Ordre de parcours** : pas de `HashMap` ni de `HashSet` dans l’état (déjà interdits), des `Vec` triés ou des `BTreeMap`.
5. **Division et arrondis** : en Rust, la division entière arrondit vers zéro. Convertir une position en pixels avec \`/ 256\` donne 0 pour tout ce qui va de -255 à +255 unités : la case 0 fait deux pixels de large, et les collisions à gauche de l’origine se décalent d’un pixel. Pour les positions, on utilise `div_euclid` ou des décalages de bits.

**Outils de détection.** GGRS signale une désynchronisation avec le numéro d’image et les deux sommes de contrôle ([doc GGRS](https://docs.rs/crate/ggrs/0.12.0/source/docs/main-loop.md)), mais pas la cause. Le crate [Tickwise](https://docs.rs/crate/tickwise/0.1.0) enregistre, rejoue et aide à déboguer les désynchronisations, sans dépendre du moteur. Il est très jeune (0.1.0) : on le regarde quand le jalon 2 sera en place, sans s’y engager.

## Marché

Le créneau est encombré mais vivant : 3 212 jeux portent le tag « Party Game » sur Steam ([games-stats](https://games-stats.com/steam/?tag=party-game)), et un jeu de mini-jeux en ligne bien porté par les streamers peut encore exploser en 2026. Notre différence doit rester le skill cap, que la plupart de ces jeux n’ont pas.

| Jeu | Ce qu’il est | Chiffres | Ce qu’on en retient |
| --- | --- | --- | --- |
| [Machine Party](https://www.gamedeveloper.com/press-release/machine-party-sells-over-500-000-copies-in-its-first-week-reaching-20-000-concurrent-players) (30 juillet 2026) | 15 mini-jeux en ligne, ton sombre, par le créateur de Buckshot Roulette | Plus de 500 000 ventes la première semaine et 20 000 joueurs simultanés, d’après le communiqué ; gros public en Chine | Une collection de mini-jeux peut percer vite si les streamers s’en emparent. 15 mini-jeux ont suffi |
| [Stick Fight: The Game](https://store.steampowered.com/app/674940) (2017) | Combat de stickmen avec physique, jusqu’à 4 joueurs, sous Unity | 4,99 $ ; 93 % d’avis positifs sur environ 125 000 ([Raijin](https://raijin.gg/app/674940/Stick_Fight_The_Game)) ; 2 à 5 millions de propriétaires ([SteamSpy](https://www.steamspy.com/app/674940)) ; environ 330 joueurs simultanés aujourd’hui ([Steambase](https://steambase.io/apps/674940)) | Le stickman vend, mais à petit prix. Le chaos physique y prime sur la précision : notre côté « tryhard » est la place libre |
| [Mini Games Arena](https://store.steampowered.com/app/5080600/) (à venir) | Party game en ligne gratuit : course parkour, bataille de voitures, recul et chutes, une quinzaine de modes | Pas encore sorti, aucun avis | Le concurrent le plus proche de notre liste de mini-jeux (parkour, voitures, éliminations). Graphismes en partie générés par IA, d’après sa page. À surveiller |
| [Pummel Party](https://games-stats.com/steam/?tag=party-game) (2018) | Plateau et mini-jeux, 4 à 8 joueurs, en ligne et en local | 14,99 $ | La référence du party game à 8 en ligne, et le prix de base du genre |
| [Super Battle Golf](https://www.wasdland.com/games/party-game/?page=1) (mars 2026) | Golf en ligne de 1 à 8 joueurs, tous en même temps | Note 8,4 sur l’agrégateur | Le « tous en même temps à 8 » marche aussi en 2026 |

Trois choses à retenir :

- **Le prix** : les jeux de stickmen sont autour de 5 $, les party games à 8 entre 10 et 15 $. Avec 40 mini-jeux et un mode classé, on peut se placer en haut de cette fourchette.
- **Les streamers** : le succès de Machine Party est venu de Twitch. Nos mini-jeux doivent se lire en un coup d’œil sur un stream, ce que notre direction artistique permet déjà.
- **La Chine** : elle a fait une grosse part du succès de Machine Party. Il faut prévoir le chinois simplifié dans les langues de sortie, ce qui implique une police qui contient ces caractères.

## Nom SkillStick

Aucun jeu ne porte ce nom sur Steam et rien de proche n’apparaît dans le jeu vidéo, mais le .com est pris et les registres de marques restent à consulter avant de communiquer.

| Vérification | Résultat |
| --- | --- |
| Recherche « skillstick » sur Steam | 0 résultat ([Steam](https://store.steampowered.com/search/?term=skillstick)) |
| Domaine skillstick.com | Enregistré depuis le 21 mars 2011 chez GoDaddy, expire le 21 mars 2027, verrouillé ([RDAP Verisign](https://rdap.verisign.com/com/v1/domain/skillstick.com)) |
| « Skill Stick » ailleurs | Une crosse d’entraînement de lacrosse vendue par People’s Lacrosse, sans symbole de marque sur sa page ([People’s Lacrosse](https://peopleslacrosse-guide.pages.dev/guides/backyard-lacrosse-training/)). C’est un autre domaine, mais la classe 28 des marques couvre à la fois les articles de sport et les jeux, donc à vérifier |
| Registres de marques (INPI, EUIPO, USPTO) | Non consultés : leurs moteurs de recherche ne sont pas lisibles d’ici |

À faire avant d’afficher le nom publiquement :

- [ ] Chercher « SKILLSTICK » et « SKILL STICK » dans [TMview](https://www.tmdn.org/tmview/) (marques de l’Union européenne et des offices nationaux, dont l’INPI) et dans la base de l’USPTO, en classes 9 (logiciels), 28 (jeux) et 41 (divertissement).
- [ ] Choisir un domaine libre pour le site : skillstick.gg, skillstick.game ou getskillstick.com, par exemple.
- [ ] Vérifier les pseudos sur X, YouTube, TikTok et Discord.

Je ne suis pas juriste. Si le nom est retenu, un dépôt de marque à l’INPI ou à l’EUIPO avant la page Steam coûte peu par rapport au risque de devoir renommer le jeu.

## Sources

- [godot-rust, annonce de la v0.5 (mars 2026)](https://godot-rust.github.io/dev/march-2026-update/)
- [Crate godot sur crates.io](https://crates.io/crates/godot)
- [Godot 4.7](https://godotengine.org/releases/4.7/)
- [GGRS sur GitHub](https://github.com/gschup/ggrs)
- [GGRS, documentation](https://docs.rs/ggrs/latest/ggrs/) et [SessionBuilder](https://docs.rs/ggrs/latest/ggrs/struct.SessionBuilder.html)
- [GGRS, synchronisation du temps](https://docs.rs/crate/ggrs/0.12.0/source/docs/time-synchronization.md)
- [Jumpy, discussion sur le réseau](https://www.github.com/fishfolk/jumpy/discussions/519)
- [Steamworks, réseau multijoueur](https://partner.steamgames.com/doc/features/multiplayer/networking)
- [Crate steamworks sur docs.rs](https://docs.rs/crate/steamworks/latest/source/src/networking.rs)
- [Steamworks, frais Steam Direct](https://partner.steamgames.com/doc/gettingstarted/appfee)
- [Steamworks, page Bientôt disponible](https://partner.steamgames.com/doc/store/coming_soon)
- [Steamworks, Steam Playtest](https://partner.steamgames.com/doc/features/playtest)
- [Steamworks, Next Fest février 2027](https://partner.steamgames.com/doc/marketing/upcoming_events/nextfest/feb_2027) et [juin 2027](https://partner.steamgames.com/doc/marketing/upcoming_events/nextfest/june_2027)
- [Groupe Steamworks, programme Vérifié](https://steamcommunity.com/groups/steamworks/?l=english)
- [Box2D, déterminisme](https://box2d.org/posts/2024/08/determinism/)
- [renew-fixed sur docs.rs](https://docs.rs/crate/renew-fixed/0.1.1)
- [Tickwise sur docs.rs](https://docs.rs/crate/tickwise/0.1.0)
- [Machine Party, communiqué sur Game Developer](https://www.gamedeveloper.com/press-release/machine-party-sells-over-500-000-copies-in-its-first-week-reaching-20-000-concurrent-players)
- [Stick Fight sur Steam](https://store.steampowered.com/app/674940), [SteamSpy](https://www.steamspy.com/app/674940), [Steambase](https://steambase.io/apps/674940)
- [Mini Games Arena sur Steam](https://store.steampowered.com/app/5080600/)
- [games-stats, tag Party Game](https://games-stats.com/steam/?tag=party-game)
- [RDAP Verisign, skillstick.com](https://rdap.verisign.com/com/v1/domain/skillstick.com)
