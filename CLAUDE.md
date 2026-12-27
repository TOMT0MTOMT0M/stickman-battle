# Stickman Battle

Collection de mini-jeux compétitifs en ligne (2 à 8 joueurs), stickmen en 2D, sortie Steam.
GDD et docs de Hugo (fiches du prototype, comparatif technique, roadmap, dossier de janvier, étude de marché) : `docs/gdd/`, lecture seule. Les valeurs chiffrées du kit de mouvement sont dans les fiches du prototype, en px de simulation (voir ADR 0003 pour l'échelle d'affichage). Les ADR (`docs/adr/`) font foi pour les décisions techniques.

## Architecture (voir docs/adr/)

- `crates/sb_sim` : simulation déterministe à 60 pas/s. Aucune dépendance à Godot ni au réseau.
- `crates/sb_net` : rollback GGRS + transport Steam. Seule cette crate initialise Steam (crate `steamworks`).
- `crates/sb_replay` : fantômes et replays (tirage + entrées).
- `crates/sb_godot` : pont gdext qui expose la simulation à Godot.
- `godot/` : affichage, sons, menus, contrôles (Godot 4). Aucune règle de jeu côté Godot : Godot lit l'état et le dessine.
- Le comparatif de Hugo (docs/gdd/) recommandait Bevy : Tom a retenu Godot (ADR 0001). Ne propose pas Bevy.

## Règles de la simulation (sans exception)

- Aucun flottant dans `sb_sim` : entiers en sous-pixels, 1 px = 256 unités (ADR 0002). Le lint `clippy::float_arithmetic` y est en erreur.
- Pas de `HashMap` ni `HashSet` (ordre non déterministe) : `BTreeMap`, `Vec` ou tableaux.
- Pas d'horloge système ni de hasard système : uniquement le tirage à graine fourni par la partie.
- L'état complet d'un mini-jeu se clone vite et reste petit (le rollback le sauvegarde à chaque pas).
- Chaque mini-jeu suit le même contrat : il reçoit les joueurs, un tirage et les entrées de chaque pas, et rend un état et un classement.

## Règles de design (GDD de Hugo)

- Chaque mini-jeu doit être aussi bon à la manette qu'au clavier-souris.
- Une couleur = un sens. Rouge-orangé réservé au danger, jaune aux objectifs. Palette des joueurs : ADR 0005.
- Pas d'élimination en sautant sur la tête, pas de jeu en 1 contre tous.
- Seulement le mode classé : aucun coup de pouce au dernier, même tirage pour tous.
- Toute nouvelle règle de jeu va d'abord dans le GDD ou les fiches, puis dans le code.
- Règles de game feel : docs/gdd/Etude game feel.pdf (coyote time, buffer de saut, gravité réduite au sommet, correction de coin, arrêt sur image, flash de touche, corrections de rollback lissées).

## Commandes

- Tests de la simulation : `cargo test -p sb_sim`
- Test de synchronisation GGRS et replays : `cargo test -p sb_net -p sb_replay` (la CI les lance aussi avec `--release`)
- Lint : `cargo clippy --workspace --all-targets -- -D warnings`
- Formatage : `cargo fmt --all`
- Garde-fous de `sb_sim` (flottants, `HashMap`) : `bash scripts/ci/check-no-floats.sh`, et `bash scripts/ci/test-guards.sh` pour vérifier qu'ils mordent
- Pont Godot sans affichage : `cargo build`, puis `bash scripts/ci/godot-smoke.sh` (demande `GODOT4_BIN`)
- Ménage des copies de travail : `bash scripts/dev/menage.sh` liste, `--faire` supprime les copies finies

## Façon de travailler

