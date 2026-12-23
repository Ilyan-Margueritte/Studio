# Où on en est (23 décembre 2026, version 0.5.1)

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
- Remettre une vidéo déplacée avec « Retrouver ».
- Poser un média à la barre de lecture, fondu enchaîné, vitesse d'un clip, cadrage à la souris, « Tout suit ».
- Onglet Éléments : poser une flèche, la tirer sur l'image, la glisser dans la timeline, poser un filtre et une transition.
- Garder une version du film, ouvrir les paramètres.
- Fermer Studio pendant un export : il demande avant.
- Installer un plugin livré avec Studio et créer un générique avec lui.
- Écran de 1366 x 768.

## Essayé sans l'interface (tests et ligne de commande)
- Photo avec transparence dans un calque, 26 effets d'entrée et de sortie, 12 en continu, 14 formes, scènes déplacées et étirées.
- Neuf formes prêtes, neuf autocollants animés dessinés par Studio, huit transitions, huit filtres de couleur à force réglable.
- Fondus, musique coupée, éléments dupliqués, films renommés.
- Photos, musique, vidéo verticale, export 9:16.
- Volume, zoom, lumière, styles et animations des titres.
- Sous-titres automatiques sur le PC, avec une vraie voix en anglais : 11 secondes écoutées en 16 secondes.
- Écoute par un service en ligne : avec un faux serveur seulement, jamais avec une vraie clé.
- Chaque commande de `agent/monter-un-film`, sous Windows et Linux.
- L'exemple de `agent/animer-un-film`, sous Linux.
- Film abîmé ou disque plein : rien n'est écrasé.
- Remplacement du programme pendant qu'il tourne.
- Lecture à 30 images par seconde sur 2 cœurs sans carte graphique, environ 215 Mo, même avec un fondu enchaîné.
- Les huit scènes prêtes avec caméra, ombres, halos et flous : 30 images par seconde, aucune perdue, 219 Mo, sur le même PC. Cinq calques très rapides avec tout à la fois demandent jusqu'à 23 ms par image (mesuré sous Linux seulement).
- Assistant IA : avec un faux assistant et un faux service seulement, jamais avec un vrai compte Claude Code ou opencode. La qualité des films et des plugins écrits par un vrai modèle n'est donc pas mesurée.
- opencode 1 par son serveur (`opencode serve`) : essayé avec un faux serveur et le vrai opencode devant un faux service, sur GitHub ; jamais avec un vrai modèle. opencode 2 passe encore par `opencode run`.
- Page IA : proposition, discussions gardées par film, plugin vérifié puis montré, modèle par assistant (calcul testé et captures, pas les gestes).
- Bruitages : 24 fabriqués par Studio, et 320 en ligne (CC0) dont l'empreinte est vérifiée.
- Scènes gardées dans Médias, posées plusieurs fois et liées entre elles ; scènes toutes prêtes.
- Plugins : boucle sans fin, mémoire, fichier abîmé ou remplacé. Le plugin est coupé, le film ne change pas.

## Écrit, mais pas encore essayé avec l'interface
- IA : opencode limité à ses modèles gratuits (testé sans compte réel) ; saisie au centre sur un film vide.
- Bloc « IA » et tuiles de plugins de l'accueil, onglet « Plugins » toujours là (captures, pas les gestes).
- Motion : caméra et distance des calques, ombre, halo, flou, dégradé, contour, coins ronds, vitesse d'un effet (dessin et boutons testés, pas tous les gestes).
- Accueil : modèles (Intro, Réel vertical, Anniversaire), « Plugins à essayer », « Voir tous mes films ».
- Sons en ligne préparés d'avance : jamais essayés avec le réseau dans Studio.
- Catalogue de plugins en ligne : jamais essayé avec le vrai site (la liste n'est publiée qu'une fois la branche dans `travail`).
- Glisser des fichiers depuis un dossier.
- Glisser un titre, une scène, un filtre ou une transition dans la timeline (calcul testé, pas le geste).
- Redimensionner et tourner un élément dans l'image du montage (calcul testé, pas le geste).
- Sélection multiple, copier et coller, zoom sous la souris (calcul testé, pas tous les gestes).
- Appui de 3 secondes pour supprimer un film ou une scène, avec un vrai doigt qui hésite.
- Importer une musique ou un bruitage, export en 720p, arrêt d'un export.
- Curseurs de réglage, pistes masquées.
- Points d'ancrage entre calques et dans la timeline, losanges de couleur tirés, couleur libre (calcul testé, pas le geste).
- Poignées pour étirer et tourner, courbe tirée à la souris (calcul testé, pas le geste).
- Photo ajoutée avec le bouton, changement de nom, double-clic sur une scène.
- Fenêtre « Régler l'écoute », et les sous-titres lancés avec le bouton.

## Pas encore dans l'app
- Vidéo dans un calque, détourage automatique d'une photo.
- Sélection en traçant un rectangle.
- Effets et animations écrits par un plugin.

## Limites connues
- Le son n'a pas pu être écouté : les PC de GitHub n'ont pas de haut-parleurs.
- Windows affiche un avertissement au premier lancement : le programme n'est pas signé par un éditeur connu.
- Une vidéo d'origine déplacée ne se lit plus tant qu'on n'a pas cliqué sur « Retrouver ».
- Les films de cette version ne s'ouvrent pas dans une version plus ancienne.
- Dans les anciens films, « Rebondit », les glissements et les sorties bougent un peu autrement.
- Un fondu enchaîné raccourcit le film. Dans les anciens films, une vidéo verticale est cadrée comme une 16:9.
- Sur un petit écran, il faut faire défiler la fiche de Motion.
- Un gros import pendant qu'un plugin travaille peut faire couper ce plugin à tort.
- Studio se met à jour tout seul sous Windows seulement.
- OpenAI retire son modèle `whisper-1` le 26 février 2027 : Groq est proposé d'abord.
- Juste après un import, la lecture saccade sur un petit PC le temps de préparer la copie légère de la vidéo.
- Les copies légères inutilisées depuis 30 jours sont effacées au lancement ; la corbeille ne l'est jamais.

## À essayer sur un vrai PC
1. Décompresser le zip, lancer Studio, suivre `NOTICE.txt`.
2. Écouter le son pendant la lecture et dans le MP4.
3. Importer une vraie vidéo de téléphone, longue si possible.
4. Essayer « Sous-titres automatiques » sur une vidéo en français.
5. En cas de souci : « Aide », « Créer un diagnostic ».
