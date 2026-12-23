# ia

Le Studio IA, sans interface : prépare la demande, la confie à l'assistant installé sur le PC (Claude Code ou opencode), lit sa réponse et vérifie chaque changement sur une copie du film.

- L'assistant n'a **aucun outil** : il lit la demande et rend du texte. Si l'un d'eux annonce un outil, il est arrêté et sa réponse est jetée.
- Studio ne lit jamais les identifiants : la personne se connecte dans l'outil lui-même.
- Aucun chemin, nom de fichier ni nom de film ne part. Un média est décrit par son numéro, son genre et sa durée.
- `PERMISES` (dans `actions.rs`) est la liste des actions acceptées. Une action nouvelle n'y est pas tant qu'on ne l'ajoute pas. Les plugins passent par la même liste. Installer ou activer un plugin n'est pas une action : l'assistant ne peut pas le faire.
- Les règles de montage et de mouvement viennent de `agent/*/SKILL.md` : une seule source.
- `Reponse.plugin` : l'assistant peut aussi écrire un plugin. L'appelant donne de quoi l'essayer (`plugins::verifier`) ; l'erreur repart à l'assistant, deux fois au plus. Rien n'est installé ici.
- opencode 1 passe par son serveur (`serveur.rs`, `opencode serve`, l'API qu'appelle son SDK) : démarré à la première utilisation sur 127.0.0.1, port libre, mot de passe tiré au hasard, gardé entre les demandes, arrêté par `ia::fermer()`. Avant chaque demande, `GET /agent` doit montrer notre agent sans aucun droit. La version 2 garde `opencode run --standalone` : son API diffère et n'est pas encore branchée.
- `modeles.rs` demande à opencode ses modèles et leur prix. Ceux de Claude Code sont les noms courts de sa documentation.
- opencode réessaie pendant des heures quand le service refuse. L'état `retry` de la discussion (version 1) ou son journal (version 2) arrête tout de suite sur une limite ou une connexion refusée.
- `essai-assistants.py` essaie les vrais outils sur GitHub, avec un faux service sur la même machine.
