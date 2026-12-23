//! Planches d'essai pour les captures : chaque effet à plusieurs instants, dans une seule image.

use crate::etat::{Etat, Page};
use projet::{Action, Calque, Effet, Format, Forme, Images, Moment, Passage, Projet, StyleTitre};
use rendu::Moteur;

const CASE: (u32, u32) = (192, 108);
const COLONNES: usize = 10;

fn film(forme: Forme, regler: impl FnOnce(&mut Calque)) -> Projet {
    let mut p = Projet::nouveau(Format::Paysage);
    p.appliquer(Action::AjouterCalque { debut: 0, forme, scene: None, media: None }).expect("toujours possible");
    let mut calque = p.calques[0].clone();
    (calque.duree, calque.taille.base) = (90, if forme == Forme::Texte { 0.24 } else { calque.taille.base });
    regler(&mut calque);
    p.appliquer(Action::ModifierCalque { calque }).expect("des réglages permis");
    p
}

/// Montre dix images par rangée, à la place de l'image du film.
fn montrer(s: &mut Etat, rangees: &[(Projet, [Images; COLONNES])]) {
    montrer_en(s, CASE, rangees.len().max(10), rangees);
}

fn montrer_en(s: &mut Etat, (l, h): (u32, u32), n: usize, rangees: &[(Projet, [Images; COLONNES])]) {
    let (large, haut) = (l as usize * COLONNES, h as usize * n);
    let mut planche = [70, 74, 84, 255].repeat(large * haut);
    let mut moteur = Moteur::nouveau(l as u16, h as u16);
    for (j, (p, instants)) in rangees.iter().enumerate() {
        for (i, t) in instants.iter().enumerate() {
            let mut case = [32, 35, 42, 255].repeat((l * h) as usize);
            moteur.dessiner(p, *t, &mut case);
            for (y, ligne) in case.chunks_exact(l as usize * 4).enumerate().skip(1) {
                let place = ((j * h as usize + y) * large + i * l as usize + 1) * 4;
                planche[place..place + ligne.len() - 4].copy_from_slice(&ligne[4..]);
            }
        }
    }
    // Un film vide cacherait la planche.
    s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Fond, scene: None, media: None });
    (s.page, s.scene) = (Page::Motion, s.projet().scenes.first().map(|x| x.id));
    s.image.set(large as u32, haut as u32, planche);
    s.figer();
}

/// À gauche l'arrivée, à droite le départ, jusqu'à la dernière image.
fn passages(s: &mut Etat, effets: &[Effet], titre: bool) {
    let instants = [0, 3, 6, 10, 20, 78, 81, 84, 87, 89];
    let rangees: Vec<_> = effets.iter().map(|&effet| {
        let (entree, sortie) = (Some(Passage { effet, duree: 18 }), Some(Passage { effet, duree: 12 }));
        let p = if titre {
            let mut p = Projet::nouveau(Format::Paysage);
            p.appliquer(Action::AjouterTitre { debut: 0, texte: "Les 250 films".into(), style: StyleTitre::Bandeau }).expect("toujours possible");
            let titre = projet::Titre { entree, sortie, taille: 0.18, position: (0.5, 0.6), ..p.titres[0].clone() };
            p.appliquer(Action::ModifierTitre { titre }).expect("des réglages permis");
            p
        } else {
            film(if effet.decoupe() { Forme::Texte } else { Forme::Carre }, |c| {
                (c.entree, c.sortie, c.texte) = (entree, sortie, "Vite 250".into());
            })
        };
        (p, instants)
    }).collect();
    montrer(s, &rangees);
}

pub fn effets_1(s: &mut Etat) {
    passages(s, &Effet::PASSAGES[..10], false);
}

pub fn effets_2(s: &mut Etat) {
    passages(s, &Effet::PASSAGES[10..17], false);
}

pub fn effets_texte(s: &mut Etat) {
    passages(s, &Effet::PASSAGES[17..], false);
}

pub fn effets_titres(s: &mut Etat) {
    use Effet::*;
    passages(s, &[Fondu, Gauche, Rebondit, Monte, Pivote, Devoile, Lettres, Curseur, Eparpille, Compteur], true);
}

pub fn continus(s: &mut Etat) {
    let rangees: Vec<_> = Moment::Continu.effets().iter().map(|&e| {
        let p = film(if e.decoupe() { Forme::Texte } else { Forme::Carre }, |c| (c.continu, c.texte) = (Some(e), "Une vague".into()));
        (p, [0, 3, 6, 9, 12, 15, 18, 22, 26, 45])
    }).collect();
    montrer(s, &rangees);
}

/// Chaque forme : normale, étirée, penchée, puis avec un bord fin et un bord épais.
pub fn formes(s: &mut Etat) {
    use Forme::*;
    let formes = [Rond, Triangle, Etoile, Fleche, Trait, Anneau, Cadre, Coeur, Bulle, Hexagone];
    let rangees: Vec<_> = (0..5).map(|j| {
        // Les dix formes l'une après l'autre, trois images chacune.
        let mut p = Projet::nouveau(Format::Paysage);
        for (forme, debut) in formes.into_iter().zip((0..).step_by(3)) {
            p.appliquer(Action::AjouterCalque { debut, forme, scene: None, media: None }).expect("toujours possible");
            let mut c = p.calques.last().expect("ajouté juste avant").clone();
            (c.duree, c.taille.base) = (3, 0.6);
            match j {
                1 => c.largeur.base = 2.0,
                2 => c.rotation.base = 30.0,
                3 => c.epaisseur = 0.02,
                4 => c.epaisseur = 0.3,
                _ => {}
            }
            p.appliquer(Action::ModifierCalque { calque: c }).expect("des réglages permis");
        }
        (p, std::array::from_fn(|i| i as Images * 3))
    }).collect();
    montrer(s, &rangees);
}

/// Chaque autocollant, de son arrivée à son repos.
pub fn autocollants(s: &mut Etat) {
    let rangees: Vec<_> = Forme::AUTOCOLLANTS.into_iter().map(|forme| {
        (film(forme, |c| c.taille.base = 0.8), std::array::from_fn(|i| 30 + i as Images * 4))
    }).collect();
    montrer(s, &rangees);
}

/// Les scènes toutes prêtes, du début à la fin.
fn pretes(s: &mut Etat, format: Format, scenes: &[projet::ScenePrete], case: (u32, u32)) {
    let rangees: Vec<_> = scenes.iter().map(|x| {
        let mut p = Projet::nouveau(format);
        let id = p.appliquer(x.creer(format)).expect("vérifié par un essai").expect("une scène");
        p.appliquer(Action::PoserScene { id, debut: 0 }).expect("vérifié par un essai");
        let fin = p.duree() - 1;
        (p, std::array::from_fn(|i| if i == 9 { fin - 4 } else { fin * i as Images / 9 }))
    }).collect();
    montrer_en(s, case, rangees.len(), &rangees);
}

pub fn pretes_large(s: &mut Etat) {
    pretes(s, Format::Paysage, &crate::scenes::PRETES, (240, 135));
}

pub fn pretes_haut(s: &mut Etat) {
    pretes(s, Format::Portrait, &crate::scenes::PRETES[..4], (180, 320));
}

pub fn pretes_haut_2(s: &mut Etat) {
    pretes(s, Format::Portrait, &crate::scenes::PRETES[4..], (180, 320));
}