- Toute tâche part d'une spec dans `docs/specs/`. S'il n'y en a pas : `/spec`. Une spec écrite par l'`architecte` et relue est « proposée (P) » : elle part en code sans attendre Tom, qui la valide après coup.
- Personne n'attend Tom ni Hugo : on choisit, on note le choix provisoire (P) avec l'alternative, on continue. Ce qui attend toujours un oui de Tom (publier dans le launcher, supprimer un travail unique, monter une version, installer, régler la machine) : `docs/studio/README.md`, « Méthode depuis le 27 décembre 2026 ».
- Une tâche = un lot = une branche locale, dans un arbre fourni par l'application ; les nouveaux lots partent du bout de la branche du jour. Dans la journée : aucune PR, aucune attente de la CI GitHub ; la preuve d'un lot se fait en local (détail : `docs/studio/README.md`, règle 10).
- Sauvegarde en ligne à chaque point d'étape : le producteur pousse sur `origin` la branche du jour et les branches non réunies, sans PR, jamais vers `main`, jamais en force.
- Passage par GitHub une fois par 24 heures : une PR de la branche du jour (`jour/AAAA-MM-JJ`) vers `main`, une CI, fusion si elle est verte sur Windows et Linux. Jamais de commit direct sur `main`, jamais de push forcé.
- Un lot qui touche aux règles d'un jeu ou au réseau est relu par l'autre membre de l'équipe.
- Jusqu'au début de janvier 2027 (date de retour à confirmer par Tom), Hugo n'est pas disponible : Tom est le seul relecteur. Chaque lot intégré sans Hugo est ajouté à `docs/a-relire-hugo.md` au passage quotidien, sur la branche du jour, une ligne par lot.
- La version de Godot et celle de chaque crate sont figées : ne jamais les monter sans accord de l'équipe.
- Les jalons du prototype sont dans docs/gdd/Equipe outils et jalons.pdf. On passe au suivant quand le précédent est « fini ».
- Toute décision technique durable : un ADR via `/adr`.
- Délégation : simulation → `sim-dev`, réseau → `net-dev`, Godot → `godot-dev`, relecture → `reviewer`, tests et builds → `test-runner`, décisions → `architecte`.
- Une tâche n'est finie que si ses tests passent, que le `reviewer` l'a relue contre sa spec, et que six points sont vrais : commitée avec sa preuve écrite ; branchée dans le jeu ; image regardée ou extrait écouté si cela se voit ou s'entend ; documentée dans le même lot ; ce qui n'a pas été joué à la main est dit ; copie de travail supprimée une fois réunie.
- Opus au moins pour tout agent qui écrit, relit, juge ou conseille. Un `reviewer` par lot ; trois de front pour les règles d'un jeu, le rollback, le réseau, les sauvegardes et les replays. Preuve limitée aux crates touchées ; en studio, verrou commun avant toute compilation, suite de tests ou export.
- Rien qui ne serve pas directement le jeu : ni outil de suivi, ni tableau de bord, ni page annexe.

## Studio (plusieurs chantiers de front)

- Pour une longue session à plusieurs chantiers : un producteur et jusqu'à cinq directions : `dir-regles`, `dir-ecran`, `dir-qualite`, `dir-arenes` (arènes et niveaux), et `dir-reseau`, en sommeil jusqu'à la fin de tous les mini-jeux. Jusqu'à dix agents de front par direction, sur des fichiers disjoints, lots assemblés en paquets. Charte : `docs/studio/README.md`. Ouverture : `/studio`, depuis une session ouverte dans `T:\stick`.
- Le studio ne change aucune règle ci-dessus : spec écrite et relue, une branche locale par tâche, relecture. Le producteur fait intégrer à la branche du jour les lots relus et prouvés, et fait le passage quotidien par GitHub (décision de Tom du 25 décembre 2026) ; intégrer ou fusionner n'est pas valider une spec ou un ADR.
- Une direction dirige et ne code pas ; elle ne change jamais la branche de l'arbre principal. Ses tableaux de travail sont dans `.studio/` (hors de git).
- Skills du studio : `/fin-de-lot`, `/preuve`, `/cloture`, `/retours-de-jeu`, `/eclaireur`. Agents en plus : `juge` (ce qui se voit ou s'entend), `eclaireur` (une question, pas de code).

## Langue

Code, identifiants et messages de commit en anglais. Specs, ADR, docs et commentaires de haut niveau en français.
