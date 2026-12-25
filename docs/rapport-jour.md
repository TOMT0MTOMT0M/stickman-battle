# Où en est le jeu : vendredi 25 décembre 2026

Depuis le 19/12, un deuxième jeu est arrivé (Last Stand, de 2 à 8 joueurs), le Sabre a changé, et il y a de nouveaux sons, animations et menus.
Tout cela est dans le jeu et passe par les tests automatiques, mais presque rien n'a été essayé par un humain.

## Ce qui change pour le joueur depuis le 19/12

**Last Stand (nouveau)**
- La plateforme rétrécit et on s'éjecte à coups de poing. Mort subite et classement à la fin.
- Coup normal, vers le haut, vers le bas, coup chargé, parade, accroche au rebord.
- En local : un seul humain, les autres restent immobiles (pas de bot).
- En ligne par Steam, de 2 à 8. Si un joueur se déconnecte, la partie s'arrête pour tous.

**Sabre et déplacements**
- Une parade réussie fige l'attaquant 0,5 s : le contre est garanti.
- Une parade ratée immobilise. Attaquer fait perdre l'invincibilité d'après touche.
- Les murs avancent après 30 s sans touche (10 s dès qu'il y a eu une touche).
- Le bonus de vitesse au saut demande une vraie glissade. Fini l'accroche sans fin dans un coin du plafond.

**Image et son**
- Animations plus soignées (course, saut, dash, sabre) et poses propres à Last Stand.
- Sons refaits, musique (menus, combat, tension) et annonceur (« Prêts ? », « Partez ! »).

**Menus** (seulement si le jeu est lancé avec l'option `--menu`)
- Options de son et d'image, touches modifiables.
- Échap en partie : pause hors ligne, la partie continue en ligne.
- On peut quitter depuis l'écran titre, naviguer avec ZQSD, revenir au clic droit.
- Les écrans glissent, et l'image passe au noir avant une partie.

## Jamais joué à la main

- Le seul duel joué entre deux PC date du 18/12. Les règles ont changé depuis.
- Last Stand en ligne n'a jamais été essayé entre deux machines.
- Rien n'a été joué à plus de 2 PC.
- Tom a lancé la version `3ee9459` (sans les transitions) sur son PC le 25/12 dans l'après-midi. Aucun retour écrit de sa part n'est connu.

## Ce qui attend Hugo (absent jusqu'au début de janvier 2027)

Par ordre d'importance :
1. **30 questions** (3e série, PDF hors du dépôt), aucune réponse enregistrée. Elles portent entre autres sur Last Stand, les sons et le bot.
2. **10 changements de règles à relire** (PR 117, 119, 121, 122, 127 à 131, 137). Liste : `docs/a-relire-hugo.md`.
3. **Bot qui remplace un joueur parti** : 10 questions (spec 013, dans `docs/specs/`).
4. **Parcours (course contre la montre)** : ses 3 parcours, sans nouvelle date, et 3 questions (ADR 0022, une fiche de décision dans `docs/adr/`).
5. **Réglages provisoires des menus** à confirmer : fin de `docs/decisions-jour.md`.

**Décidé provisoirement.** Le 25/12, le producteur (la session Claude qui coordonne les autres) a répondu à la place de Tom à des questions de specs (descriptions de ce qu'il faut coder) et d'ADR (fiches de décision technique). Ces réponses sont provisoires. Celles sur le bot et les parcours ne sont pas encore reportées dans ces documents.

## Ce qui vient ensuite

- Essayer à la main : Sabre et Last Stand, d'abord sur 1 PC, puis 2, avant une soirée à 8.
- Bot remplaçant : la spec est encore à valider, rien n'est codé dans le jeu.
- Parcours : seuls les outils de replay et de fantôme existent, le jeu lui-même n'est pas commencé.
- Menus : il reste notamment le choix de la langue.

## Comment jouer

Tout est dans `docs/duel-a-la-main.md` : installation, jeu seul sur un PC, duel au Sabre et Last Stand en ligne.
