//! La tuile d'un effet : une image fixe qui se comprend, et l'effet joué quand on la survole.

use super::rond;
use crate::etat::Etat;
use anim::Mouvement;
use projet::{Effet, Moment};
use rune::{Color, LiveShape, Shape, Tx};
use std::time::Duration;

/// Trois tuiles par rangée.
pub const TUILE: f32 = 78.0;
pub const HAUT: f32 = 54.0;
const MILIEU: [f32; 2] = [TUILE / 2.0, 19.0];
/// Moitié du carré dessiné.
const R: f32 = 7.0;
/// Un passage joué, avec un temps d'arrêt, en secondes. La tuile en montre deux, puis se tait.
const TOUR: f64 = 1.3;
const PASSAGE: f64 = 0.8;

pub struct Apercu {
    joue: Option<(Effet, Moment)>,
    depuis: Option<f64>,
    pub forme: LiveShape,
}

impl Default for Apercu {
    fn default() -> Self {
        Self { joue: None, depuis: None, forme: LiveShape::new(Shape::new()) }
    }
}

impl Apercu {
    pub fn joue(&self, e: Effet, m: Moment) -> bool {
        self.joue == Some((e, m))
    }
}

/// La souris ou le focus arrive sur la tuile, ou la quitte.
pub fn survoler(s: &mut Etat, e: Effet, m: Moment, dedans: bool) {
    if dedans && !s.motion.calme.get() {
        (s.motion.apercu.joue, s.motion.apercu.depuis) = (Some((e, m)), None);
        s.motion.apercu.forme.set(instant(e, m, 0.0, encre(s, e)));
    } else if s.motion.apercu.joue(e, m) {
        s.motion.apercu.joue = None;
    }
}

/// À chaque image de la fenêtre. Seule la tuile se redessine ; vrai quand elle a fini.
pub fn battre(s: &mut Etat, t: f64, tx: &mut Tx) -> bool {
    let Some((e, m)) = s.motion.apercu.joue else { return false };
    let passe = t - *s.motion.apercu.depuis.get_or_insert(t);
    if passe >= 2.0 * TOUR {
        s.motion.apercu.joue = None;
        return true;
    }
    s.motion.apercu.forme.set(instant(e, m, passe, encre(s, e)));
    tx.wake_after(Duration::from_millis(33));
    false
}

pub fn encre(s: &Etat, e: Effet) -> Color {
    if s.effet_en_place() == Some(e) { s.theme.sur_choix } else { s.theme.encre }
}

/// Un carré de moitié `r`, posé en `x`, `y` et transformé par l'effet.
fn carre(m: &Mouvement, place: [f32; 2], r: f32, fois: f32) -> Vec<[f32; 2]> {
    let echelle = |v: f64| (1.0 + (v as f32 - 1.0) * fois).clamp(0.2, 1.35) * r;
    bloc(m, place, [echelle(m.large), echelle(m.haut)])
}

/// Un rectangle de moitiés `a` et `b`, tourné, réduit à sa bande visible.
fn bloc(m: &Mouvement, [x, y]: [f32; 2], [a, b]: [f32; 2]) -> Vec<[f32; 2]> {
    let (sin, cos) = (m.rotation.to_radians() as f32).sin_cos();
    let (g, d) = (m.bande.0 as f32 * 2.0 - 1.0, m.bande.1 as f32 * 2.0 - 1.0);
    [(g, -1.0), (d, -1.0), (d, 1.0), (g, 1.0)].map(|(u, v)| [x + u * a * cos - v * b * sin, y + u * a * sin + v * b * cos]).to_vec()
}

/// Cinq lettres, `t` secondes après le début.
fn lettres(e: Effet, p: f64, sortie: bool, t: f64, encre: Color) -> Shape {
    let [cx, cy] = MILIEU;
    if e == Effet::Compteur {
        // Trois barres qui montent.
        return [8.0, 15.0, 24.0].into_iter().enumerate().fold(Shape::new(), |f, (i, haut)| {
            let long = haut * (0.2 + 0.8 * p as f32);
            f.rect([cx - 17.0 + i as f32 * 13.0, cy + 12.0 - long, 9.0, long], encre)
        });
    }
    let forme = (0..5).fold(Shape::new(), |f, i| {
        let m = e.morceau(p, sortie, i, 5).avec(e.lettre_sans_fin(t, i * 2));
        let place = [cx - 24.0 + i as f32 * 12.0 + m.dx as f32 * 5.0, cy + (m.dy * 24.0).clamp(-12.0, 8.0) as f32];
        f.fill(bloc(&m, place, [m.large as f32 * 4.5, m.haut as f32 * R]), encre.alpha(m.opacite.max(0.15) as f32))
    });
    if e != Effet::Curseur {
        return forme;
    }
    // Le curseur suit la dernière lettre tapée.
    let tapees = (p * 5.0).ceil().clamp(0.0, 5.0) as f32;
    forme.rect([cx - 30.0 + tapees * 12.0, cy - 10.0, 3.0, 20.0], encre)
}

