//! Temps pour dessiner une image de 960 x 540, et des images à regarder.
//!
//! `cargo run --release -p rendu --example mesure -- dossier`

use projet::{Action, Calque, Format, Forme, Images, Projet, Propriete};
use rendu::Moteur;
use std::time::Instant;

const TAILLE: (u16, u16) = (960, 540);

fn image(m: &mut Moteur, p: &Projet, n: Images, (l, h): (u16, u16)) -> Vec<u8> {
    let mut i = [0, 0, 0, 255].repeat(usize::from(l) * usize::from(h));
    m.dessiner(p, n, &mut i);
    i
}

/// Milieu et 95 % des images, en millisecondes.
fn mesurer(nom: &str, p: &Projet) {
    let mut m = Moteur::nouveau(TAILLE.0, TAILLE.1);
    let mut fond = [0, 0, 0, 255].repeat(usize::from(TAILLE.0) * usize::from(TAILLE.1));
    m.dessiner(p, 0, &mut fond);
    let mut temps: Vec<f64> = (0..p.duree()).map(|n| {
        let debut = Instant::now();
        m.dessiner(p, n, &mut fond);
        debut.elapsed().as_secs_f64() * 1e3
    }).collect();
    temps.sort_by(f64::total_cmp);
    let a = |c: f64| temps[(temps.len() as f64 * c) as usize];
    println!("{nom:<28} {:6.1} ms  p95 {:6.1} ms", a(0.5), a(0.95));
}

/// Un fond, trois formes et deux textes, qui bougent sans arrêt.
fn film(regler: impl Fn(&mut Calque), camera: impl Fn(&mut Calque)) -> Projet {
    let mut p = Projet::nouveau(Format::Paysage);
    for (i, forme) in [Forme::Fond, Forme::Rond, Forme::Carre, Forme::Etoile, Forme::Texte, Forme::Texte, Forme::Camera].into_iter().enumerate() {
        p.appliquer(Action::AjouterCalque { debut: 0, forme, scene: None, media: None }).unwrap();
        let mut c = p.calques[i].clone();
        c.profondeur.base = 1.5 - i as f64 * 0.35;
        if forme == Forme::Camera {
            c.profondeur.base = 0.0;
            camera(&mut c);
        } else if forme != Forme::Fond {
            c.y.base = 0.2 + 0.12 * i as f64;
            for (t, x) in [(0, 0.1), (25, 0.9), (50, 0.1), (75, 0.9), (100, 0.1), (125, 0.9), (149, 0.1)] {
                c.poser_cle(Propriete::X, t, if i % 2 == 0 { x } else { 1.0 - x });
            }
            regler(&mut c);
        }
        p.appliquer(Action::ModifierCalque { calque: c }).unwrap();
    }
    p
}

fn main() {
    let rien = |_: &mut Calque| {};
    mesurer("sans effet", &film(rien, rien));
    mesurer("ombre", &film(|c| c.ombre = 0.6, rien));
    mesurer("halo", &film(|c| c.halo = 0.6, rien));
    mesurer("degrade et coins", &film(|c| (c.degrade, c.arrondi) = (Some([20, 20, 60]), 0.3), rien));
    mesurer("flou de distance", &film(rien, |c| c.flou = 1.0));
    mesurer("flou de mouvement", &film(rien, |c| c.flou_mouvement = 0.5));
    mesurer("grain", &film(|c| c.grain = 0.4, rien));
    mesurer("tout ensemble", &film(|c| {
        (c.ombre, c.halo, c.degrade, c.arrondi) = (0.6, 0.4, Some([20, 20, 60]), 0.3);
    }, |c| {
        (c.flou, c.flou_mouvement, c.grain) = (0.6, 0.5, 0.3);
        c.poser_cle(Propriete::Taille, 0, 1.0);
        c.poser_cle(Propriete::Taille, 149, 1.3);
    }));
    let dossier = std::env::args().nth(1);
    for (rang, s) in projet::pretes().into_iter().enumerate() {
        for (format, taille) in [(Format::Paysage, TAILLE), (Format::Portrait, (TAILLE.1, TAILLE.0))] {
            let mut p = Projet::nouveau(format);
            let id = p.appliquer(s.creer(format)).unwrap().unwrap();
            p.appliquer(Action::PoserScene { id, debut: 0 }).unwrap();
            if format == Format::Paysage {
                mesurer(&s.nom, &p);
            }
            let Some(dossier) = &dossier else { continue };
            // Une entrée, image par image, puis la scène en place.
            let instants: &[Images] = if format == Format::Paysage { &[8, 9, 10, 11, 20, 45, 80] } else { &[80] };
            let mut m = Moteur::nouveau(taille.0, taille.1);
            for n in instants {
                let i = image(&mut m, &p, *n, taille);
                let entete = format!("P6\n{} {}\n255\n", taille.0, taille.1);
                std::fs::write(format!("{dossier}/{rang}-{format:?}-{n:03}.ppm"), [entete.as_bytes(), &i.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>()].concat()).unwrap();
            }
        }
    }
}
