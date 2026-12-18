# Playtest du 18 décembre 2026 — premier duel en ligne

Tom et Hugo, chacun sur son PC, chacun avec son compte Steam, application 480. Jeu de `main` (commit `a5266d5`, spec 003 complète et kits d'animation), compilé en release avec la feature `steam`, lancé par un dossier prêt à l'emploi (moteur Godot 4.7.2, pont, bibliothèque Steam, lanceur `StickmanBattle.exe`) que Tom a envoyé à Hugo. Compte rendu écrit d'après les réponses de Tom ; rien n'a été mesuré ni enregistré.

**Le jalon 3 de Hugo, « Premier duel en ligne », est atteint** : deux PC ont joué au Sabre via Steam, ping affiché.

## Ce qui a marché

| Vérification | Résultat rapporté |
|---|---|
| Synchronisation par le relais Steam | Oui |
| Match complet, même gagnant sur les deux écrans | Oui |
| Écran d'erreur, désynchronisation | Aucun |
| Ping | « Nickel » (valeur non notée) |
| Saccades, pause « Connexion interrompue » | Non |
| Réponse aux commandes | Instantanée |
| Lissage, sons, textes, caméra, animations | « Tout est bien, il me semble » |
| Dossier prêt à l'emploi chez Hugo | A fonctionné du premier coup |

## Ce qui n'a pas été vérifié ce soir

La liste de contrôle de `docs/duel-a-la-main.md` n'a pas été cochée ligne par ligne. Restent sans résultat noté : la valeur du ping et l'avertissement au-dessus de 150 ms, F5 et `replay-check` sur un replay de duel réel, la coupure suivie du forfait à 60 s, la fenêtre sans focus, Steam fermé, le temps de synchronisation.

## Retours sur le Sabre

1. Le sabre est tenu en l'air au lieu d'être tenu naturellement.
2. Les zones de coup paraissent bizarres.
3. Quand on tape dans le dos, ça pousse.
4. La parade doit pouvoir se faire en mouvement : aujourd'hui elle est sur la même touche que le dash, qui gagne dès qu'une direction est tenue.
5. Ne pas remettre les joueurs à leurs places à chaque vie : faire réapparaître le joueur touché à un endroit tiré au hasard, loin de l'adversaire, avec 0,5 s d'invincibilité et une animation visible.

Ces cinq retours sont repris dans la spec 005 (`docs/specs/005-retours-premier-duel.md`).
