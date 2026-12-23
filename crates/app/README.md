# app

L'interface, avec Rune.

`etat.rs` : ce que font les boutons. `fichiers.rs` : imports, fichiers manquants. `vue.rs` et `timeline.rs` : ce qu'on voit. `travaux.rs` : tout ce qui prend du temps. `lecture.rs` : lecture en direct. `motion/` : la page Motion. `accueil.rs` : la liste des films. `dossier.rs` : films, journal, diagnostic. L'aspect suit `DESIGN.md`.

```
studio --snap montage.png --scene montage --size 1366x768   # capture, sans fenêtre
studio --essai 20 --rapport mesures.json a.mp4 b.mp4        # mesures de lecture
```

`STUDIO_DONNEES` remplace le dossier des films pendant les essais.
