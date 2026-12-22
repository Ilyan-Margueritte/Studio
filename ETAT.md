# Où on en est (22 décembre 2026)

## Essayé pour de vrai sous Windows, avec souris et clavier (`essai-interface.py`)
- Importer une vidéo, la couper, déplacer un morceau, le raccourcir, annuler.
- Ajouter un titre et changer son texte.
- Lire le film ; exporter en MP4 1080p 16:9, vérifié avec `ffprobe`.
- Enregistrement automatique : le film est là quand on rouvre Studio.
- Créer un diagnostic.
- Mise à jour signée : trouvée, téléchargée, installée à la fermeture.
- Écran d'accueil : commencer un film, en rouvrir un.
- Page Motion : ajouter une forme, l'animer, la déplacer à la souris sur l'image, poser un losange, changer sa couleur.
- Supprimer une scène, puis la remettre avec « Annuler ».
- Tirer le bord des zones, et revenir à la taille de départ par un double-clic.
- Supprimer un film depuis l'accueil, puis « Le remettre ».
- Un agent modifie le film pendant qu'il est ouvert dans Studio, et « Annuler » enlève ses changements.
- Écran de 1366 x 768.

## Essayé sans l'interface (tests et ligne de commande)
- Photo avec transparence dans un calque, les 22 effets, scènes déplacées et étirées.
- Fondus, musique coupée, éléments dupliqués, films renommés.
- Photos, musique, vidéo verticale, export 9:16.
- Volume, zoom, lumière, styles et animations des titres.
- Sous-titres automatiques sur le PC, avec une vraie voix en anglais : 11 secondes écoutées en 16 secondes.
- Écoute par un service en ligne : avec un faux serveur seulement, jamais avec une vraie clé.
- Chaque commande de `agent/monter-un-film`, sous Windows et Linux.
- L'exemple de `agent/animer-un-film`, sous Linux.
- Film abîmé ou disque plein : rien n'est écrasé.
- Remplacement du programme pendant qu'il tourne.
- Lecture à 30 images par seconde sur 2 cœurs sans carte graphique, environ 210 Mo.

## Écrit, mais pas encore essayé avec l'interface
- Glisser des fichiers depuis un dossier.
- Importer une musique ou un bruitage, export en 720p, arrêt d'un export.
- Curseurs de réglage, pistes masquées.
- Points d'ancrage entre calques et dans la timeline, losanges de couleur tirés, couleur libre (calcul testé, pas le geste).
- Poignées pour étirer et tourner, courbe tirée à la souris (calcul testé, pas le geste).
- Photo ajoutée avec le bouton, changement de nom, double-clic sur une scène.
- Fenêtre « Régler l'écoute », et les sous-titres lancés avec le bouton.

## Pas encore dans l'app
- Vidéo dans un calque, détourage automatique d'une photo, flou.
- Fondu enchaîné entre deux clips, vitesse des clips, scènes toutes prêtes.

## Limites connues
- Le son n'a pas pu être écouté : les PC de GitHub n'ont pas de haut-parleurs.
- Windows affiche un avertissement au premier lancement : le programme n'est pas signé par un éditeur connu.
- Un clip dont la vidéo d'origine a été déplacée ne se lit plus.
- Studio se met à jour tout seul sous Windows seulement.
- OpenAI retire son modèle `whisper-1` le 26 février 2027 : Groq est proposé d'abord.
- Juste après un import, la lecture saccade sur un petit PC le temps de préparer la copie légère de la vidéo.
- Les copies légères et les films de la corbeille ne sont jamais effacés.

## À essayer sur un vrai PC
1. Décompresser le zip, lancer Studio, suivre `NOTICE.txt`.
2. Écouter le son pendant la lecture et dans le MP4.
3. Importer une vraie vidéo de téléphone, longue si possible.
4. Essayer « Sous-titres automatiques » sur une vidéo en français.
5. En cas de souci : « Aide », « Créer un diagnostic ».
