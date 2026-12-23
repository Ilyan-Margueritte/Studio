# bruitages

Des bruitages pour le montage et le motion, sans aucun fichier son livré avec Studio.

- **Moteur** (`TOUS`, `Bruitage::fabriquer`) : 24 sons calculés (oscillateurs, bruit filtré, enveloppes, petite réverbération). Trois réglages, `hauteur`, `duree`, `force`, et un numéro de `variante`. Les mêmes réglages donnent toujours le même son. Marche sans internet.
- **En ligne** (`en_ligne`) : la liste de 320 sons du recueil [SFX Kit](https://huggingface.co/datasets/wyzowl/sfx-kit) de Wyzowl, domaine public (CC0). La liste est dans le programme : chercher n'envoie rien. Seul le son choisi est téléchargé, à une version figée, puis vérifié (taille, empreinte, `ffprobe`).

Les sons sont gardés dans le dossier `sons` des données de Studio : les films s'en servent.