/// Un effet continu est discret : la tuile l'exagère.
fn continu(e: Effet, t: f64, part: f64) -> (Mouvement, [f32; 2]) {
    let mut m = e.sans_fin(t, part);
    if e != Effet::TourneSansFin {
        m.rotation *= 4.0;
    }
    (m, [(m.dx as f32 * 340.0).clamp(-8.0, 8.0), (m.dy as f32 * 340.0).clamp(-8.0, 8.0)])
}

/// L'image fixe : le départ, puis l'arrivée, sans que rien ne se recouvre.
pub fn dessin(e: Effet, moment: Moment, encre: Color) -> Shape {
    let [cx, cy] = [MILIEU[0], MILIEU[1] - if e == Effet::Tombe { 2.0 } else { 0.0 }];
    if e.decoupe() {
        return lettres(e, if e == Effet::Compteur { 1.0 } else { 0.6 }, moment == Moment::Sortie, 0.9, encre);
    }
    let sortie = moment == Moment::Sortie;
    let loin = if moment == Moment::Continu { Mouvement::POSE } else { e.passage(0.0, sortie) };
    let (dx, dy) = (loin.hors.0 as f32, loin.hors.1 as f32);
    if dx.abs().max(dy.abs()) > 0.5 {
        // Il traverse l'image : un contour là où il n'est pas encore, une flèche, et le carré plein.
        let (sx, sy) = if dx.abs() > dy.abs() { (dx.signum() * 20.0, 0.0) } else { (0.0, dy.signum() * 10.5) };
        let (dehors, dedans) = ([cx + sx, cy + sy], [cx - sx, cy - sy]);
        let r = if sx == 0.0 { 4.0 } else { R };
        let [x, y] = dehors;
        let c = r - 1.0;
        let vers = if sortie { 1.0 } else { -1.0 };
        let (ux, uy) = (sx.signum() * f32::from(sx != 0.0) * vers, sy.signum() * f32::from(sy != 0.0) * vers);
        let pointe = |le: f32, tr: f32| [cx + ux * le - uy * tr, cy + uy * le + ux * tr];
        // « Tombe » se pose sur un sol : c'est ce qui le distingue de « Du haut ».
        let sol = if e == Effet::Tombe { 1.5 } else { 0.0 };
        return Shape::new()
            .rect([cx - 11.0, cy + 15.0, 22.0, sol], encre)
            .stroke([[x - c, y - c], [x + c, y - c], [x + c, y + c], [x - c, y + c], [x - c, y - c], [x + c, y - c]], 2.0, encre.alpha(0.6))
            .fill(vec![pointe(4.0, 0.0), pointe(-3.0, 5.0), pointe(-3.0, -5.0)], encre)
            .fill(carre(&Mouvement::POSE, dedans, r, 1.0), encre);
    }
    sur_place(e, moment).into_iter().fold(Shape::new(), |f, (points, clair)| f.fill(points, encre.alpha(clair)))
}

/// Trois instants côte à côte, dans l'ordre du temps, et leur force.
fn sur_place(e: Effet, moment: Moment) -> [(Vec<[f32; 2]>, f32); 3] {
    let sortie = moment == Moment::Sortie;
    std::array::from_fn(|rang| {
        let i = if sortie { 2 - rang } else { rang };
        // « Se dévoile » démarre lentement : ses premiers instants ne montreraient rien.
        let p = if e == Effet::Devoile { [0.4, 0.55, 1.0] } else { [0.12, 0.4, 1.0] }[i];
        let (m, [x, y], fois) = if moment == Moment::Continu {
            let t = if e == Effet::Battement { [0.0, 0.42, 0.17] } else { [0.05, 0.3, 0.65] }[i];
            let (m, [x, y]) = continu(e, t, p);
            (m, [x / 2.0, y], 4.0)
        } else {
            let m = e.passage(p, sortie);
            // « Grandit » est discret : la tuile l'exagère.
            (m, [0.0, glisse(&m)], match e { Effet::Grandit => 3.0, Effet::Flou => 5.0, _ => 1.0 })
        };
        (carre(&m, [MILIEU[0] + (rang as f32 - 1.0) * 23.0 + x, MILIEU[1] + y], R, fois), m.opacite.max(0.2) as f32)
    })
}

