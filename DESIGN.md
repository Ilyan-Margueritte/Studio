# Design de Studio

Référence approuvée : la maquette « Studio » (thème sombre par défaut, thème clair au choix).

## Principes
- À plat : aucune ombre, aucun flou, aucun dégradé, **angles droits partout**.
- Une couleur = un rôle. Le jaune ne sert qu'à ce qui est choisi ou à l'action principale.
- Boutons avec icône **et** texte. Icône seule uniquement pour début, zoom, œil et volume de piste, paramètres, et les petits outils d'une scène ou d'un film.
- Un bouton sans texte a toujours une bulle d'aide, à la souris comme au clavier, avec sa touche s'il en a une. Bulle à plat, couleurs inversées, après une demi-seconde.
- Zone à cliquer d'au moins 32 points.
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
| texte atténué | `#a9afbb` | `#464d59` |
| bouton | `#33363f` | `#ffffff` |
| timeline | `#1f2127` | `#dfe4ea` |
| piste | `#282b32` | `#f4f6f9` |
| ligne | `#3b3f49` | `#cbd2db` |
| choisi / action | `#f9c80e` sur `#17181c` | `#17181c` sur `#ffffff` |
| titres | `#4b7bff` | `#1e50d8` |
| scènes Motion | `#f49ac1` | `#f49ac1` |
| tête de lecture | `#ffffff` | `#e0102f` |
| autour de l'image | `#121317` | `#bcc4cf` |

Communs : sons `#18a877`, musique `#f9c80e`, Exporter `#f2542d` avec texte `#17181c`. Focus clavier : `#1e8bff` en sombre, `#1e50d8` en clair. Un essai vérifie les contrastes des textes (4,5) et du focus (3) dans les deux thèmes.

## Mouvement
- Il montre d'où vient une chose, jamais pour décorer. Rien ne bouge au repos, ni pendant la lecture.
- Deux ressorts pour toute l'application, dans `confort.rs` : `VIF` (0,25 s) pour un choix qui glisse, `POSE` (0,3 s) pour ce qui arrive ou s'en va. Aucun rebond.
- Le survol d'un bouton s'allume et s'éteint en douceur (`VIF`). Ce qui se déplie (catégories et réglages des sons, réglages avancés de l'écoute, anciennes discussions) descend de 8 points en apparaissant et se referme d'un coup.
- Un bouton se serre à 97 % quand on appuie. Le fond de Montage, Motion, IA et le trait des onglets glissent vers le choix.
- Fenêtre et message : 12 points et un fondu. Tuiles de l'accueil : 8 points, l'une après l'autre, 0,03 s d'écart, six au plus.
- Changer de page, d'onglet ou d'élément choisi : l'ancien contenu part d'un coup, le nouveau apparaît en fondu. Les deux ne se mélangent jamais.
- « Mouvements de Studio : le moins possible », ou le même choix dans le PC, coupe les déplacements.

## Messages
- Posés par-dessus, en haut de l'image (en bas sur l'accueil) : la page ne bouge pas. Couleurs inversées, 560 de large au plus.
- Trait vert : une bonne nouvelle, elle part seule après 6 secondes. Trait orange : un problème, il reste jusqu'à « D'accord ».
- Un problème né dans une fenêtre se dit dans cette fenêtre, sur fond orange.

## Mise en page (1366 x 768)
- 4 px entre les panneaux, 12 px dans les panneaux, boutons de 38 px de haut.
- En-tête 54 px. Montage, Motion et IA y font chacun 110. « Versions » y est à partir de 1320 de large ; en dessous, il est dans la fenêtre du nom du film. Colonne gauche 270 px (Médias, Titres, Éléments, Sons) ; chaque onglet a la largeur de son nom. Réglages à droite 272 px. L'image prend le reste.
- Ces tailles sont celles de départ. On tire le bord entre deux zones pour les changer ; un trait gris de 3 x 36 marque la prise, un double-clic revient au départ. L'image garde au moins 340 x 130. Les tailles et les paramètres sont gardés d'une fois sur l'autre.
- Timeline en bas : outils 46 px, règle 24 px, en-têtes de piste 172 px. Pistes : Titres 34, Vidéo 66 (vignettes), Sons 40 et Musique 40 (forme du son).

