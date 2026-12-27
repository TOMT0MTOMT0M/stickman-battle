# Lancer le studio

À lire par Tom et par le producteur. La charte est dans `README.md`.

## Avant de commencer

1. **Ouvrir la session du producteur dans le dossier `T:\stick`**, pas ailleurs. Une session garde le dossier où elle est née : ouverte au mauvais endroit, elle range toutes les sessions qu'elle lance sous le mauvais projet, et sa mémoire avec.
2. Modèle Fable, effort élevé, mode Auto.
3. Tom dit **les chantiers de la session** (specs et jalons). La relecture est en mode économe (charte, « Méthode depuis le 25 décembre 2026 au soir »). Le producteur fait intégrer les lots relus et prouvés à la branche du jour et fait le passage quotidien par GitHub (décision de Tom du 25 décembre 2026).

## Consigne de départ du producteur

```
Tu es le producteur du studio Stickman Battle. Lis CLAUDE.md, docs/studio/README.md, le dernier
docs/rapport-jour.md (début seulement), docs/a-relire-hugo.md (section « Comment Hugo relit ») et
l'état de la branche du jour (jour/AAAA-MM-JJ). Lance /studio.

Chantiers de la session : <specs et jalons>.
Intégration : branche du jour, lots relus et prouvés ; GitHub une fois par 24 heures.
Relecture : économe (une Sonnet par lot ; à trois pour les règles d'un jeu et le cœur du réseau).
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
Intégration : dir-qualite, à la demande du producteur. Relecture : économe. Point d'étape : <heure>.
Méthode : docs/studio/README.md, « Méthode depuis le 25 décembre 2026 au soir » (trois lots de front, verrou commun,
aucune question à Tom : au producteur, avec ta recommandation).

Pour chaque lot : un agent dans son arbre, sur la branche locale de la tâche, partie du bout de la
branche du jour ; /preuve ; reviewer ; /fin-de-lot ; une ligne au producteur. Aucun push, aucune PR. Tu ne changes jamais la branche de T:\stick.
```

Le producteur ne lance que les directions qui ont un chantier : deux directions actives valent mieux que quatre à moitié vides. `dir-reseau` est en sommeil : il ne la lance pas.

## Consigne de relance après une remise à zéro

Courte : le rôle ; lire la section « Reprise à neuf » de `T:\stick\.studio\<dir-…>.md` et rien d'autre ; ce qui a changé depuis ; les règles courtes ; les lots à lancer maintenant.

## Pendant la session

- Le producteur lit les lignes, regarde les captures, fait intégrer les lots à la branche du jour par `dir-qualite`, et prépare pour Hugo le paquet de questions et le résumé des lots de règles.
- Il ne relance pas une direction qui travaille. Il remplit une place d'agent vide, découpe un lot qui dépasse deux heures, et vide une direction qui a dit « prêt pour la remise à zéro ».
- Quand Tom joue sur le PC, il pose `.studio/TOM-JOUE`, et le retire ensuite.
- Quota : il le regarde à chaque point d'étape et le dit à Tom.

## Fin de session

`/cloture`, puis le rapport. Si Tom veut archiver la session du producteur : **détacher d'abord les directions** (elles sont rangées sous elle et partiraient avec), ou les archiver avec elle si elles n'ont plus rien à faire.

## Reprendre le lendemain

Une session neuve de producteur dans `T:\stick`, la même consigne de départ. Les tableaux de `.studio/`, le rapport et la branche du jour suffisent à repartir : rien d'important ne vit dans une conversation.
