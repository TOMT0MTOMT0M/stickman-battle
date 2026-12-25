# Lancer le studio

À lire par Tom et par le producteur. La charte est dans `README.md`.

## Avant de commencer

1. **Ouvrir la session du producteur dans le dossier `T:\stick`**, pas ailleurs. Une session garde le dossier où elle est née : ouverte au mauvais endroit, elle range toutes les sessions qu'elle lance sous le mauvais projet, et sa mémoire avec.
2. Modèle Fable, effort élevé, mode Auto.
3. Tom dit deux choses : **les chantiers de la session** (specs et jalons) et **le mode de relecture** (à trois, ou économe). Le producteur fusionne les PR vertes et relues (décision de Tom du 25 décembre 2026).

## Consigne de départ du producteur

```
Tu es le producteur du studio Stickman Battle. Lis CLAUDE.md, docs/studio/README.md, le dernier
docs/rapport-jour.md (début seulement), docs/a-relire-hugo.md (section « Comment Hugo relit ») et
la liste des PR ouvertes. Lance /studio.

Chantiers de la session : <specs et jalons>.
Fusion : le producteur, pour les PR vertes et relues.
Relecture : <à trois | économe>.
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
Fusion : le producteur. Relecture : <mode>. Point d'étape : <heure>.

Pour chaque lot : un agent dans son arbre, sur la branche de la tâche ; /preuve ; reviewer ;
PR ; /fin-de-lot ; une ligne au producteur. Tu ne changes jamais la branche de T:\stick.
```

Le producteur ne lance que les directions qui ont un chantier : deux directions actives valent mieux que quatre à moitié vides.

## Pendant la session

- Le producteur lit les lignes, regarde les captures, tient la liste des PR à fusionner dans l'ordre proposé par `dir-qualite`, et prépare pour Hugo le paquet de questions et le résumé des PR de règles.
- Il ne relance pas une direction qui travaille. Il remplit une place d'agent vide, découpe un lot qui dépasse deux heures, et vide une direction qui a écrit « à vider ».
- Quota : il le regarde à chaque point d'étape et le dit à Tom.

## Fin de session

`/cloture`, puis le rapport. Si Tom veut archiver la session du producteur : **détacher d'abord les directions** (elles sont rangées sous elle et partiraient avec), ou les archiver avec elle si elles n'ont plus rien à faire.

## Reprendre le lendemain

Une session neuve de producteur dans `T:\stick`, la même consigne de départ. Les tableaux de `.studio/`, le rapport et les PR ouvertes suffisent à repartir : rien d'important ne vit dans une conversation.
