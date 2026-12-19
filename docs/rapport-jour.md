# Rapport du jour, samedi 19 décembre 2026 (spec 005, retours du premier duel)

**Le jalon 3 de Hugo, « Premier duel en ligne », est atteint depuis le 18 décembre 2026** : Tom et Hugo ont joué au Sabre entre deux PC par Steam (app 480), ping affiché (`docs/playtests/2026-12-18-premier-duel.md`).

**La spec 005 est finie** : ses huit tâches sont dans `main` (PR 61 à 67). Le Sabre a une seule garde, une parade sur son propre bouton, plus de bloc automatique ni de replacement après une touche.

Trois réserves :

- **Rien de ce qui a changé aujourd'hui n'a été vu en mouvement ni joué à la main.** Tout repose sur les tests et sur la CI (Windows et Linux).
- **Le dossier de test n'a pas été refait** (demande de Tom). `target/paquet/` contient toujours le build du 18 décembre : anciennes règles, anciennes touches, `SIM_VERSION` 2. Un build d'aujourd'hui (version 3) ne peut pas jouer contre lui.
- **Relecture allégée à partir de la PR 64** (« mode radin », demande de Tom) : une seule relecture par PR, sur Sonnet, au lieu de trois relecteurs. La PR 63 a eu ses trois relecteurs. Le filet pour les PR 64 et 65 est la tâche 8 (PR 67) : match entier sous GGRS avec rollbacks, sans désynchronisation.

Aucune version de crate ni de Godot n'a été montée. Aucun ADR accepté n'a été modifié ; l'ADR 0009 (Proposé) a reçu trois notes datées. Aucune valeur du kit de mouvement ni de la zone de coup (110 px, 3 pas) n'a changé. La CI n'a pas été modifiée, aucun force-push. Les PR 42 et 47 n'ont pas été touchées.

## PR fusionnées aujourd'hui

| PR | Tâche | Contenu | Relecture |
|---|---|---|---|
| 63 | 3 et 6 | Parade sur son bouton (clic droit, B), sur l'appui seulement, en mouvement et en l'air, jamais de dos ; Défense toujours dash (Maj, gâchette droite) ; attaquant paré étourdi 30 pas ; `SIM_VERSION` 3, fichiers figés régénérés, replay de version 2 refusé | 3 relecteurs |
| 64 | 4 | Une seule garde : garde basse, niveau d'attaque, feinte et bloc automatique supprimés, simulation puis affichage | 1 (Sonnet) |
| 65 | 5 | Après une touche : arrêt sur image de 4 pas, aucun replacement, touché invincible 30 pas | 1 (Sonnet) |
| 66 | 7 | Pose d'étourdi, clignotement d'invincibilité par l'opacité (ni rouge-orangé ni jaune) | 1 (Sonnet) |
| 67 | 8 | Règles finales sous GGRS : test de synchronisation, match entier en pair à pair, duel UDP depuis Godot avec parade, replay figé final | 1 (Sonnet) |

Les PR 61 (tenue du sabre, tronc raccourci) et 62 (quatrième bouton, ADR 0013) datent du 18 décembre. Chaque PR a sa ligne dans `docs/a-relire-hugo.md`.

## PR ouvertes

| PR | Contenu | État |
|---|---|---|
| 42 | Neuf propositions de kits d'animation | Non touchée, à toi |
| 47 | Changements de méthode après l'article | Non touchée, à toi |
| 68 | Spec 006, jalon 4 « Groupe à 8 » | Écrite en autonomie, **non validée** : voir « Suite » |

## Ce que les tests prouvent

- Un test par critère de règles de la spec 005 dans `sb_sim`, avec les numéros de pas.
- Test de synchronisation de GGRS sur 3 600 pas tirés et sur un match entier.
- Match entier entre deux sessions avec retard et 10 % de perte : 4 parades réussies, 22 touches, 17 invincibilités, 8 coups sans effet sur un invincible, 14 chocs, 5 manches ; 21 rollbacks traversent une touche confirmée et son invincibilité ; pas confirmés et replays identiques aux deux bouts.
- Duel UDP lancé par Godot entre deux hôtes : 600 pas égaux, parades et touches vues des deux côtés.
- Coût d'un rollback du Sabre : 3,4 µs (limite : 2 ms).
- Sommes du bac à sable inchangées par le passage à la version 3.

## Décisions prises

Toutes sont provisoires et détaillées dans `docs/decisions-jour.md` (section « Spec 005 »).

Choix (P) de la spec, pris tels quels :

| Question pour Hugo | Choix provisoire |
|---|---|
| 1. Zone de coup | Moitié haute de la boîte. **Un joueur en glissade passe sous le coup.** |
| 3. Étourdi | Il peut se déplacer et sauter, pas attaquer, parer ni dasher. La spec disait « comme le désarmé d'aujourd'hui », qui était en fait immobile : **le contre après une parade n'est plus garanti, l'étourdi peut fuir.** |
| 4. Invincible | Il peut bouger, attaquer et parer ; l'arrêt sur image de 4 pas reste |
| 5. Manette | Parade sur B, dash sur la gâchette droite |
| 6. Coup plongeant | Inchangé |
| Critère 13 | Parade et dash au même pas : la parade l'emporte |

