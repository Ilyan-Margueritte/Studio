# parole

Écrit ce qui est dit dans une vidéo, avec le moment de chaque phrase. Module facultatif : sans lui, le reste marche pareil.

Deux façons, au choix :
- **sur le PC** : `outils/whisper/whisper-cli` (whisper.cpp, MIT) et un modèle de 190 Mo téléchargé une fois, à la demande. Rien ne sort du PC ;
- **en ligne** : tout service compatible avec l'API de transcription d'OpenAI. Le son est envoyé à ce service. La clé reste dans `parole.json`, lisible par son seul propriétaire, et n'apparaît ni dans la commande lancée, ni dans le journal, ni dans le diagnostic.

`ecouter` rend des phrases en images depuis le début du fichier. `sous_titres` les place dans un film déjà coupé.
