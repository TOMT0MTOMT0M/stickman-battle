# Essai à 8 instances sur un PC, 19 décembre 2026

Essai automatique, sans joueur : `scripts/dev/room-local.sh --headless 8 <dossier> 3600`. Huit instances du jeu sur le PC de Tom, en UDP sur 127.0.0.1, jeu : **bac à sable** (le Roi de la plateforme n'existe pas). Chaque instance écrit son relevé des compteurs après 3 600 pas confirmés (1 minute de jeu), puis quitte. Les huit relevés sont dans ce dossier (`releve-slot0.txt` à `releve-slot7.txt`).

## Ce qui a été observé

- Les 8 instances se synchronisent, jouent 3 600 pas confirmés et quittent seules. Durée totale : 62 s.
- État de chaque session à la fin : en jeu (`state running`). Aucune désynchronisation, aucune interruption, aucun message d'un expéditeur inconnu.
- Aucun rollback ni pas rejoué : personne n'appuie sur une touche, donc aucune prédiction n'est fausse.
- Attente : une seule instance (emplacement 6) a eu 4 appels sans nouveau pas, 68 ms au plus. Les sept autres : aucun.
- Ping mesuré entre instances : 7 à 14 ms (boucle locale, cadence de mesure de GGRS).
- Débit envoyé : environ 2,28 Mo par instance en 60 s, soit 38 ko/s vers les 7 autres (octets sérialisés, sans en-têtes UDP).

## Ce qui n'a pas été observé

- **Rien à l'écran** : instances lancées sans fenêtre. L'écran de synchronisation à N, le ping par joueur et les textes n'ont jamais été regardés.
- Aucune entrée de joueur, donc aucun rollback réel et rien sur le ressenti.
- Aucune déconnexion provoquée : le texte « déconnecté » et le relevé en fin de partie par déconnexion n'ont pas été vus dans le jeu (tests Rust seulement).
- F5 en groupe et la fermeture de fenêtre.
- Steam, un vrai réseau, plus d'un PC.