## Éléments du montage
- Onglet Éléments : quatre boutons, Formes, Autocollants, Transitions, Filtres, puis neuf tuiles de 78 x 66, trois par rangée. Leur image vient du vrai moteur et ne bouge pas. Le filtre ou la transition en place est jaune ; « Aucun » l'enlève.
- Un clic pose à la barre de lecture. Tout se glisse aussi dans la timeline, comme un titre, une scène ou un fichier : un trait rose montre où ça tombe, un cadre rose de 4 montre le clip qui recevrait le filtre.
- Sur l'image, un élément a les mêmes poignées que dans Motion. À droite, la même fiche, sans losanges ni ordre des calques ; sa position est derrière « Avancé ».
- Dans les réglages d'un clip, un bouton nomme le filtre et un autre la transition : ils ouvrent l'onglet, les tuiles n'existent qu'à un endroit. Tant que l'onglet montre les filtres ou les transitions, leur réglage passe en haut de la fiche.
- Autocollants dessinés par Studio : aplats, contour blanc, aucune image ni police d'ailleurs.

## Accueil
- Premier écran, marges de 20 partout. Gauche, 320 : le format, puis trois blocs de 96 de haut, Montage (vert), Motion (rose), IA (bleu), puis le bouton « Plugins ».
- Droite, dans cet ordre, 24 d'écart. « Mes films » : les trois plus récents, ou tous. Tuile : image de 320 x 180, nom, durée et date (« il y a 2 jours »), dupliquer et corbeille. Supprimer demande un appui de trois secondes, puis une ligne propose « Le remettre ».
- « Plugins » : les plugins livrés pas encore installés, en tuiles de 238 x 170 (nom, ce qu'il fait, « Voir » puis l'accord habituel), et « Mes plugins ».
- « Partir d'un modèle » : trois lignes de 80 avec une vraie image de 142 x 80 (Intro, Réel vertical, Anniversaire). Le film s'ouvre sur le premier texte à changer.
- « Pour débuter » (trois mots numérotés) : seulement tant qu'il n'y a aucun film.

## Fenêtres
- 520 de large ; 640 pour Paramètres, Versions et Aide. Titre 19/800, croix de 36. Le contenu défile si la fenêtre de Studio est petite.
- Paramètres : huit lignes au plus, le nom à gauche (168), les choix à droite, l'actuel en jaune. Pas de bouton « Enregistrer » : tout est gardé tout de suite.
- Versions : garder en haut, puis une ligne par version, la plus récente d'abord, avec « Revenir à celle-ci » et « Rouvrir en nouveau film ».
- Supprimer un film ou une scène : bouton orange de 260 x 44, « Maintenir pour supprimer », qui se remplit en trois secondes avec un compte à rebours. Relâcher annule. « Garder » a le focus.

## Page Motion
- Une scène à la fois : règle à zéro, lecture limitée à la scène. « Film derrière » montre ou cache le montage dessous ; il est caché au départ, et l'aimant ne colle alors pas aux clips.
- Dans le montage, une scène est un bloc rose sur la piste Motion. Double-clic : elle s'ouvre.
- Les films ont de la profondeur, des ombres et des dégradés ; l'interface reste à plat.
- Gauche : ajouter. Quinze tuiles de 78 x 54, trois par rangée, toutes visibles, sans « Plus ». La caméra a son bouton de toute la largeur : elle agit sur la scène, pas sur un calque.
- Caméra : un calque de la timeline, sans cadre sur l'image. Sa fiche n'a pas d'onglets : six mouvements en tuiles, leur force, « Étager les calques », puis les flous et le grain. L'ajouter étage les calques et fait avancer doucement ; un seul « Annuler » enlève tout.
- « Distance » n'est dans la fiche d'un calque que si la scène a une caméra.
- Droite : une seule fiche pour l'objet choisi, son nom en haut, puis deux onglets, Réglages et Animation (Entrée, Sortie, En continu et la courbe du losange choisi). Sans calque choisi, la fiche est celle de la scène. Tuiles d'effet de 78 x 54, trois par rangée : trois instants de l'effet, calculés par le vrai moteur. L'effet en place est jaune.
- Réglages : un clic sur une valeur changée la remet comme au départ. Losange de 38 x 38, plein quand une image clé est posée à la tête de lecture.
- Bas : calques, celui du dessus en haut. Rangées de 33, réglages du calque choisi dépliés en rangées de 28. Un trait de 5 en bas d'une barre rose montre l'entrée et la sortie. La courbe se tire par ses deux carrés.
- Couleur : en premier dans les réglages, douze couleurs prêtes, « Autre… » ouvre trois curseurs avec leurs nuances en blocs à plat. Son losange fait changer la couleur dans le temps ; dans la timeline, il est rempli de sa couleur.
- Couleur, Dégradé, Contour : trois onglets fins au-dessus d'une seule palette. Un point dit lequel est posé.
- Lumière : Coins ronds, Ombre, Halo, Flou, de 0 à 100 %, après la place et avant « Avancé ». Une forme neuve a une ombre légère, un fond neuf un dégradé.
- Vitesse d'une entrée ou d'une sortie : six allures en tuiles, puis la courbe à tirer quand l'une est choisie. Un second clic rend à l'effet la sienne.
- Losanges : `Shape` à plat de 14 points, blancs ; orange `#f2542d` quand il est choisi. Jamais un carré tourné.
- Sur l'image : trait de 2 bleu `#1e8bff`, huit poignées blanches de 12, une poignée ronde pour tourner. La rotation colle à 0, 45, 90°. Un trait rose trace son chemin.
- Points d'ancrage : pendant qu'on tire un calque, des ronds roses marquent les coins, les milieux et le centre des autres. Il s'y colle à 8 points, et un trait rose de 2 montre où. Même trait dans la timeline, pour les bords, les losanges et la tête. Le bouton Aimant coupe tout.
- Un calque non déplié montre ses losanges en petit, en bas de sa barre.
- Accueil, Annuler et Refaire perdent leur texte sous 1170 points de large, Lire sous 1000 ; « Enregistré » et la durée totale disparaissent.

