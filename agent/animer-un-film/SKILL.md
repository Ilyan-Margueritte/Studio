---
name: animer-un-film
description: Créer une vidéo animée (motion design) dans Studio avec studio-cli. À utiliser pour une annonce, une intro, un générique, un avant/après ou des textes et formes animés.
---

# Animer un film dans Studio

Lis d'abord les règles de `monter-un-film` : mêmes commandes, 30 images = 1 seconde.
Tout est fait de calques : `fond`, `rond`, `carre`, `texte`. Le dernier ajouté est au-dessus. Pas de photo ni de vidéo dans un calque : elles vont dans le montage, sous les calques.

## 1. Écrire le plan avant d'animer
Une idée par scène, 2 à 4 secondes chacune. Montre le plan à la personne si le film dépasse 15 secondes.

| Film | Scènes |
|---|---|
| Annonce, 10 s | accroche, la nouveauté, quoi faire |
| Avant / après, 15 s | le problème, le changement, le résultat |
| Intro de chaîne, 4 s | une forme, le nom |

## 2. Règles de mouvement
- **Entrée** : 12 à 20 images, courbe `[0.16,1.0,0.3,1.0]` : part vite, se pose en douceur.
- **Sortie** : 8 à 12 images, courbe `[0.7,0.0,0.84,0.0]`. Toujours plus courte que l'entrée.
- **Décalage** : 4 à 8 images entre deux éléments qui arrivent. Jamais tout en même temps.
- **Lecture** : un texte reste immobile au moins une demi-seconde, plus une seconde pour 3 mots.
- **Scènes** : la suivante commence 10 à 15 images avant la fin de la précédente, sinon on voit un trou.
- **Un seul effet fort par scène.** `rebondit` pour une forme ou un mot, pas pour une phrase.
- Jamais plus de 2 textes à la fois. 3 couleurs au plus dans tout le film, avec un fort contraste entre texte et fond.
- Texte principal : taille 0.14 à 0.22. Second texte : 0.07 à 0.09. Rien à moins de 8 % des bords.

## 3. Exemple complet : une annonce de 8 secondes
Dans un film neuf, les numéros suivent l'ordre de création : 1, 2, 3…
```
studio-cli nouveau Annonce
studio-cli faire Annonce '{"action":"ajouter_calque","debut":0,"forme":"fond"}' '{"action":"ajouter_calque","debut":0,"forme":"rond"}' '{"action":"ajouter_calque","debut":8,"forme":"texte"}' '{"action":"ajouter_calque","debut":100,"forme":"fond"}' '{"action":"ajouter_calque","debut":110,"forme":"texte"}' '{"action":"ajouter_calque","debut":118,"forme":"texte"}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":1,"forme":"fond","couleur":[23,24,28],"visible":true,"debut":0,"duree":120,"x":{"base":0.5},"y":{"base":0.5},"taille":{"base":1},"rotation":{"base":0},"opacite":{"base":1}}}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":2,"forme":"rond","couleur":[242,84,45],"visible":true,"debut":0,"duree":120,"x":{"base":0.5},"y":{"base":0.5},"taille":{"base":0.8},"rotation":{"base":0},"opacite":{"base":1}}}' '{"action":"animer_calque","id":2,"modele":"rebondit"}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":3,"forme":"texte","texte":"Nouveau","couleur":[255,255,255],"visible":true,"debut":8,"duree":112,"x":{"base":0.5},"y":{"base":0.5},"taille":{"base":0.16},"rotation":{"base":0},"opacite":{"base":1}}}' '{"action":"animer_calque","id":3,"modele":"apparait"}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":4,"forme":"fond","couleur":[249,200,14],"visible":true,"debut":100,"duree":140,"x":{"base":0.5},"y":{"base":0.5},"taille":{"base":1},"rotation":{"base":0},"opacite":{"base":1}}}' '{"action":"animer_calque","id":4,"modele":"glisse"}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":5,"forme":"texte","texte":"Tout en un clic","couleur":[23,24,28],"visible":true,"debut":110,"duree":130,"x":{"base":0.5},"y":{"base":0.45},"taille":{"base":0.18},"rotation":{"base":0},"opacite":{"base":1}}}' '{"action":"animer_calque","id":5,"modele":"glisse"}'
studio-cli faire Annonce '{"action":"modifier_calque","calque":{"id":6,"forme":"texte","texte":"Disponible demain","couleur":[23,24,28],"visible":true,"debut":118,"duree":122,"x":{"base":0.5},"y":{"base":0.64,"cles":[{"t":0,"valeur":0.72,"courbe":[0.16,1.0,0.3,1.0]},{"t":18,"valeur":0.64,"courbe":[0.65,0.0,0.35,1.0]}]},"taille":{"base":0.08},"rotation":{"base":0},"opacite":{"base":1}}}' '{"action":"animer_calque","id":6,"modele":"apparait"}'
studio-cli voir Annonce images-annonce 6 60 104 112 200
studio-cli exporter Annonce annonce.mp4
```
Dans `cles`, `t` compte depuis le début du calque, et `courbe` mène de ce losange au suivant.
Le fond jaune qui glisse par-dessus la première scène sert de changement de scène.

## 4. Regarder, corriger
Regarde trois moments par scène : pendant l'entrée, une fois posé, pendant le changement de scène. Vérifie :
- le texte tient dans l'image, ou dans sa forme, et se lit sur son fond ;
- on ne voit jamais de noir vide entre deux scènes ;
- deux textes ne se touchent pas.

En vertical (`studio-cli nouveau Annonce vertical`), l'image fait 1080 de large : coupe les phrases en deux calques, ou baisse la taille.
