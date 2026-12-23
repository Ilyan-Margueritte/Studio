// Les nouveautés que le site annonce. SEUL FICHIER À CHANGER quand l'une d'elles est dans une
// version publiée : passer `pret` à true. Elle quitte alors « En préparation » pour « Ajouté
// récemment », et la limite qui parle d'elle (data-limite="id" dans questions.html) disparaît.
// Une ligne retirée d'ici n'est plus annoncée nulle part.
"use strict";
const NOUVEAUTES = [
  { id: "fiche", pret: false, nom: "Fiche d’objet", texte: "Le nom, les réglages et les animations d’un objet Motion au même endroit." },
  { id: "effets", pret: false, nom: "Nouveaux effets et nouvelles formes", texte: "Trait, anneau, cadre, cœur, bulle, et d’autres façons d’arriver ou de partir." },
  { id: "copier", pret: false, nom: "Copier et coller", texte: "Choisir plusieurs éléments à la fois, les copier et les coller dans la timeline." },
  { id: "parametres", pret: false, nom: "Paramètres", texte: "Un écran pour régler Studio à votre façon." },
  { id: "versions", pret: false, nom: "Versions d’un film", texte: "Garder une étape de votre film et y revenir plus tard." },
  { id: "ia", pret: false, nom: "Studio IA", texte: "Demander un changement en français, le voir, puis l’accepter ou le refuser." },
  { id: "bruitages", pret: false, nom: "Bruitages", texte: "Fabriquer un bruitage dans Studio, ou en choisir un libre de droits dans une bibliothèque en ligne." },
  { id: "fondu", pret: false, nom: "Fondu entre deux clips", texte: "Une vidéo s’efface pendant que la suivante apparaît." },
  { id: "vitesse", pret: false, nom: "Vitesse des clips", texte: "Ralentir ou accélérer une vidéo." },
  { id: "scenes", pret: false, nom: "Scènes toutes prêtes", texte: "Des animations à poser dans le film, puis à changer." },
];