## Page IA
- Un studio, pas un montage avec un panneau : ni timeline, ni onglets de fichiers. On crée en demandant, on regarde en grand, on garde ou on refuse.
- Gauche, 28 % de la fenêtre, entre 280 et 380 : la discussion. En haut « Nouvelle discussion » et « Anciennes » ; en bas le champ, le modèle et « Envoyer ».
- Centre : le film, le plus grand possible. Film vide : le champ de la demande est au centre (560 au plus) tant que rien n'est dit ; dessous, six exemples facultatifs en tuiles de 150 à 200. Un clic envoie une demande bien écrite.
- Proposition : une barre de 54 juste sous l'image, Avant / Après, « Une autre version », « Refuser », « Garder ». Ce qui change est dit dans la discussion.
- Bas : le plan du film, une bande de cartes de 124 dans l'ordre du temps, scènes, clips, titres et sons. « Nouveau » et « Modifié » sur ce que la proposition touche.
- Droite, 272 : seulement quand une carte est choisie. Une scène montre ses calques ; un calque ouvre la même fiche que Motion ; le reste, les mêmes réglages que le montage.
- Modèles : une liste (opencode : les gratuits seulement). Le nom, une phrase qui dit à quoi il sert, le choisi en jaune. Huit au plus, puis « Les N modèles » avec une recherche.
- Aucun assistant : la page entière sert à en installer un.

## Plugins
- « Catalogue en ligne » (accueil et fenêtre des plugins) : la liste publiée sur le site, un bouton « Installer » par plugin, puis l'accord habituel. Le site n'est contacté que sur ce clic.
- Un plugin ne dessine rien : Studio montre son panneau avec ses propres boutons, curseurs et champs. L'onglet « Plugins » est toujours là dans le montage : en haut « Gérer mes plugins », puis leurs outils, ou les plugins à essayer s'il n'y en a aucun.
- Avant d'installer : ce qu'il fait, puis ce qu'il ne peut pas faire, puis « Installer » et « Ne pas installer ».
- Un thème de plugin change les couleurs, jamais les formes ni les tailles. Ses contrastes sont vérifiés comme ceux de Studio.

## Écouter les vidéos
- Onglet Titres : « Sous-titres automatiques » et « Régler l'écoute » avant les modèles. Pendant l'écoute, une phrase et « Arrêter l'écoute » les remplacent.
- Fenêtre de 520 : le choix « Ce PC » ou « Un service en ligne » en premier, puis une phrase qui dit où va le son, puis les réglages. La clé est toujours masquée. L'adresse et le modèle sont derrière « Avancé ».

## Composants
- `rune-kit` pour les champs de texte et les fenêtres ; `rune_kit::headless` pour les curseurs (poignée rectangulaire 16 x 20).
- Icônes Lucide (ISC), trait de 2.