Les questions 2 (fiche du Sabre à mettre à jour) et 7 (fondu de la lame) restent entières pour Hugo.

Conséquences et choix que la spec ne tranchait pas, les plus visibles :

- **Plus de double touche ni de manche nulle en jeu** : avec un seul niveau, deux coups croisés font toujours un choc.
- **Un invincible qui presse la parade ne pare rien** et finit en parade ratée : un coup ne donne aucun contact sur lui.
- « Jamais de dos » : il faut regarder vers l'attaquant, pas seulement dans le sens opposé au sien.
- Au moment d'une touche, tout le corps est gardé (vitesse, dash en cours) ; toutes les actions sont annulées.
- Une touche au dernier pas du chrono qui laisse une égalité : mort subite sur place, le touché invincible.
- `SIM_VERSION` est restée à 3 pendant les tâches 4 et 5 (exception écrite de la spec) : aucun build de version 3 n'a été diffusé.

Deux documents n'ont pas été touchés et sont maintenant faux : la fiche du Sabre (`docs/gdd/`, à Hugo) et la ligne « Garde basse » de `docs/guide-de-style.md`.

## Ce qui n'a jamais été vu en mouvement

- La parade en mouvement et en l'air, son refus de dos, la parade contre le dash au même pas.
- Les nouvelles touches sur une vraie souris et une vraie manette (clic droit, B, Maj, gâchette droite) : les entrées des tests sont simulées.
- Le jeu sans bloc automatique, la glissade sous un coup, le choc systématique des coups croisés.
- La reprise sur place après une touche, l'invincibilité, un coup qui traverse un invincible.
- La pose d'étourdi et le clignotement (aucune capture produite). Risque connu : articulations plus sombres pendant les pas atténués, les segments du squelette se chevauchent.
- La tenue du sabre et le tronc raccourci de la PR 61 : planches fixes seulement.
- Un duel par Steam avec ces règles, sous vraie latence : lissage autour d'une touche et du clignotement, sons de parade.
- Restes du 18 décembre, toujours sans résultat noté : valeur du ping et avertissement à 150 ms, F5 et `replay-check` sur un replay de duel réel, coupure puis forfait à 60 s, fenêtre sans focus, Steam fermé.

## À regarder au prochain playtest (Hugo et Tom)

Avant de jouer : refaire le dossier de test (les deux PC doivent avoir le même build, version 3) et son `LISEZ-MOI.txt` avec les nouvelles touches.

1. **La parade** : est-ce bien une affaire de bon moment ? Fenêtre de 7 pas trop dure ou trop facile en mouvement ? La parade en l'air a-t-elle un sens ?
2. **L'étourdi** : libre de bouger, il peut fuir le contre. À figer sur place ?
3. **Sans bloc automatique** : la sensation des zones de coup est-elle réglée, comme vous le pensiez ?
4. **La glissade sous le coup** : voulue, ou faut-il toute la hauteur du corps ?
5. **Les coups croisés** : toujours un choc, jamais de double touche. D'accord ?
6. **Après une touche** : 30 pas d'invincibilité suffisent-ils pour se replacer ? L'invincible qui attaque tout de suite est-il trop fort ? L'arrêt sur image de 4 pas gêne-t-il ?
7. **L'invincible qui ne peut pas parer** (sa parade échoue) : à garder ?
8. **Lisibilité** : la pose d'étourdi se lit-elle comme « sonné » ? Le clignotement se voit-il assez, sans cacher le joueur ?
9. **Les touches** : clic droit et Maj au clavier-souris, B et gâchette droite à la manette. Aussi bon à la manette ?
10. **La tenue du sabre et le tronc raccourci** (PR 61), en mouvement.
11. **La liste de contrôle** de `docs/duel-a-la-main.md`, ligne par ligne cette fois : ping, replay d'un duel réel, coupure, forfait.

## À toi

- Accepter ou corriger les ADR « Proposé » : 0009 (avec ses notes du 19 décembre), 0011, 0013.
- Valider la spec 006 (PR 68) et répondre à ses 11 questions ; transmettre les 14 questions à Hugo.
- Hugo : mettre à jour la fiche du Sabre et le guide de style.

## Suite : jalon 4, « Groupe à 8 »

Tu as demandé d'enchaîner. La spec 006 (Roi de la plateforme à 8 en ligne) compte 40 critères et 24 tâches. Beaucoup de ses valeurs ne viennent pas de la fiche du Roi (accroche au rebord, coup chargé, rétrécissement) : **aucune règle du Roi qui en dépend ne sera codée avant la réponse de Hugo.**

Ce qui est lancé sans attendre, parce qu'aucune question de design n'y entre : la piste réseau, de 2 à 8 joueurs (ADR de la session à N, transport en mémoire à N bouts, puis mise en relation, UDP à 8 sockets, synchronisation du bac à sable à 8, expérience de déconnexion d'un joueur sur 8).
