//! Un film inventé, sans fichiers, pour les captures d'écran de l'interface.

use crate::etat::{Etat, Fenetre, Fichier, Onglet};
use crate::theme::Theme;
use projet::{Action, Format, Genre, StyleTitre};
use rune::Pixels;

pub const SCENES: &[(&str, fn(&mut Etat))] = &[
    ("montage", montage),
    ("titre", |s| {
        montage(s);
        s.choisir(s.projet().titres.first().map(|t| t.id));
        s.avance = true;
    }),
    ("clair", |s| {
        montage(s);
        s.theme = Theme::nouveau(false);
        s.onglet = Onglet::Titres;
    }),
    ("sons", |s| {
        montage(s);
        s.onglet = Onglet::Sons;
        s.choisir(s.projet().musiques.first().map(|m| m.id));
        s.dire("holiday n'a pas pu être importé. Essayez avec un autre fichier (MP4, PNG, MP3…).");
    }),
    ("exporter", |s| {
        montage(s);
        s.fenetre = Some(Fenetre::Exporter);
    }),
    ("aide", |s| {
        montage(s);
        s.fenetre = Some(Fenetre::Aide);
    }),
];

fn montage(s: &mut Etat) {
    let noms = [("Plage du matin.mp4", Genre::Video, 420, [70, 130, 180]), ("Marché.mp4", Genre::Video, 300, [190, 110, 60]), ("Photo de groupe.jpg", Genre::Image, 0, [90, 140, 90])];
    for (i, (nom, genre, duree, c)) in noms.into_iter().enumerate() {
        s.agir(Action::Importer { chemin: nom.into(), genre, duree, a_du_son: genre == Genre::Video, bruitage: None });
        let v = (0..8).map(|k| Pixels::from_rgba(96, 54, paysage(96, 54, c, i * 9 + k * 3))).collect();
        s.fichiers.insert(nom.into(), Fichier { vignettes: v, copie: true, ..Default::default() });
    }
    for (nom, duree, bruitage) in [("Musique douce.mp3", 760, None), ("Vagues.wav", 150, Some(60))] {
        s.agir(Action::Importer { chemin: nom.into(), genre: Genre::Son, duree, a_du_son: true, bruitage });
        let volumes = (0..260).map(|i| 0.35 + 0.3 * (i as f32 * 0.7).sin() * (i as f32 * 0.13).cos()).collect();
        s.fichiers.insert(nom.into(), Fichier { volumes, ..Default::default() });
    }
    s.agir(Action::AjouterTitre { debut: 40, texte: "Un été à la mer".into(), style: StyleTitre::Grand });
    s.agir(Action::AjouterTitre { debut: 330, texte: "Le marché".into(), style: StyleTitre::Bandeau });
    s.position = 90;
    s.voir_tout();
    s.choisir(s.projet().clips.first().map(|c| c.id));
    let (l, h) = Format::Paysage.taille_apercu();
    let mut image = paysage(l, h, noms[0].3, 4);
    rendu::Moteur::nouveau(l as u16, h as u16).dessiner(s.projet(), 90, &mut image);
    s.image.set(l, h, image);
    s.figer();
}

/// Ciel, soleil et sol.
fn paysage(l: u32, h: u32, [r, v, b]: [u8; 3], decalage: usize) -> Vec<u8> {
    let (cx, cy, ray) = (l as f32 * (0.2 + decalage as f32 * 0.02), h as f32 * 0.3, h as f32 * 0.12);
    (0..l * h)
        .flat_map(|i| {
            let (x, y) = ((i % l) as f32, (i / l) as f32);
            let part = y / h as f32;
            if (x - cx).hypot(y - cy) < ray {
                [250, 220, 120, 255]
            } else if part > 0.68 + 0.05 * (x / l as f32 * 9.0 + decalage as f32).sin() {
                [r / 2, v / 2, b / 2, 255]
            } else {
                let plus = (part * 70.0) as u8;
                [r.saturating_add(plus), v.saturating_add(plus), b.saturating_add(plus), 255]
            }
        })
        .collect()
}
