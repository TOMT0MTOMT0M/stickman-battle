# 0012 — Transport Steam (`steamworks` 0.13.1, app id 480)

- Statut : Proposé (écrit en autonomie le 18 décembre 2026, à valider par Tom)
- Date : 2026-12-18
- Décideurs : Tom (tech lead)

## Contexte

Le jalon 3 est fini quand deux PC jouent au Sabre via Steam avec l'identifiant de test 480. L'ADR 0001 retient la crate `steamworks`, l'ADR 0002 la fige en 0.13.1 et prévoit son ajout à ce jalon, et `CLAUDE.md` réserve l'initialisation de Steam à `sb_net`. Les lobbies à code sont le jalon 6.

Lu dans le code de `steamworks` 0.13.1 et de `steamworks-sys` 0.13.0 le 18 décembre 2026, dans les archives de crates.io ouvertes hors du dépôt (la crate n'est pas encore dans le registre local : la tâche qui l'ajoute relit ces points et note tout écart) :

- `Client::init_app(480)` initialise sans fichier `steam_appid.txt` ; il échoue si Steam n'est pas lancé. `Client` est `Send + Sync` ; `run_callbacks()` doit être appelé régulièrement.
- `networking_messages()` (interface `ISteamNetworkingMessages`) : `send_message_to_user(identité, SendFlags, octets, canal)`, `receive_messages_on_channel(canal, lot)`, `session_request_callback` (à accepter ou refuser), `session_failed_callback`, `get_session_connection_info` (état et ping de Steam).
- `steamworks-sys` lie la bibliothèque `steam_api64.dll` / `libsteam_api.so` fournie dans la crate et la copie dans son dossier de build seulement. Tout exécutable ou bibliothèque qui en dépend ne se charge pas sans elle à côté.

## Décision

