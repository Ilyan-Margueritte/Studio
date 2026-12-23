---
name: monter-un-film
description: Monter une vidéo dans Studio avec studio-cli. À utiliser quand on demande un premier jet, des coupes, des sous-titres, un titre ou une animation dans un film Studio.
---

# Monter un film dans Studio

`studio-cli` est à côté du programme Studio. Lancé seul, il donne la liste des commandes.
La personne peut garder le film ouvert : Studio fait tes changements sous ses yeux, et « Annuler » enlève chacun de tes appels.

## Règles
- **30 images = 1 seconde**, partout.
- Ne modifie jamais le fichier `.json` à la main : passe par `studio-cli faire`.
- Lis le film avant chaque série de changements : la personne travaille peut-être dessus.
- Un appel à `faire` réussit en entier ou ne change rien. Il écrit le numéro de chaque élément créé.
- Ne supprime que ce qui est demandé. Annonce les coupes importantes avant de les faire.
- `parole installer` télécharge 190 Mo : demande d'abord. Ne demande jamais une clé API dans la discussion : elle se tape dans Studio, onglet Titres, « Régler l'écoute ».

## 1. Comprendre
```
studio-cli films
studio-cli lire "Film 1"
studio-cli ecouter video.mp4
studio-cli voir "Film 1" images 0 150 300
```
`ecouter` donne chaque phrase avec `debut` et `fin`, comptés dans le fichier d'origine. `voir` écrit des images PNG du film : regarde-les.
Dans le film, un clip montre son fichier à partir de `depuis`, pendant `duree`. Les clips se suivent sans trou. Quand un clip bouge, raccourcit ou disparaît, les titres, les sons et les scènes suivent leur clip tout seuls (`tout_suit` dans `lire` ; `{"action":"suivre","oui":false}` l'arrête) ; les musiques restent en place. Relisez le film avant de les déplacer.
Moment dans le film = début du clip + moment dans le fichier − `depuis`.

## 2. Couper
```
studio-cli faire "Film 1" '{"action":"couper","image":90}'
studio-cli faire "Film 1" '{"action":"supprimer","id":2}'
```
`couper` donne le numéro du morceau de droite. Supprimer un clip rapproche les suivants : pars de la fin du film, ou relis-le entre deux coupes.
Garde 5 à 8 images autour des phrases, sinon le début des mots est mangé.
Autres actions : `{"action":"inserer","media":1,"image":90}` (pose une vidéo ou une photo déjà importée à ce moment ; au milieu d'un clip, il est coupé en deux), `{"action":"rogner","id":2,"depuis":30,"duree":90}`, `{"action":"deplacer_clip","id":2,"rang":0}`, `{"action":"volume","id":2,"volume":0.5}`, `{"action":"fondre","id":2,"debut":15,"fin":30}` (vient du noir et y retourne ; pour une musique, du silence), `{"action":"enchainer","id":2,"duree":30}` (fondu enchaîné entre ce clip et celui d'avant ; ils se chevauchent, le film raccourcit d'autant ; 0 l'enlève), `{"action":"changer_transition","id":2,"transition":"volet"}` (`fondu`, `glisse`, `monte`, `volet`, `rond`, `zoom`, `noir`, `blanc` ; pose une seconde de mélange s'il n'y en a pas), `{"action":"filtrer","id":2,"style":"chaud","force":0.7}` (couleurs du clip : `chaud`, `froid`, `noir_et_blanc`, `ancien`, `vif`, `doux`, `contraste`, `nuit` ; sans `style`, l'enlève), `{"action":"vitesse","id":2,"vitesse":2.0}` (de 0.25 à 4 ; montre la même partie du fichier, donc la durée du clip change ; `duree` reste en images du film, `depuis` en images du fichier), `{"action":"cadrer_clip","id":2,"x":0.5,"y":0.2}` (la partie gardée d'une image plus grande que le cadre), `{"action":"zoomer_lentement","id":2,"debut":1.0,"fin":1.15}` (l'image avance doucement, idéal sur une photo ; l'inverse recule), `{"action":"dupliquer","id":2}`, `{"action":"coller","image":90,"morceaux":{"debut":0,"titres":[{...}]}}` (des éléments pris tels quels dans `lire` : `clips`, `titres`, `musiques`, `scenes`, `calques` ; ils reçoivent de nouveaux numéros, et `debut` est le moment qui tombera sur `image`). Avec `id`, `couper` coupe une musique.

## 3. Habiller
```
studio-cli sous-titres "Film 1"
studio-cli faire "Film 1" '{"action":"ajouter_titre","debut":0,"texte":"Mon titre","style":"grand"}'
studio-cli faire "Film 1" '{"action":"ajouter_calque","debut":0,"forme":"rond"}'
studio-cli faire "Film 1" '{"action":"animer_calque","id":5,"moment":"entree","effet":"rebondit"}'
studio-cli faire "Film 1" '{"action":"regler_calque","id":5,"propriete":"x","valeur":0.2,"image":30}'
```
- Sous-titres en dernier, après les coupes. Relancer la commande en ajoute d'autres : supprime d'abord les anciens.
- Styles : `simple`, `bandeau`, `grand`, `sous_titre`. Formes, effets et photos : voir `animer-un-film`.
- Un calque va dans une scène, qui prend un numéro elle aussi. `{"action":"deplacer","id":6,"debut":90}` déplace toute la scène.
- Montrer ou souligner quelque chose sur la vidéo : `{"action":"ajouter_element","debut":30,"calque":{"forme":"fleche","duree":60,"x":0.3,"y":0.4,"taille":0.2,"rotation":20}}`. Une seule forme, ou un autocollant qui bouge tout seul : `sourire`, `feu`, `eclair`, `soleil`, `couronne`, `cloche`, `coche`, `croix`, `etincelles`. Il s'écrit comme un calque de `creer_scene`, finit avec la vidéo et n'encombre pas Médias. Rend le numéro à donner à `deplacer`, `etirer_scene` ou `supprimer`.
- Propriétés : `x`, `y`, `taille`, `largeur`, `rotation`, `opacite`. Le centre de l'image est à x 0.5, y 0.5.
- Avec `image`, `regler_calque` pose un losange à ce moment du film. Deux losanges différents font un mouvement.
- Texte ou couleur d'un calque : prends-le dans `lire`, change-le, renvoie-le entier avec `{"action":"modifier_calque","calque":{...}}`.
- Couleur qui change dans le temps : ajoute au calque `"couleurs":[{"t":0,"couleur":[31,175,63]},{"t":30,"couleur":[242,84,45]}]`. `t` compte des images depuis le début du calque, dans l'ordre. Quand `couleurs` n'est pas vide, `couleur` ne sert plus.

### Bruitages
```
studio-cli bruitages
studio-cli bruitage "Film 1" souffle-court 30
studio-cli bruitage "Film 1" pop 60 hauteur=1.2 variante=1
studio-cli sons-en-ligne cloche
```
- `bruitages` donne la clé, la durée en images et l'usage de chacun. Studio les fabrique sans internet.
- Un souffle quand un élément glisse, un pop quand il rebondit, un impact sous un titre fort. Peu de sons, bien placés.
- Réglages : `hauteur` et `duree` de 0.5 à 2, `force` de 0.5 à 1.5, `variante` 0, 1, 2…
- `sons-en-ligne` cherche dans 320 sons libres (CC0) sans rien envoyer. `studio-cli son-en-ligne "Film 1" "<nom exact>" 30` télécharge ce son et le pose.

## 4. Vérifier, puis exporter
Un fichier déplacé par la personne ne se lit plus : `studio-cli retrouver "Film 1" 1 "nouveau dossier/video.mp4"` (1 est son `id` dans `medias`) le remplace, avec les autres fichiers manquants du même dossier. `{"action":"retirer_media","id":1}` oublie un fichier qui ne sert plus.
Regarde avec `voir` le début, le milieu, la fin et chaque endroit modifié : texte lisible, rien de coupé au bord, deux textes jamais l'un sur l'autre. Corrige, puis regarde encore.
```
studio-cli exporter "Film 1" resultat.mp4
```
Si `exporter` écrit `illisible : …`, l'image ou le son de ce fichier manque dans la vidéo : dis-le.
Dis ce que tu as coupé et ce que tu n'as pas pu vérifier. Tu ne peux pas entendre le résultat : demande de l'écouter.

Sous Windows, dans PowerShell 5, les guillemets du JSON se perdent : écris `\"` à la place de chaque `"`, à l'intérieur des apostrophes.
