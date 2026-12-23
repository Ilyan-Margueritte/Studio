# ia

Le Studio IA, sans interface : prépare la demande, la confie à l'assistant installé sur le PC (Claude Code ou opencode), lit sa réponse et vérifie chaque changement sur une copie du film.

- L'assistant n'a **aucun outil** : il lit la demande et rend du texte. Si l'un d'eux annonce un outil, il est arrêté et sa réponse est jetée.
- Studio ne lit jamais les identifiants : la personne se connecte dans l'outil lui-même.
- Aucun chemin, nom de fichier ni nom de film ne part. Un média est décrit par son numéro, son genre et sa durée.
- `PERMISES` (dans `actions.rs`) est la liste des actions acceptées. Une action nouvelle n'y est pas tant qu'on ne l'ajoute pas. Les plugins passent par la même liste. Installer ou activer un plugin n'est pas une action : l'assistant ne peut pas le faire.
- Les règles de montage et de mouvement viennent de `agent/*/SKILL.md` : une seule source.
- `essai-assistants.py` essaie les vrais outils sur GitHub, avec un faux service sur la même machine.
