# Lancer le studio

À lire par Tom et par le producteur. La charte est dans `README.md`.

## Avant de commencer

1. **Ouvrir la session du producteur dans le dossier `T:\stick`**, pas ailleurs. Une session garde le dossier où elle est née : ouverte au mauvais endroit, elle range toutes les sessions qu'elle lance sous le mauvais projet, et sa mémoire avec.
2. Modèle Fable, effort élevé, mode Auto.
3. Tom dit **les chantiers de la session** (specs et jalons). S'il ne les a pas dits, le producteur reprend `.studio/plan.md` et avance : personne n'attend Tom (charte, « Méthode depuis le 27 décembre 2026 »).
4. Lancer `bash scripts/dev/menage.sh` : il liste. Relire la liste, puis `--faire`. Vérifier qu'il reste 100 Go libres sur `C:`.

## Consigne de départ du producteur

```
Tu es le producteur du studio Stickman Battle. Lis CLAUDE.md, docs/studio/README.md, le dernier
docs/rapport-jour.md (début seulement), docs/a-relire-hugo.md (section « Comment Hugo relit ») et
l'état de la branche du jour (jour/AAAA-MM-JJ). Lance /studio.

Chantiers de la session : <specs et jalons>.
Méthode : charte, « Méthode depuis le 27 décembre 2026 ». Personne n'attend Tom : choix provisoire (P), noté, on continue.
Agents : jusqu'à dix de front par direction, Opus au moins pour qui écrit, relit, juge ou conseille.
Intégration : par paquets, dans la branche du jour ; un seul contrôle complet par paquet.
À chaque point d'étape : sauvegarde en ligne (branche du jour et branches non réunies sur origin, ni PR,
ni main, ni force), ménage, quota. Passage par GitHub vers main une fois par 24 heures.
Machine : une seule petite fenêtre de jeu à la fois, tous projets compris ; six places au four.
Adresses toujours en T:\stick, jamais dans C:\stick-ssd.
Point d'étape : <heure>.
```

## Ce que le producteur envoie à chaque direction

Une seule consigne de départ, par `start_session` (session neuve, dossier `T:\stick`, **sans arbre à elle** : elle ne modifie aucun fichier suivi, ses agents ont chacun le leur ; modèle Opus, effort élevé). Modèle de consigne :

```
Tu es <dir-…>, une direction du studio Stickman Battle. Tu diriges et tu ne codes pas.
Lis CLAUDE.md, docs/studio/README.md, puis ton tableau T:\stick\.studio\<dir-…>.md s'il existe
(sinon crée-le d'après docs/studio/tableau-modele.md).

Ton périmètre : <ligne du tableau des directions>.
Tes lots, dans l'ordre : <spec, numéros de tâche, dépendances>.
Intégration : dir-qualite, à la demande du producteur. Point d'étape : <heure>.
Méthode : docs/studio/README.md, « Méthode depuis le 27 décembre 2026 ». En bref :
- jusqu'à dix agents de front, chacun dans sa copie, jamais deux sur les mêmes fichiers ; tu assembles
  leurs lots en un paquet et tu le rends en une fois ; le lot suivant part sans attendre d'accord ;
- Opus au moins pour qui écrit, relit, juge ou conseille ; trois reviewer pour les règles, le rollback,
  le réseau, les sauvegardes et les replays, un seul sinon ; le juge après le commit, sans retenir la suite ;
- personne n'attend Tom ni Hugo : choix provisoire (P) noté dans .studio/choix-p/, on avance ; une vraie
  question va au producteur, avec ta recommandation ;
- fini a six points, dont la copie de travail supprimée (bash scripts/dev/menage.sh --faire) ;
- machine : une seule petite fenêtre de jeu à la fois, tous projets compris ; une place du four
  (.studio/lourd-place.sh, six places) avant toute compilation, 6 Go de mémoire libres si elle part de zéro ;
- adresses toujours en T:\stick\…, jamais dans C:\stick-ssd.

Pour chaque lot : un agent dans son arbre, sur la branche locale de la tâche, partie du bout de la
branche du jour ; /preuve ; reviewer ; /fin-de-lot ; une ligne au producteur. Ni PR ni push : le producteur
pousse la sauvegarde en ligne. Tu ne changes jamais la branche de T:\stick.
```

Le producteur ne lance que les directions qui ont un chantier : deux directions actives valent mieux que cinq à moitié vides. `dir-reseau` est en sommeil : il ne la lance pas.

## Consigne de relance après une remise à zéro

Courte : le rôle ; lire la section « Reprise à neuf » de `T:\stick\.studio\<dir-…>.md` et rien d'autre ; ce qui a changé depuis ; les règles courtes ; les lots à lancer maintenant.

## Pendant la session

- Le producteur lit les lignes, regarde les captures, fait intégrer les paquets à la branche du jour par `dir-qualite`, et prépare pour Hugo le paquet de questions et le résumé des lots de règles.
- Il ne relance pas une direction qui travaille. Il remplit une place d'agent vide, découpe un lot qui dépasse deux heures, et vide une direction qui a dit « prêt pour la remise à zéro ».
- Quand Tom joue sur le PC, il pose `.studio/TOM-JOUE`, et le retire ensuite.
- Ce qui se voit part à Tom en image, avec un avis franc : il suit depuis son téléphone.
- À chaque point d'étape : sauvegarde en ligne, ménage, quota (au-dessus de 90 % : trois agents par direction au plus ; à 97 % : `/cloture`).

## Fin de session

`/cloture`, puis le rapport. Si Tom veut archiver la session du producteur : **détacher d'abord les directions** (elles sont rangées sous elle et partiraient avec), ou les archiver avec elle si elles n'ont plus rien à faire.

## Reprendre le lendemain

Une session neuve de producteur dans `T:\stick`, la même consigne de départ. Les tableaux de `.studio/`, le rapport et la branche du jour suffisent à repartir : rien d'important ne vit dans une conversation.
