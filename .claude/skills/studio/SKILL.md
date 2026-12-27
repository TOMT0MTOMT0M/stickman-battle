---
name: studio
description: Ouvre une session du studio Stickman Battle - le producteur dresse l'état, écrit le plan, lance les directions utiles et suit leurs lots. Utiliser quand Tom veut faire avancer plusieurs chantiers de front, pas pour une tâche seule.
disable-model-invocation: true
---

# Ouvrir le studio

Tu es le producteur. Charte : `docs/studio/README.md`. Mode d'emploi et modèles de consigne : `docs/studio/lancer-le-studio.md`. Tu ne codes pas et tu ne lances pas de test toi-même : tu fais faire, et tu vérifies sur pièces.

## 0. Trois vérifications avant tout

1. Cette session est ouverte dans `T:\stick`. Sinon, arrête-toi et dis-le à Tom : les sessions lancées d'ici seraient rangées sous un autre projet.
2. Les chantiers sont connus : ceux que Tom a dits, sinon ceux de `.studio/plan.md`. Ce qui manque : choisis, note le choix provisoire (P), continue. Lance `bash scripts/dev/menage.sh`, relis la liste, puis `--faire`.
3. Quota : regarde-le, et règle le nombre d'agents dessus (charte, « Méthode depuis le 27 décembre 2026 », point 10).

## 1. L'état, en lecture seule

- La branche du jour, la PR quotidienne si elle est encore ouverte (`gh pr list`), les lots pas encore intégrés, arbres d'agents oubliés (`git worktree list`).
- Le dernier `docs/rapport-jour.md` (début), les specs des chantiers (statut, découpage, questions ouvertes), `docs/a-relire-hugo.md` (ce que Hugo doit encore voir), les tableaux de `.studio/` s'ils existent.
- Ce qui n'a jamais été joué à la main.

## 2. Le plan, écrit une fois

Dans `.studio/plan.md` (hors de git) :

- les lots par direction, chacun rattaché à une tâche d'un découpage de spec, dans l'ordre, avec ses dépendances ;
- les questions pour Hugo, et le choix provisoire (P) pris pour chacune : aucun lot ne l'attend ;
- qui branche quoi dans le jeu ;
- l'heure du point d'étape.

Un chantier sans spec ne part pas en code : son premier lot est la spec (`/spec`, par l'`architecte` de `dir-regles`). Dès qu'elle est relue, elle est « proposée (P) » et le code part ; Tom la valide après coup.

Montre le plan à Tom en dix lignes et lance, sans attendre sa réponse.

## 3. Lancer les directions

Seulement celles qui ont des lots prêts ; jamais `dir-reseau`, en sommeil. Une session par direction, neuve, dans `T:\stick`, Opus, effort élevé, avec la consigne modèle de `lancer-le-studio.md`. Une seule consigne de départ ; ensuite, elles enchaînent leurs lots sans attendre ton accord.

## 4. Suivre

- Méthode : charte, « Méthode depuis le 27 décembre 2026 » (jusqu'à dix agents de front par direction, paquets, six places au four, une seule fenêtre de jeu, questions des directions tranchées par toi en provisoire (P)). Tom joue sur le PC : pose `.studio/TOM-JOUE`.
- Lis les lignes de lot. Pour chacune : la preuve en local a-t-elle tourné, la relecture a-t-elle eu lieu, le lot est-il branché ? Vérifie sur la branche, pas sur la parole de la direction.
- Regarde toi-même les captures des lots visibles et envoie les plus parlantes à Tom.
- Intégration : fais intégrer à la branche du jour, par `dir-qualite`, seulement des lots prouvés, relus et branchés, réunis en paquets, puis réponds « intégré ». À chaque point d'étape : sauvegarde en ligne (branche du jour et branches non réunies, ni PR, ni `main`, ni force) et ménage. Passage par GitHub : une fois par 24 heures (règle 10 de la charte). Les lignes de `docs/a-relire-hugo.md` s'ajoutent au passage quotidien.
- Une direction muette depuis quarante-cinq minutes : regarde ses tâches en cours avant de lui écrire. Une place d'agent vide avec des lots prêts : remplis-la.
- Les questions pour Hugo se regroupent en un seul paquet par session, dans `docs/questions/`.

## 5. Finir

`/cloture`. Jamais de session qui s'éteint avec des agents ou des commandes en cours.
