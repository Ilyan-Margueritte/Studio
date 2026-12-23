//! Déplacer l'image d'un clip dans son cadre, à la souris ou par réglages, et le zoom lent.

use crate::etat::{Etat, Page};
use crate::icones as ic;
use crate::theme::{Curseur, Unite, bouton, mot};
use crate::vue::bloc;
use projet::{Action, Clip, Id};
use rune::{Cursor, Drag, El, Phase, Tx, col, el, row};

/// Agrandissement au plus près : assez pour se voir, trop peu pour flouter.
const PRES: f32 = 1.15;

impl Etat {
    /// Le clip choisi, s'il se voit en ce moment dans la page Montage.
    pub fn clip_a_cadrer(&self) -> Option<&Clip> {
        let id = self.choix.filter(|_| self.page == Page::Montage && self.aussi.is_empty())?;
        self.projet().places_a(self.position).map(|p| p.clip).find(|c| c.id == id)
    }

    fn place_libre(&self, c: &Clip) -> (f32, f32) {
        let p = self.projet();
        let (l, h) = p.format.taille_apercu();
        c.place_libre(p.media(c.media).map_or(0.0, |m| m.proportion), f64::from(l) / f64::from(h))
    }

    /// Tire l'image de (dx, dy) points, dans une zone de (l, h) points.
    pub fn tirer_l_image(&mut self, phase: Phase, (dx, dy): (f32, f32), (l, h): (f32, f32), annule: bool) {
        if phase == Phase::Down {
            self.cadrage = self.clip_a_cadrer().map(|c| (c.id, c.cadre));
            return;
        }
        let Some((id, (x, y))) = self.cadrage else { return };
        // Un clic qui tremble ne déplace rien.
        let bouge = dx.hypot(dy) > 4.0;
        let Some(libre) = self.projet().clips.iter().find(|c| c.id == id).map(|c| self.place_libre(c)) else { return };
        if bouge && libre.0.abs().max(libre.1.abs()) < 0.01 {
            if phase == Phase::Up {
                self.dire("L'image remplit tout juste le cadre. Changez d'abord la « Taille de l'image », à droite, pour pouvoir la déplacer.");
            }
        } else if bouge || annule {
            self.jouer(false);
            let (.., il, ih) = self.cadre_image(l, h);
            let vers = |v: f32, d: f32, libre: f32| if libre.abs() < 0.01 { v } else { (v + d / libre).clamp(0.0, 1.0) };
            let (x, y) = if annule { (x, y) } else { (vers(x, dx / il, libre.0), vers(y, dy / ih, libre.1)) };
            self.ajuster(id, "cadre", Action::CadrerClip { id, x, y });
        }
        if phase == Phase::Up {
            self.film.finir();
            self.cadrage = None;
        }
    }
}

/// Posée sur l'image du film : on y attrape celle du clip choisi.
pub fn prise(s: &Etat) -> Option<El> {
    s.clip_a_cadrer()?;
    Some(el().key("ecran/cadrer").absolute(0.0, 0.0).w_full().h_full().cursor(Cursor::Grab)
        .on_drag(|s: &mut Etat, d: &mut Drag, _: &mut Tx| s.tirer_l_image(d.phase, (d.dx, d.dy), (d.w, d.h), d.cancelled())))
}

/// Sous la taille de l'image : comment la déplacer, et le zoom lent.
pub fn reglage(s: &Etat, c: &Clip) -> El {
    let (th, id) = (&s.theme, c.id);
    let libre = s.place_libre(c);
    let bouge = libre.0.abs().max(libre.1.abs()) >= 0.01;
    let large = (s.dedans() - 12.0) / 3.0;
    let choix = [("Aucun", "Pas de zoom lent", (1.0, 1.0)), ("Avance", "L'image s'approche doucement", (1.0, PRES)), ("Recule", "L'image s'éloigne doucement", (PRES, 1.0))];
    let zoom = row().w_full().gap(6.0).children(choix.into_iter().map(|(nom, aide, (debut, fin))| {
        // Après une coupe, chaque morceau garde sa part du zoom : seul le sens compte.
        let actuel = (c.zoom_lent.1 - c.zoom_lent.0).partial_cmp(&0.0) == (fin - debut).partial_cmp(&0.0_f32);
        bouton(&format!("zoom-lent/{nom}"), None, nom).aide(aide).fort_si(actuel)
            .el(th, move |s: &mut Etat| _ = s.agir(Action::ZoomerLentement { id, debut, fin })).w(large).px(0.0).checked(actuel)
    }));
    col().w_full().gap(16.0)
        .children(bouge.then(|| mot("Pour déplacer l'image, glissez-la dans l'aperçu.", 14.0, 500.0, th.attenue).wrap()))
        .child(bloc(th, "Zoom lent", zoom))
}

