# partage

Où sont les films, et comment travailler à plusieurs programmes sur le même.

- Un seul programme écrit un film à la fois : celui qui tient `Nom.verrou`. Studio le garde tant que le film est ouvert.
- `agir` applique des actions. Film libre : il l'écrit lui-même. Film ouvert dans Studio : il dépose une demande dans `Nom.demandes/`, et Studio l'applique (on peut l'annuler dans Studio).
- Une liste d'actions est faite en entier, ou pas du tout.
- `remplacer` écrit à côté puis remplace : une coupure de courant laisse toujours un fichier entier.

`STUDIO_DONNEES` remplace le dossier des données pendant les essais.
