// Les nouveautés que le site annonce. SEUL FICHIER À CHANGER quand l'une d'elles est dans une
// version publiée : passer `pret` à true. Elle quitte alors « En préparation » pour « Ajouté
// récemment », et la limite qui parle d'elle (data-limite="id" dans questions.html) disparaît.
// Une ligne retirée d'ici n'est plus annoncée nulle part.
"use strict";
const NOUVEAUTES = [
  { id: "fiche", pret: true, nom: "Fiche d’objet", texte: "Le nom, les réglages et les animations d’un objet Motion au même endroit." },
  { id: "effets", pret: true, nom: "Nouveaux effets et nouvelles formes", texte: "Trait, anneau, cadre, cœur, bulle, et d’autres façons d’arriver ou de partir." },
  { id: "copier", pret: true, nom: "Copier et coller", texte: "Choisir plusieurs éléments à la fois, les copier et les coller dans la timeline." },
  { id: "parametres", pret: true, nom: "Paramètres", texte: "Un écran pour régler Studio à votre façon." },
  { id: "versions", pret: true, nom: "Versions d’un film", texte: "Garder une étape de votre film et y revenir plus tard." },
  { id: "ia", pret: true, nom: "Studio IA", texte: "Demander un changement en français, le voir, puis l’accepter ou le refuser." },
  { id: "bruitages", pret: true, nom: "Bruitages", texte: "Fabriquer un bruitage dans Studio, ou en choisir un libre de droits dans une bibliothèque en ligne." },
  { id: "fondu", pret: true, nom: "Fondu entre deux clips", texte: "Une vidéo s’efface pendant que la suivante apparaît." },
  { id: "vitesse", pret: true, nom: "Vitesse des clips", texte: "Ralentir ou accélérer une vidéo." },
  { id: "scenes", pret: true, nom: "Scènes toutes prêtes", texte: "Des animations à poser dans le film, puis à changer." },
  { id: "suivre", pret: true, nom: "Tout suit", texte: "Les titres et les sons restent avec leur clip quand le montage bouge." },
  { id: "retrouver", pret: true, nom: "Retrouver un fichier", texte: "Une vidéo déplacée se remet en place, avec les autres fichiers du même dossier." },
  { id: "plugins", pret: true, nom: "Plugins", texte: "Des scènes, des couleurs ou des outils en plus, sans accès à vos fichiers ni à Internet." },
];
