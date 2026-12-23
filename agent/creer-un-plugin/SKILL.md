---
name: creer-un-plugin
description: Écrire un plugin pour Studio, scènes toutes prêtes, palettes, couleurs de l'interface, boutons et panneaux avec un petit script. À utiliser quand la personne veut ajouter quelque chose à Studio.
---

# Créer un plugin pour Studio

Un plugin est un seul fichier `mon-plugin.studioplugin`, écrit en JSON. La personne l'installe elle-même dans Studio : Aide, « Plugins », « Installer un plugin ». Tu ne peux ni l'installer ni l'activer à sa place.

Essaie-le d'abord. Cette commande le relit, appelle chaque bouton et chaque panneau sur une copie du film, et n'installe rien :
```
studio-cli plugin verifier mon-plugin.studioplugin
studio-cli plugin verifier mon-plugin.studioplugin "Film 1"
```

## Comprendre la demande
La personne dit rarement tout. Ne lui renvoie pas de questions : devine l'usage, fais simple et complet, puis dis en une phrase ce qu'elle peut régler. Demande une précision seulement si deux lectures donnent deux plugins sans rapport.

| Elle dit | Fais |
|---|---|
| « un truc pour les anniversaires » | un panneau : prénom, âge, style. Le bouton crée la scène animée. Ajoute 2 scènes toutes prêtes et une palette de fête |
| « des trucs pour mes vidéos de foot » | un panneau : équipes et score, qui crée le bandeau ; une scène « But ! » |
| « un bouton pour zoomer » | un bouton du montage, qui agit sur le clip choisi, sinon sur celui du curseur |
| « une animation qui fait des vagues » | un bouton dans Motion, qui pose des losanges dans le calque choisi |
| « des couleurs d'automne » | 3 palettes, sans script |

Un bon plugin :
- marche dès le premier clic, avec des valeurs de départ qui donnent déjà un beau résultat ;
- a 5 réglages au plus, nommés comme la personne parle, et un seul bouton `fort` ;
- fait une scène finie : un fond, une forme qui porte le mouvement, un texte principal, des entrées décalées de 4 à 8 images, une sortie. Suis les règles de `animer-un-film` ;
- pose la scène au curseur, avec `debut: film.curseur`, pour qu'on la voie tout de suite ;
- vérifie ce qu'il cherche, et dit quoi faire s'il manque quelque chose ;
- accepte un champ vide ou un texte long : coupe-le, ou baisse `taille` selon `texte.len()`.

## Le fichier
```json
{
  "studio": 1,
  "id": "mon-plugin",
  "nom": "Mon plugin",
  "version": "1.0",
  "auteur": "Prénom",
  "description": "Une phrase claire : c'est ce que la personne lit avant d'accepter.",
  "scenes": [{ "nom": "Bonjour", "calques": [
    { "forme": "fond", "duree": 90, "couleur": [23, 24, 28] },
    { "forme": "texte", "texte": "Bonjour", "debut": 8, "duree": 82, "taille": 0.2, "entree": { "effet": "monte", "duree": 16 } }
  ] }],
  "palettes": [{ "nom": "Mer", "couleurs": [[12, 44, 72], [40, 140, 170], [240, 236, 220]] }],
  "boutons": [{ "id": "fond", "nom": "Ajouter un fond", "ou": ["motion"] }],
  "script": [
    "fn clic(id, film, valeurs) {",
    "    #{ dire: \"un fond est ajouté.\", actions: [#{ action: \"ajouter_calque\", debut: 0, forme: \"fond\" }] }",
    "}"
  ]
}
```
`studio`, `id`, `nom` et `description` suffisent ; tout le reste est facultatif. `id` : petites lettres, chiffres et tirets. Une clé inconnue est refusée.

- `scenes` : les calques s'écrivent comme dans `creer_scene` (voir `animer-un-film`). Ils apparaissent dans « Scènes toutes prêtes ». `"ancre": 0.82` garde un bas d'écran en bas dans un film vertical.
- `palettes` : 10 au plus, de 1 à 12 couleurs, sous les couleurs de Studio.
- `theme` : les couleurs de l'interface. Il faut toutes les clés : `nom`, `sombre`, `fond`, `panneau`, `champ`, `bouton`, `piste`, `ligne`, `encre`, `attenue`, `choix`, `sur_choix`. Un texte trop peu lisible est refusé.
- `boutons` : 12 au plus. `ou` : `montage` (onglet « Plugins »), `motion` (sous les calques), ou les deux.
- `"panneau": true` : le script décrit un panneau dans l'onglet « Plugins » du montage.
- `evenements` : `film_ouvert`, `import_fini`. Le plugin agit alors sans clic, et la personne en est prévenue avant d'accepter : évite si un bouton suffit.

## Le script
Le langage est Rhai, proche de JavaScript et de Rust. Le script est une liste de lignes, ou un seul texte.

| Fonction | Quand | Rend |
|---|---|---|
| `clic(id, film, valeurs)` | un bouton est cliqué | `()`, une liste d'actions, ou `#{ dire: "…", actions: […] }` |
| `panneau(film, valeurs)` | l'onglet s'ouvre, le film ou un réglage change | la liste des morceaux |
| `evenement(nom, film)` | l'événement arrive | comme `clic` |

`film` contient `format`, `duree`, `curseur`, `choisi` (un numéro ou `()`), `medias`, `clips`, `titres`, `musiques`, `scenes`, `calques`. Jamais un nom de fichier. Les listes vides sont là ; dans un élément, ce qui est vide manque : écris `calque.x.cles ?? []`.
Les actions sont celles de `monter-un-film` et `animer-un-film`, 200 au plus, toutes ou aucune. `-1` désigne ce que la première action a créé. Aucune ne touche aux fichiers. « Annuler » défait tout d'un coup.
`valeurs` contient les réglages du panneau : `valeurs.secondes` est un nombre à virgule, écris `valeurs.secondes.to_int()` s'il faut un entier.

Les morceaux d'un panneau, 30 au plus, dessinés par Studio :
```json
[
  { "genre": "titre", "texte": "…" },
  { "genre": "texte", "texte": "…" },
  { "genre": "champ", "id": "nom", "nom": "Votre nom", "valeur": "" },
  { "genre": "curseur", "id": "secondes", "nom": "Durée en secondes", "min": 1, "max": 10, "valeur": 4 },
  { "genre": "choix", "id": "style", "nom": "Style", "options": ["Sombre", "Clair"], "valeur": "Sombre" },
  { "genre": "case", "id": "ombre", "nom": "Avec un fond", "valeur": true },
  { "genre": "bouton", "id": "creer", "nom": "Créer", "fort": true }
]
```
Dans le script, un objet s'écrit `#{ genre: "titre", texte: "…" }`. `valeur` est la valeur de départ : Studio garde ensuite celle de la personne.

## Un effet d'animation
Calcule le trajet et pose des losanges dans le calque choisi, avec `modifier_calque` et `"y": { "base": 0.5, "cles": […] }`. Le calcul se fait une fois : le film reste rapide, et marche encore sans le plugin.
Exemple complet : `crates/plugins/exemples/trajets.studioplugin`.

## Ce qui coupe un plugin
Une erreur dans le script, plus de 2 secondes ou trop de mémoire : Studio le coupe et le dit. Une action impossible sur ce film ne le coupe pas, mais rien n'est changé. Vérifie donc que ce que tu cherches existe, et réponds `#{ dire: "choisissez d'abord un calque." }` sinon.
Pas de `import`, `eval`, `sleep`, ni d'heure. Écris les phrases en français, et vouvoie la personne.