/// Le petit glissé de « Monte », en points.
fn glisse(m: &Mouvement) -> f32 {
    (m.dy as f32 * 150.0).clamp(-8.0, 8.0)
}

/// L'effet `passe` secondes après le début de l'aperçu.
fn instant(e: Effet, moment: Moment, passe: f64, encre: Color) -> Shape {
    let [cx, cy] = MILIEU;
    let (sans_fin, sortie) = (moment == Moment::Continu, moment == Moment::Sortie);
    let p = (passe % TOUR / PASSAGE).min(1.0);
    let p = if sans_fin { 1.0 } else if sortie { 1.0 - p } else { p };
    if e.decoupe() {
        return lettres(e, p, sortie, passe, encre);
    }
    if sans_fin {
        let (m, [x, y]) = continu(e, passe, passe / (2.0 * TOUR));
        return Shape::new().fill(carre(&m, [cx + x, cy + y], R, 4.0), encre.alpha(m.opacite as f32));
    }
    let m = e.passage(p, sortie);
    let (x, y) = (cx + m.hors.0 as f32 * (TUILE / 2.0 + R), cy + m.hors.1 as f32 * (cy + R) + glisse(&m));
    Shape::new().fill(carre(&m, [x, y], R, if e == Effet::Flou { 5.0 } else { 1.0 }), encre.alpha(m.opacite.clamp(0.0, 1.0) as f32))
}

/// Dit d'un coup d'œil qu'un onglet contient quelque chose.
pub fn pastille(s: &Etat) -> rune::El {
    let th = &s.theme;
    rune::el().size(10.0, 10.0).shape(Shape::new().fill(rond(5.0, 5.0, 5.0), th.encre).fill(rond(5.0, 5.0, 3.6), th.motion))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::Page;
    use projet::{Action, Forme};
    use std::sync::Arc;

    #[test]
    fn les_instants_d_une_tuile_ne_se_recouvrent_pas() {
        for m in [Moment::Entree, Moment::Sortie, Moment::Continu] {
            for e in m.effets().iter().copied() {
                let bords = sur_place(e, m).map(|(q, _)| q.iter().fold((f32::MAX, f32::MIN), |b, p| (b.0.min(p[0]), b.1.max(p[0]))));
                assert!(bords[0].1 < bords[1].0 && bords[1].1 < bords[2].0 && bords[0].0 > 0.0 && bords[2].1 < TUILE, "{e:?} {bords:?}");
            }
        }
    }

    #[test]
    fn la_tuile_survolee_joue_puis_se_tait() {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.ouvrir_page(Page::Motion);
        let id = s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None });
        s.choisir(id);
        s.motion.animation = true;
        let mut rt = rune::Runtime::new(s, crate::vue::vue, (1366.0, 900.0), rune::Env::new(true, 1.0));
        for _ in 0..30 {
            rt.frame(1.0 / 30.0);
        }
        let (x, y) = rt.find("effet/Gauche").unwrap();
        rt.pointer_move(x, y);
        rt.frame(0.02);
        assert!(rt.state.motion.apercu.joue(Effet::Gauche, Moment::Entree));
        let avant = rt.state.motion.apercu.forme.rev();
        for i in 0..40 {
            rt.update(|s, tx| _ = battre(s, f64::from(i) / 10.0, tx));
            rt.frame(0.02);
        }
        assert!(rt.state.motion.apercu.forme.rev() > avant + 10 && rt.state.motion.apercu.joue.is_none(), "plus rien ne bouge");
        // Qui demande moins d'animations garde l'image fixe.
        rt.state.motion.calme.set(true);
        rt.update(|s, _| survoler(s, Effet::Zoom, Moment::Entree, true));
        assert!(rt.state.motion.apercu.joue.is_none());
    }
}
