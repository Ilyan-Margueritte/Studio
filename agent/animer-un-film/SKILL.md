---
name: animer-un-film
description: Créer une vidéo animée (motion design) dans Studio avec studio-cli. À utiliser pour une annonce, une intro, un générique, un avant/après ou des textes et formes animés.
---

# Animer un film dans Studio

Lis d'abord les règles de `monter-un-film` : mêmes commandes, 30 images = 1 seconde.
Un film Motion est une suite de **scènes**. Une scène contient des **calques** : `texte`, `image`, `fond`, `rond`, `carre`, `triangle`, `etoile`, `fleche`, `trait`, `anneau`, `cadre`, `coeur`, `bulle` (de dialogue), `hexagone`, `lueur` (une lumière douce) et `camera` (elle ne se dessine pas, elle filme la scène). Le dernier ajouté est au-dessus.
Neuf autocollants, qui bougent tout seuls, s'utilisent comme une forme : `sourire`, `feu`, `eclair`, `soleil`, `couronne`, `cloche`, `coche`, `croix`, `etincelles`. `couleur` change leur couleur principale. Un ou deux par film.
Dans le montage, chaque scène est un bloc de la piste Motion : la déplacer déplace tous ses calques. Pas de vidéo dans un calque : elle va dans le montage, sous les scènes.

Une scène peut aussi attendre dans Médias et se poser plusieurs fois. `creer_scene` la fait d'un coup ; un calque y dit seulement ce qui change d'un calque neuf, et son `debut` compte depuis le début de la scène :
`{"action":"creer_scene","nom":"Bandeau","calques":[{"forme":"carre","duree":90,"couleur":[23,24,28],"y":0.8,"taille":0.2,"largeur":5},{"forme":"texte","texte":"Bonjour","debut":8,"duree":82,"y":0.8,"taille":0.08}]}`
Elle rend le numéro de la scène. `{"action":"poser_scene","id":9,"debut":60}` la met dans le montage ; recommence pour une copie. Modifier une copie change toutes les autres, sauf après `{"action":"detacher_scene","id":9}`. `{"action":"ranger_scene","id":9}` l'enlève du montage et la garde dans Médias. Avec `"debut":60` dans `creer_scene`, elle va directement dans le montage.

## 1. Écrire le plan avant d'animer
Une idée par scène, 2 à 4 secondes chacune. Montre le plan à la personne si le film dépasse 15 secondes.

| Film | Scènes |
|---|---|
| Annonce, 10 s | accroche, la nouveauté, quoi faire |
| Avant / après, 15 s | le problème, le changement, le résultat |
| Intro de chaîne, 4 s | une forme, le nom |

## 2. Les effets
`{"action":"animer_calque","id":4,"moment":"entree","effet":"mots","duree":20}`. Moments : `entree`, `sortie`, `continu`. Sans `effet`, l'effet est enlevé.

| Moment | Effets |
|---|---|
| `entree` et `sortie`, sobres | `fondu`, `flou` (sort du flou en se posant), `monte` (petit glissé en fondu), `grandit`, `devoile` (un bord droit découvre), `zoom`, `gauche`, `droite`, `haut`, `bas` |
| `entree` et `sortie`, forts | `rebondit`, `gelatine`, `pivote`, `tourne`, `tombe`, `balance`, `etire`, `deroule` |
| `entree` et `sortie`, texte seulement | `lettres`, `mots`, `machine`, `curseur` (machine avec son curseur), `lettres_grandissent`, `lettres_tournent`, `eparpille`, `compteur` (le premier nombre du texte monte depuis zéro) |
| `continu` | `flotte`, `pulse`, `battement` (deux coups, une pause), `tremble`, `secoue`, `saute`, `va_et_vient`, `berce`, `tourne_sans_fin`, `zoom_lent`, `clignote` ; pour un texte : `vague` |

Sans `duree`, chaque effet prend celle qui lui va. Une sortie est entièrement finie à la dernière image. Un glissement part juste hors de l'image, où que soit le calque.
`animer_calque` marche aussi sur un titre du montage, avec son numéro, pour `entree` et `sortie`.
Sur un rond ou un anneau, tout ce qui tourne ne se voit pas. Sur un `fond`, reste aux effets sobres : `fondu`, `devoile`, un glissement, `zoom_lent`.
Dans un calque, `"epaisseur":0.1` règle le bord d'un `trait`, d'un `anneau` ou d'un `cadre`, de 0.01 à 0.5 de sa hauteur. La `taille` d'un `trait` est sa longueur.
Dans un texte, `"colonne":0.9` est la longueur d'une ligne, en part de la largeur de l'image, avant de passer à la suivante. `creer_scene` la met déjà ; ajoute-la avec `modifier_calque` à un petit texte coupé trop tôt.

Dans un effet, `"courbe"` change sa vitesse : `"entree":{"effet":"gauche","duree":18,"courbe":[0.34,1.56,0.64,1.0]}` dépasse puis revient ; `[0.16,1.0,0.3,1.0]` freine longtemps.