/// Les mêmes déplacements au curseur, derrière « Avancé ».
pub fn avance(s: &Etat, c: &Clip) -> El {
    let (th, id, (x, y)) = (&s.theme, c.id, c.cadre);
    let libre = s.place_libre(c);
    let un = |cle, nom, valeur: f32, vers: fn(Id, f32, (f32, f32)) -> Action| {
        Curseur { cle, nom, valeur, min: 0.0, max: 1.0, unite: Unite::Pourcent, repos: Some(0.5) }
            .el(th, s.dedans(), move |s: &mut Etat, v: f32, fini| s.regler(id, "cadre", vers(id, v, (x, y)), fini))
    };
    let ouvert = s.avance;
    col().w_full().gap(16.0)
        .child(bouton("clip/avance", Some(if ouvert { &ic::BAS } else { &ic::DROITE }), "Avancé").el(th, |s: &mut Etat| s.avance = !s.avance))
        .children((ouvert && libre.0.abs() >= 0.01).then(|| un("reglage/cadre-x", "Position de gauche à droite", x, |id, v, (_, y)| Action::CadrerClip { id, x: v, y })))
        .children((ouvert && libre.1.abs() >= 0.01).then(|| un("reglage/cadre-y", "Position de haut en bas", y, |id, v, (x, _)| Action::CadrerClip { id, x, y: v })))
        .children((ouvert && libre.0.abs().max(libre.1.abs()) < 0.01).then(|| mot("L'image remplit tout juste le cadre. Changez sa taille pour pouvoir la déplacer.", 14.0, 500.0, th.attenue).wrap()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::tests::dossier_d_essai;
    use projet::Genre;
    use std::sync::Arc;

    #[test]
    fn l_image_suit_la_souris_et_s_annule_en_une_fois() {
        dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.agir(Action::Importer { chemin: "x".into(), genre: Genre::Video, duree: 100, a_du_son: true, bruitage: None, proportion: 16.0 / 9.0, calque: None });
        let id = s.projet().clips[0].id;
        s.choisir(Some(id));
        let zone = (960.0, 540.0);
        let glisser = |s: &mut Etat, d: (f32, f32), annule| {
            s.tirer_l_image(Phase::Down, (0.0, 0.0), zone, false);
            s.tirer_l_image(Phase::Move, (d.0 / 2.0, d.1 / 2.0), zone, false);
            s.tirer_l_image(Phase::Up, d, zone, annule);
        };
        glisser(&mut s, (50.0, 0.0), false);
        assert!(s.projet().clips[0].cadre == (0.5, 0.5) && s.message.is_some(), "rien ne dépasse : le dire");
        // Deux fois plus grande : l'image dépasse d'un cadre entier.
        s.agir(Action::ReglerClip { id, zoom: 2.0, lumiere: 1.0 });
        glisser(&mut s, (96.0, -54.0), false);
        let (x, y) = s.projet().clips[0].cadre;
        assert!((x - 0.4).abs() < 1e-4 && (y - 0.6).abs() < 1e-4, "{x} {y}");
        glisser(&mut s, (96.0, 0.0), true);
        assert!((s.projet().clips[0].cadre.0 - 0.4).abs() < 1e-4, "Échap remet l'image");
        s.annuler();
        // Un glissement abandonné laisse une étape vide au plus.
        if s.projet().clips[0].cadre != (0.5, 0.5) {
            s.annuler();
        }
        assert_eq!((s.projet().clips[0].cadre, s.projet().clips[0].zoom), ((0.5, 0.5), 2.0));
        // Plus petite que le cadre, elle suit aussi la souris.
        s.agir(Action::ReglerClip { id, zoom: 0.5, lumiere: 1.0 });
        glisser(&mut s, (96.0, 0.0), false);
        assert!((s.projet().clips[0].cadre.0 - 0.7).abs() < 1e-4);
        s.position = 100;
        assert!(s.clip_a_cadrer().is_none(), "on ne déplace que ce qu'on voit");
    }
}