1. **`steamworks = "=0.13.1"`**, sans feature, dépendance **optionnelle de `sb_net` seulement**, activée par la feature `steam` de `sb_net`. `sb_godot` a une feature `steam` qui ne fait qu'activer celle de `sb_net`. Le build par défaut, les tests et la CI existante ne lient pas Steam : rien ne change pour eux.
2. **Transport** (`crates/sb_net/src/transport/steam.rs`) : un `NonBlockingSocket<PeerId>` au-dessus de `ISteamNetworkingMessages`, envoi **non fiable sans attente** (`UNRELIABLE_NO_NAGLE`) avec relance automatique d'une session cassée (`AUTO_RESTART_BROKEN_SESSION`), canal 0. `PeerId` est l'identifiant Steam 64 bits. Les demandes de session ne sont acceptées que de l'adversaire attendu ; toute autre est refusée. `run_callbacks()` est appelé à chaque `poll`. Le relais Steam est demandé au lancement (`init_relay_network_access`).
3. **Identifiant 480 seulement**, écrit dans une constante de `sb_net`. Aucun autre identifiant, aucun compte, aucune page Steam avant la démo.
4. **Mise en relation sans lobby** (provisoire, jusqu'au jalon 6) : chaque joueur lance le jeu avec l'identifiant Steam 64 bits de l'autre. L'emplacement 0 va au plus petit des deux identifiants ; la graine du match est l'empreinte FNV-1a 64 bits des 16 octets des deux identifiants, le plus petit d'abord, chacun en petit-boutiste (changer un de ces détails casse un duel entre deux versions du jeu). Limite connue : deux mêmes joueurs rejouent toujours le même tirage, et qui connaît l'identifiant de son adversaire connaît le tirage à l'avance ; le lobby du jalon 6 fournira la graine autrement. Les deux machines calculent donc la même chose sans rien échanger.
5. **Ping affiché** : celui de GGRS (ADR 0010), le même pour tous les transports. Le ping de Steam n'est pas lu.
6. **Bibliothèque Steam à l'exécution** : un script du dépôt (`scripts/steam/`) copie `steam_api64.dll` ou `libsteam_api.so` du dossier de build à côté de la bibliothèque du pont. Elle n'est pas versionnée.
7. **CI** : une étape ajoutée compile et passe Clippy avec `--features steam`, sans exécuter. Tout test qui demande Steam lancé est marqué `#[ignore]` avec la mention « à la main », et n'est jamais compté comme vérifié.

## Alternatives écartées

- **Dépendance non optionnelle** : on perd une feature à gérer. Écartée, car le pont ne se chargerait plus dans Godot sans la bibliothèque Steam à côté, y compris en CI, et il aurait fallu modifier la CI existante pour qu'elle passe.
- **`ISteamNetworkingSockets` (connexions)** : on perd un contrôle plus fin des connexions. Écartée, car GGRS veut de l'UDP sans connexion, et Steam conseille l'autre interface pour ce cas (`docs/recherches-2026-12.md`).
- **Lobby Steam dès ce jalon** : on perd une mise en relation sans copier un numéro. Écartée, car le lobby à code est le jalon 6, et sous l'identifiant 480 les lobbies sont partagés avec tous les testeurs de Spacewar.
- **Fichier `steam_appid.txt`** : inutile avec `init_app`, et un fichier de plus à poser à côté de Godot.

## Conséquences

- Facile : le duel Steam réutilise toute la session de l'ADR 0010 ; seul le transport change. Sans Steam, tout se teste en mémoire et en UDP.
- Difficile : deux builds (avec et sans Steam), et une étape manuelle de copie de bibliothèque avant un duel. Le code Steam n'est exécuté par aucun test automatique : seule la compilation est vérifiée.
- Risque à traiter avant toute sortie publique (noté à la tâche 15, pas résolu) : sur Steam, un adversaire malveillant pourrait faire tomber l'autre joueur. GGRS 0.13.0 décode les entrées d'un message `Input` venu du pair par `bitfield-rle` 0.2.1, qui réserve d'un coup la longueur de série annoncée dans le paquet, sans borne : une longueur énorme fait paniquer (capacité dépassée) ou avorter (allocation refusée) le jeu de l'autre côté. Le transport ne voit qu'un message bien formé ; seul le décodage de GGRS est en cause.
- Risque accepté : sous l'identifiant 480, n'importe quel testeur de Spacewar qui connaît un identifiant Steam peut envoyer une demande de session ; elle est refusée s'il n'est pas l'adversaire attendu. À revoir avec le vrai identifiant, à la démo.
- `steamworks` amène `steamworks-sys`, `bitflags`, `paste` et `thiserror` dans `Cargo.lock` : des ajouts seulement. `bitflags` est déjà verrouillé en 2.13.2, ce qui satisfait la demande de `steamworks` (2.9) ; si une entrée existante devait quand même changer de version, la tâche s'arrête.

## Relecture de l'API à la tâche 15 (18 décembre 2026)

Faite dans le registre local, sur `steamworks` 0.13.1 et `steamworks-sys` 0.13.0 tels que `cargo` les a téléchargés (spec 003, critère 52). Ce qui est écrit plus haut tient ; précisions et écarts :

- `Client::init_app(480)` écrit les variables d'environnement `SteamAppId` et `SteamGameId` du processus (`std::env::set_var`, dans `steamworks`, sans `unsafe` de notre côté). Ce n'est pas sûr si un autre fil lit l'environnement au même moment (Linux) : `SteamClient::init` est appelé une fois, tôt. À garder en tête pour la tâche 16 (Godot a déjà ses fils).
- `SteamAPIInitError` a trois cas (`NoSteamClient`, `VersionMismatch`, `FailedGeneric`), chacun avec le texte de Steam : ils deviennent `SteamError::NotRunning`, `OutdatedClient` et `InitFailed`, avec une phrase pour le joueur. Un code inconnu d'un futur client Steam ferait paniquer `steamworks` (`unreachable!` dans `from_result_and_message`) : hors de notre portée, noté.
- `session_request_callback` oublie sa poignée : le rappel vit autant que le client Steam, et un nouvel enregistrement remplace le précédent. Un socket détruit le laisse donc en place (toujours limité à l'ancien pair) ; un nouveau socket le remplace. Une demande non acceptée est refusée (`CloseSessionWithUser`) ; chaque refus est compté (`SteamStats::refused_sessions`).
- `send_message_to_user` accepte aussi, implicitement, toute demande de session de l'utilisateur à qui l'on envoie : seul le pair attendu reçoit des messages, donc seul lui en profite.
- Les drapeaux `UNRELIABLE_NO_NAGLE` et `AUTO_RESTART_BROKEN_SESSION` existent sous ces noms ; `init_relay_network_access` est dans `networking_utils()`. Les messages reçus portent l'identité de l'expéditeur : le transport rejette tout ce qui ne vient pas du pair, même après une session acceptée.
- Le client Steam s'arrête (`SteamAPI_Shutdown`) quand le dernier `Client` cloné est détruit, sockets compris.
- `steamworks-sys` ne télécharge rien : son script de build copie `steam_api64.dll` et `steam_api64.lib` (Windows) ou `libsteam_api.so` (Linux), fournies dans la crate, dans son dossier de build (`target/…/build/steamworks-sys-…/out/`), hors du dépôt. `cargo test` et `cargo run` ajoutent ce dossier au chemin des bibliothèques : les tests à la main n'ont rien à copier. La variable `STEAM_SDK_LOCATION` peut désigner un autre SDK : jamais utilisée ici.
- `Cargo.lock` reçoit aussi `thiserror-impl` 2.0.21 (macro de `thiserror`), en plus des quatre crates citées. Elle s'appuie sur `proc-macro2`, `quote` et `syn` 3.0.10, déjà verrouillés. Aucune entrée existante ne change.
- Découpage du code : `transport/steam.rs` garde ce qui se teste sans Steam ni la feature (identifiant 480, emplacement, graine, choix des demandes de session) ; la partie qui appelle Steam est dans `transport/steam/client.rs`, derrière la feature. Le format, les limites, les compteurs et le filtrage par pair sont sortis du transport UDP dans `transport/wire.rs`, partagés par les deux transports.

## Duel par Steam dans le jeu, tâche 16 (18 décembre 2026)

Ajouté à la tâche 16 (spec 003, critères 55 et 56). Ce qui est écrit plus haut tient ; précisions :

- **Feature** : `sb_godot` a une feature `steam` qui n'active que `sb_net/steam` (point 1). Sans elle, `--duel=steam` est refusé avec le moyen de compiler, avant toute lecture de l'identifiant. Une étape de CI ajoutée compile `sb_godot` avec la feature et la passe à Clippy, sans rien exécuter, après le test de Godot (qui garde le pont sans Steam).
- **Lancement** (`crates/sb_godot/src/duel_steam.rs`) : `--duel=steam --peer=<identifiant Steam 64 bits de l'adversaire>` après `--`. `--duel=steam` sans `--peer` initialise Steam pour afficher l'identifiant du joueur local, sans duel : c'est ainsi que chaque joueur connaît le sien. Même ordre que l'UDP : arguments, refus de l'hôte (relecture, duel en cours, panique), **puis seulement** Steam, appariement (`SteamPairing` : emplacement et graine), socket, session, enregistrement, hôte. Un refus ne touche pas à la partie locale (à l'écran, depuis le 25 décembre 2026 : pas d'arène derrière un refus par argument, spec 003, critère 59) ; Steam n'est jamais initialisé pour un identifiant illisible ni pendant un duel. Réglages, boucle en ligne, textes, ping et enregistrement : ceux de l'UDP.
- **Forme de l'identifiant vérifiée au lancement** : les 32 bits hauts doivent valoir `0x0110_0001` (univers public, compte individuel, instance du bureau) et le numéro de compte ne pas être nul. Un code ami, un identifiant tronqué ou un nombre au hasard est refusé avec un message, au lieu d'une synchronisation qui n'aboutirait jamais (choix provisoire, `docs/decisions-jour.md`).
- **Un seul client Steam par processus** : les arguments ne sont lus qu'une fois, au `_ready` de `main.gd`. Le client vit dans le socket de la session ; Steam s'arrête quand le duel est détruit (fin du processus). Un second duel dans le même processus est refusé tant que le premier n'est pas fini, et rien ne le demande après. Le rechargement à chaud de l'extension (`reloadable = true`) ne vaut que dans l'éditeur, où aucun duel n'est lancé.
- **Environnement écrit par `init_app`** : il l'est après le démarrage des fils de Godot. Sous Windows, `std::env::set_var` passe par `SetEnvironmentVariableW` sous le verrou de la bibliothèque standard : sans risque connu. Sous Linux, un fil qui lirait l'environnement au même moment pourrait planter : non observé, non traité (le duel de ce soir est sous Windows).
- **Dossier de build** : avec Cargo 1.100.1, le script de build de `steamworks-sys` écrit dans `target/<profil>/build/steamworks-sys/<empreinte>/out/` (nouvelle disposition), pas dans `steamworks-sys-<empreinte>/out/` comme écrit plus haut. `scripts/steam/copy-steam-lib.ps1` (Windows, PowerShell) et `copy-steam-lib.sh` (Linux, Git Bash) cherchent les deux et copient la plus récente dans `target/<profil>/`, à côté du pont, ignoré par git.
- **Chargement par Godot** : Godot 4.7.2 charge l'extension en ajoutant son dossier aux dossiers de recherche des DLL ; `steam_api64.dll` posée dans `target/debug/` est donc trouvée. Vérifié sous Windows le 18 décembre 2026, Steam lancé : le pont compilé avec la feature se charge, Steam s'initialise dans le processus de Godot, l'identifiant s'affiche, un duel contre un identifiant inventé reste en synchronisation sans erreur.
- **Sortie de Steam** : Steam écrit des lignes de mise au point dans la sortie du jeu (« Setting breakpad minidump AppID = 480 », « Assertion Failed: … waited … ms for lock », et à la fermeture « Invalid pipe handle specified », « IPC call … failed to read result code »). Observées sans effet sur la partie ; ce ne sont pas des erreurs du jeu.

## Langue du joueur (25 décembre 2026)

Complément pour la spec 008, critère 39. La langue est notée quand Steam s'ouvre pour autre chose (duel, groupe, affichage de l'identifiant) : `sb_net` garde le seul code du jeu (`fr`, `en` ou `es`), et `steam_language()` du pont le rend sans appeler Steam. Elle n'est jamais demandée au lancement : sous l'identifiant 480, ouvrir Steam montrerait le joueur « en jeu sur Spacewar » à ses amis, même en partie locale. `steam_language()` rend "" tant que Steam n'a pas été ouvert pour une partie ; le menu choisit alors la langue (spec 008, tâche 17). La détection dès le lancement attend notre propre identifiant d'application.

## Revanche (25 décembre 2026)

Le client Steam ne vit plus seulement dans le socket : la boucle en ligne le garde aussi, avec de quoi relancer, et le passe au match suivant (ADR 0011, « Revanche en ligne »). Un seul client par processus, un seul socket à la fois ; Steam s'arrête quand la partie est quittée. Prouvé avec un faux Steam seulement : à essayer entre deux PC.
