# Design de Studio

Référence approuvée : la maquette « Studio » (thème sombre par défaut, thème clair au choix).

## Principes
- À plat : aucune ombre, aucun flou, aucun dégradé, **angles droits partout**.
- Une couleur = un rôle. Le jaune ne sert qu'à ce qui est choisi ou à l'action principale.
- Boutons avec icône **et** texte. Icône seule uniquement pour début, zoom, œil et volume de piste.
- Mots de tous les jours. Les réglages fins sont derrière « Avancé ».
- Aucun effet qui oblige à passer par la carte graphique (flou, shader, calque tourné).

## Police
Jost (embarquée, SIL OFL), chiffres à largeur fixe. Titres 19/800, onglets 18/700, boutons 15/600, texte 15/500, étiquettes de clip 13/600.

## Couleurs
| Rôle | Sombre | Clair |
|---|---|---|
| fond | `#0d0e11` | `#aeb6c1` |
| panneau | `#1f2127` | `#dfe4ea` |
| champ | `#2c2f37` | `#ffffff` |
| encre | `#f3f4f6` | `#17181c` |
| texte atténué | `#a9afbb` | `#505764` |
| bouton | `#33363f` | `#ffffff` |
| timeline | `#1f2127` | `#dfe4ea` |
| piste | `#282b32` | `#f4f6f9` |
| ligne | `#3b3f49` | `#cbd2db` |
| choisi / action | `#f9c80e` sur `#17181c` | `#17181c` sur `#ffffff` |
| titres | `#4b7bff` | `#1e50d8` |
| scènes Motion | `#f49ac1` | `#f49ac1` |
| tête de lecture | `#ffffff` | `#e0102f` |
| autour de l'image | `#121317` | `#bcc4cf` |

Communs : sons `#18a877`, musique `#f9c80e`, Exporter `#f2542d` avec texte `#17181c`, focus clavier `#1e8bff`.

## Mise en page (1366 x 768)
- 4 px entre les panneaux, 12 px dans les panneaux, boutons de 38 px de haut.
- En-tête 54 px. Colonne gauche 270 px (Médias, Titres, Sons). Réglages à droite 272 px. L'image prend le reste.
- Ces tailles sont celles de départ. On tire le bord entre deux zones pour les changer ; un trait gris de 3 x 36 marque la prise, un double-clic revient au départ. L'image garde au moins 340 x 130. Les tailles et le thème sont gardés d'une fois sur l'autre.
- Timeline en bas : outils 46 px, règle 24 px, en-têtes de piste 172 px. Pistes : Titres 34, Vidéo 66 (vignettes), Sons 40 et Musique 40 (forme du son).

## Accueil
- Premier écran. Gauche, 320 : le format, puis deux grands blocs de 116 de haut, Montage (vert) et Motion (rose).
- Droite : les films en tuiles de 232, une vraie image du film, son nom, sa durée, une corbeille. Supprimer demande confirmation, puis une ligne propose « Le remettre ».

## Page Motion
- Une scène à la fois : règle à zéro, lecture limitée à la scène. « Film derrière » montre ou cache le montage dessous.
- Dans le montage, une scène est un bloc rose sur la piste Motion. Double-clic : elle s'ouvre.
- Gauche : ajouter (Texte, Photo, Fond, formes), puis les animations du calque choisi en trois onglets, Entrée, Sortie, En continu. Boutons d'ajout de 57 x 50, quatre par rangée. Tuiles d'effet de 78 x 54, trois par rangée : trois instants de l'effet, calculés par le vrai moteur. L'effet en place est jaune.
- Droite : réglages. Un clic sur une valeur changée la remet comme au départ. Losange de 38 x 38, plein quand une image clé est posée à la tête de lecture.
- Bas : calques, celui du dessus en haut. Rangées de 33, réglages du calque choisi dépliés en rangées de 28. Un trait de 5 en bas d'une barre rose montre l'entrée et la sortie. À droite, la courbe du losange choisi, à tirer par ses deux carrés.
- Couleur : en premier dans les réglages, douze couleurs prêtes, « Autre… » ouvre trois curseurs avec leurs nuances en blocs à plat. Son losange fait changer la couleur dans le temps ; dans la timeline, il est rempli de sa couleur.
- Losanges : `Shape` à plat de 14 points, blancs ; orange `#f2542d` quand il est choisi. Jamais un carré tourné.
- Sur l'image : trait de 2 bleu `#1e8bff`, huit poignées blanches de 12, une poignée ronde pour tourner. La rotation colle à 0, 45, 90°. Un trait rose trace son chemin.
- Points d'ancrage : pendant qu'on tire un calque, des ronds roses marquent les coins, les milieux et le centre des autres. Il s'y colle à 8 points, et un trait rose de 2 montre où. Même trait dans la timeline, pour les bords, les losanges et la tête. Le bouton Aimant coupe tout.
- Un calque non déplié montre ses losanges en petit, en bas de sa barre.
- Sous 1000 points de large, Accueil, Annuler, Refaire et Lire perdent leur texte ; « Enregistré » et la durée totale disparaissent.

## Écouter les vidéos
- Onglet Titres : « Sous-titres automatiques » et « Régler l'écoute » avant les modèles. Pendant l'écoute, une phrase et « Arrêter l'écoute » les remplacent.
- Fenêtre de 520 : le choix « Ce PC » ou « Un service en ligne » en premier, puis une phrase qui dit où va le son, puis les réglages. La clé est toujours masquée.

## Composants
- `rune-kit` pour les champs de texte et les fenêtres ; `rune_kit::headless` pour les curseurs (poignée rectangulaire 16 x 20).
- Icônes Lucide (ISC), trait de 2.
