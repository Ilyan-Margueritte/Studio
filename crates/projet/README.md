# projet

Le film : données, fichier JSON versionné, actions, annuler et refaire.

Toute modification passe par `Action` et `Projet::appliquer` (ou `Historique`, qui sait annuler). Une action refusée ne change rien et rend une phrase à montrer.

```rust
let mut h = Historique::nouveau(Projet::nouveau(Format::Paysage));
h.appliquer(Action::AjouterTitre { debut: 0, texte: "Bonjour".into(), style: StyleTitre::Simple })?;
h.annuler();
```

Les temps sont en images (30 par seconde). Les clips se suivent sans trou. Une `Scene` groupe des calques : sa durée vient d'eux.

Une scène `rangee` attend dans Médias, hors du film. Chaque copie posée est une vraie scène avec ses calques ; celles qui portent le même `lien` restent pareilles : `accorder` recopie la scène modifiée sur les autres après chaque action. `DetacherScene` la sort du groupe. Un ancien film n'a ni l'un ni l'autre et s'ouvre à l'identique.
`pretes.json` contient les scènes toutes prêtes.