### Profondeur
Une scène animée a une caméra, sauf un bandeau posé sur une vidéo. C'est un calque de la durée de la scène : `x` et `y` sont ce qu'elle regarde (0.5 au milieu), `taille` son zoom (1 au repos). Un seul mouvement lent par scène, sur toute sa durée :
`{"forme":"camera","duree":120,"taille":{"base":1,"cles":[{"t":0,"valeur":1,"courbe":[0.3,0.35,0.45,0.95]},{"t":119,"valeur":1.15,"courbe":[0.3,0.35,0.45,0.95]}]},"flou":0.2,"flou_mouvement":0.5,"grain":0.12}`
Pour passer de gauche à droite : `x` de 0.46 à 0.54. Jamais plus de 0.1 de chaque côté, ni un zoom de plus de 1.4.
Chaque calque a une `profondeur` : 0 sur l'image, 0.5 à 1.5 au loin (bouge moins), -0.1 à -0.2 devant (bouge plus). Un texte et la forme qui le porte ont la même. Un `fond` ne bouge pas.
Sur la caméra, `flou` trouble ce qui est loin de sa propre `profondeur`, `flou_mouvement` étire ce qui va vite, `grain` donne un grain de film.

### Lumière et matière
Tout va de 0 à 1 et vaut 0 sans rien dire, sauf ce qui est précisé.

| Réglage | Effet |
|---|---|
| `degrade` | couleur d'arrivée, `[r,v,b]` ; `degrade_angle` 90 vers le bas, 0 vers la droite ; `degrade_rond` part du milieu |
| `ombre` | ombre douce dessous ; 0.3 à 0.5 suffit |
| `halo` | lumière autour, de sa couleur ; un seul calque par scène |
| `arrondi` | coins ronds d'un `carre`, d'un `cadre`, d'une photo, d'une forme à angles |
| `contour`, `contour_couleur` | trait autour, en part de la hauteur, 0.01 à 0.05 ; `"vide":true` ne garde que lui |
| `flou`, `flou_mouvement` | flou fixe ; traînée quand il file |

Pour un trajet à toi, pose des losanges dans `cles` : `"y":{"base":0.6,"cles":[{"t":0,"valeur":0.8,"courbe":[0.16,1.0,0.3,1.0]},{"t":18,"valeur":0.6,"courbe":[0.65,0.0,0.35,1.0]}]}`. `t` compte depuis le début du calque, et `courbe` mène de ce losange au suivant.

Nomme tes scènes et tes calques, la personne les retrouve ainsi dans Studio : `{"action":"renommer","id":4,"nom":"Titre"}`. Un nom vide remet le nom automatique.

`largeur` étire un calque : 1 garde sa forme, 2 le rend deux fois plus large.
Polices : `Jost` (droite, nette), `Bebas Neue` (haute, pour un titre fort) et `DM Serif Display` (élégante).

Une photo : `studio-cli photo Annonce portrait.png 30` la pose dans la scène visible à l'image 30. Un PNG détouré garde sa transparence. Studio ne détoure pas les photos : demande un fichier déjà détouré.

## 3. Règles de mouvement
- **Entrée** : 12 à 20 images, 27 et plus pour un texte découpé, 45 pour un `compteur`. **Sortie** : 8 à 12, toujours plus courte.
- **Décalage** : 4 à 8 images entre deux éléments qui arrivent. Jamais tout en même temps.
- **Lecture** : un texte reste immobile au moins une demi-seconde, plus une seconde pour 3 mots.
- **Scènes** : la suivante commence 10 à 15 images avant la fin de la précédente, sinon on voit un trou.
- **Un seul effet fort par scène.** `rebondit` pour une forme ou un mot, pas pour une phrase. `continu` sur un seul calque.
- Jamais plus de 2 textes à la fois, hors liste. 3 couleurs au plus dans tout le film, avec un fort contraste entre texte et fond.
- Texte principal : taille 0.14 à 0.22. Second texte : 0.07 à 0.09. Rien à moins de 8 % des bords.

**Style par défaut, sobre et profond.** De l'arrière vers l'avant :
1. un `fond` en dégradé, sombre ou très clair, dans une seule famille de teintes ;
2. une ou deux `lueur` au loin (`profondeur` 1 à 1.6, `taille` 1.3 à 1.9, `opacite` 0.4 à 0.7) ;
3. au plus un grand motif discret à `profondeur` 1 : un `anneau` fin, un chiffre `vide`, `opacite` sous 0.5 ;
4. le texte principal à `profondeur` -0.15, blanc ou presque, `ombre` 0.4 à 0.5, puis le second texte ;
5. la `camera`, en dernier.
Pas d'aplat vif sans dégradé, pas de forme posée là sans raison, pas de rebond sur un film sérieux.

**Style collage**, seulement si on le demande : fond papier `[239,230,208]`, une seule couleur vive, une photo détourée devant un rond de cette couleur, un gros mot en `DM Serif Display` avec `mots`.

