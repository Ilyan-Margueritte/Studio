# plugins

Un plugin est **un seul fichier** `.studioplugin` : du JSON, script compris, 1 Mo au plus. Pas d'archive, donc ni chemin, ni lien, ni fichier qui gonfle en s'ouvrant.

- `fichier.rs` lit et contrôle tout le fichier. Une clé inconnue est refusée.
- `bac.rs` fait travailler le script (langage [Rhai](https://rhai.rs)) dans un bac à sable.
- `magasin.rs` range les plugins installés et retient ce que la personne a décidé.
- `exemples.rs` : ceux livrés avec Studio, dans `exemples/`.

Pour en écrire un : `agent/creer-un-plugin/SKILL.md`. Pour l'essayer : `studio-cli plugin verifier mon-plugin.studioplugin`.

## Ce qui protège

- Le script reçoit une copie du film sans chemin ni nom de fichier, et rend des demandes. `ia::resoudre` les contrôle comme celles de l'assistant ; elles s'annulent d'un coup.
- Ni disque, ni réseau, ni programme, ni horloge : ces fonctions n'existent pas dans le langage tel qu'il est monté ici.
- 2 secondes, 5 millions d'opérations, 20 000 éléments ou 100 000 caractères par valeur, 60 variables, 24 appels imbriqués, 200 Mo de plus pour tout Studio.
- Un plugin en panne, trop lent ou trop gourmand est coupé, et la personne le lit. Un témoin sur le disque le coupe aussi si Studio s'arrête net pendant qu'il travaille.
- Le fichier accepté est reconnu à son empreinte : remplacé dans le dossier, il ne travaille plus.
- `studio --sans-plugins` démarre sans aucun plugin.

## Limites connues

- Le script travaille dans le même programme que Studio, sur un autre fil : une faille de Rhai lui-même ne serait pas arrêtée.
- La mémoire est relevée toutes les 256 opérations, pour tout Studio : un gros import au même moment peut faire couper un plugin innocent.
- Un fil natif trop long est abandonné après 4 secondes, pas tué.
