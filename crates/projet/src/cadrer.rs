//! Le cadrage d'un clip : où l'image se place dans le cadre, et le zoom lent.

use super::*;
use crate::action::INTROUVABLE;

/// Agrandissement au début et à la fin d'un zoom lent.
pub const ZOOMS_LENTS: std::ops::RangeInclusive<f32> = 1.0..=1.5;

pub(crate) fn au_milieu() -> (f32, f32) {
    (0.5, 0.5)
}
pub(crate) fn immobile() -> (f32, f32) {
    (1.0, 1.0)
}

impl Clip {
    /// Le cadrage et le zoom lent sont-ils dans leurs limites ?
    pub(crate) fn bien_cadre(&self) -> bool {
        let (x, y) = self.cadre;
        [x, y].iter().all(|v| (0.0..=1.0).contains(v)) && [self.zoom_lent.0, self.zoom_lent.1].iter().all(|v| ZOOMS_LENTS.contains(v))
    }

    /// Agrandissement du zoom lent, `t` images après le début du clip.
    pub fn zoom_lent_a(&self, t: Images) -> f32 {
        let (a, b) = self.zoom_lent;
        a + (b - a) * (t as f32 / self.duree.max(1) as f32).min(1.0)
    }

    /// Place libre en largeur et en hauteur, en part du cadre : négative quand l'image dépasse.
    /// `proportion` est celle du fichier, `cadre` celle du film.
    pub fn place_libre(&self, proportion: f64, cadre: f64) -> (f32, f32) {
        // Les vidéos importées avant n'ont pas de proportion notée : presque toutes sont en 16:9.
        let p = if proportion > 0.0 { proportion } else { 16.0 / 9.0 };
        let zoom = f64::from(self.zoom);
        ((1.0 - zoom * (p / cadre).max(1.0)) as f32, (1.0 - zoom * (cadre / p).max(1.0)) as f32)
    }
}

impl Projet {
    pub(crate) fn cadrer(&mut self, id: Id, change: impl FnOnce(&mut Clip)) -> Result<(), Refus> {
        let c = self.clips.iter_mut().find(|c| c.id == id).ok_or(INTROUVABLE)?;
        let mut neuf = c.clone();
        change(&mut neuf);
        if !neuf.bien_cadre() {
            return Err(Refus("Ce réglage est hors limites."));
        }
        *c = neuf;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cadrer_zoomer_lentement_et_couper() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::Importer { chemin: "v".into(), genre: Genre::Image, duree: 0, a_du_son: false, bruitage: None, proportion: 0.5, calque: None }).unwrap();
        let id = p.clips[0].id;
        p.appliquer(Action::Rogner { id, depuis: 0, duree: 100 }).unwrap();
        p.appliquer(Action::CadrerClip { id, x: 0.2, y: 1.0 }).unwrap();
        p.appliquer(Action::ZoomerLentement { id, debut: 1.0, fin: 1.4 }).unwrap();
        for a in [Action::CadrerClip { id, x: 1.1, y: 0.0 }, Action::CadrerClip { id, x: 0.0, y: f32::NAN }, Action::ZoomerLentement { id, debut: 0.9, fin: 1.0 }, Action::ZoomerLentement { id: 99, debut: 1.0, fin: 1.0 }] {
            assert!(p.appliquer(a).is_err());
        }
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        let entier = p.clips[0].clone();
        p.appliquer(Action::Couper { image: 30, id: None }).unwrap();
        for t in 0..100 {
            let (c, dans) = if t < 30 { (&p.clips[0], t) } else { (&p.clips[1], t - 30) };
            assert!((c.zoom_lent_a(dans) - entier.zoom_lent_a(t)).abs() < 1e-5 && c.cadre == (0.2, 1.0), "couper ne se voit pas");
        }
        let mut v: serde_json::Value = serde_json::from_str(&p.ecrire()).unwrap();
        v["clips"][0]["cadre"] = serde_json::json!([2, 0]);
        assert!(Projet::lire(&v.to_string()).is_err());
        for c in v["clips"].as_array_mut().unwrap() {
            c.as_object_mut().unwrap().retain(|k, _| k != "cadre" && k != "zoom_lent");
        }
        let ancien = Projet::lire(&v.to_string()).unwrap();
        assert_eq!((ancien.clips[0].cadre, ancien.clips[0].zoom_lent), ((0.5, 0.5), (1.0, 1.0)));
    }

    #[test]
    fn la_place_libre_depend_du_format_et_du_zoom() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::Importer { chemin: "v".into(), genre: Genre::Image, duree: 0, a_du_son: false, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        let mut c = p.clips[0].clone();
        let large = 16.0 / 9.0;
        assert_eq!(c.place_libre(0.0, large), (0.0, 0.0), "une vidéo large remplit le film large");
        let (x, y) = c.place_libre(0.0, 1.0 / large);
        assert!((x + 2.16).abs() < 0.01 && y == 0.0, "{x} : beaucoup dépasse dans un film vertical");
        c.zoom = 0.5;
        assert_eq!(c.place_libre(large, large), (0.5, 0.5));
    }
}