## 4. Exemple complet : une annonce de 8 secondes
Dans un film neuf, les numéros suivent l'ordre de création, scènes comprises : ici la scène 1 contient 2, 3 et 4 ; la scène 5 contient 6, 7 et 8 ; 9 et 10 sont leurs caméras.
```
studio-cli nouveau Annonce
studio-cli faire Annonce '{"action":"ajouter_scene","debut":0}' '{"action":"ajouter_calque","debut":0,"forme":"fond","scene":1}' '{"action":"ajouter_calque","debut":0,"forme":"lueur","scene":1}' '{"action":"ajouter_calque","debut":8,"forme":"texte","scene":1}'
studio-cli faire Annonce '{"action":"ajouter_scene","debut":100}' '{"action":"ajouter_calque","debut":100,"forme":"fond","scene":5}' '{"action":"ajouter_calque","debut":110,"forme":"texte","scene":5}' '{"action":"ajouter_calque","debut":118,"forme":"texte","scene":5}'
studio-cli faire Annonce '{"action":"ajouter_calque","debut":0,"forme":"camera","scene":1}' '{"action":"ajouter_calque","debut":100,"forme":"camera","scene":5}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":2,"forme":"fond","couleur":[10,12,24],"visible":true,"debut":0,"duree":120,"x":{"base":0.5},"y":{"base":0.5},"taille":{"base":1},"rotation":{"base":0},"opacite":{"base":1},"degrade":[38,32,84],"degrade_angle":60}}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":3,"forme":"lueur","couleur":[84,104,255],"visible":true,"debut":0,"duree":120,"x":{"base":0.72},"y":{"base":0.3},"taille":{"base":1.7},"rotation":{"base":0},"opacite":{"base":0.7},"profondeur":{"base":1.4},"entree":{"effet":"fondu","duree":24}}}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":4,"forme":"texte","texte":"Nouveau","police":"Bebas Neue","couleur":[255,255,255],"visible":true,"debut":8,"duree":112,"x":{"base":0.5},"y":{"base":0.5},"taille":{"base":0.3},"rotation":{"base":0},"opacite":{"base":1},"profondeur":{"base":-0.15},"degrade":[168,180,255],"ombre":0.5,"entree":{"effet":"lettres","duree":28,"courbe":[0.16,1.0,0.3,1.0]}}}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":9,"forme":"camera","couleur":[255,255,255],"visible":true,"debut":0,"duree":120,"x":{"base":0.5},"y":{"base":0.5},"taille":{"base":1,"cles":[{"t":0,"valeur":1,"courbe":[0.3,0.35,0.45,0.95]},{"t":119,"valeur":1.14,"courbe":[0.3,0.35,0.45,0.95]}]},"rotation":{"base":0},"opacite":{"base":1},"flou_mouvement":0.5,"grain":0.12}}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":6,"forme":"fond","couleur":[34,40,120],"visible":true,"debut":100,"duree":140,"x":{"base":0.5},"y":{"base":0.5},"taille":{"base":1},"rotation":{"base":0},"opacite":{"base":1},"degrade":[96,72,224],"degrade_angle":60,"entree":{"effet":"gauche","duree":14}}}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":7,"forme":"texte","texte":"Tout en un clic","police":"DM Serif Display","couleur":[255,255,255],"visible":true,"debut":110,"duree":130,"x":{"base":0.5},"y":{"base":0.45},"taille":{"base":0.2},"rotation":{"base":0},"opacite":{"base":1},"profondeur":{"base":-0.15},"ombre":0.5,"entree":{"effet":"mots","duree":24}}}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":8,"forme":"texte","texte":"Disponible demain","couleur":[214,220,255],"visible":true,"debut":118,"duree":122,"x":{"base":0.5},"y":{"base":0.66},"taille":{"base":0.08},"rotation":{"base":0},"opacite":{"base":1},"profondeur":{"base":0.2},"entree":{"effet":"flou","duree":18},"sortie":{"effet":"fondu","duree":10}}}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":10,"forme":"camera","couleur":[255,255,255],"visible":true,"debut":100,"duree":140,"x":{"base":0.47,"cles":[{"t":0,"valeur":0.47,"courbe":[0.3,0.35,0.45,0.95]},{"t":139,"valeur":0.53,"courbe":[0.3,0.35,0.45,0.95]}]},"y":{"base":0.5},"taille":{"base":1},"rotation":{"base":0},"opacite":{"base":1},"flou_mouvement":0.5,"grain":0.12}}'
studio-cli faire Annonce '{"action":"renommer","id":1,"nom":"Accroche"}' '{"action":"renommer","id":4,"nom":"Mot fort"}'
studio-cli voir Annonce images-annonce 6 60 104 112 200
studio-cli exporter Annonce annonce.mp4
```
`modifier_calque` remplace tout le calque : un effet absent est enlevé. Seul le nom reste, s'il est absent.
Le fond violet qui entre par-dessus la première scène sert de changement de scène.

## 5. Regarder, corriger
Regarde trois moments par scène : pendant l'entrée, une fois posé, pendant le changement de scène. Vérifie :
- le texte tient dans l'image, ou dans sa forme, et se lit sur son fond ;
- on ne voit jamais de noir vide entre deux scènes ;
- deux textes ne se touchent pas.

En vertical (`studio-cli nouveau Annonce vertical`), l'image fait 1080 de large : coupe les phrases en deux calques, ou baisse la taille.
