//! La caméra d'une scène : un calque qui ne se dessine pas, et qui déplace les autres selon leur
//! profondeur. Ses réglages sont ceux de tout calque : `x`, `y`, `taille` (le zoom), `profondeur`
//! (où l'image est nette), `flou` (ce que perd le reste).

use crate::{Calque, Forme, Id, Images, Projet};

/// Où la caméra montre un calque : agrandi depuis le milieu de l'image, puis déplacé, en part de l'image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vue {
    pub echelle: f64,
    pub dx: f64,
    pub dy: f64,
}

impl Vue {
    pub const NEUTRE: Self = Self { echelle: 1.0, dx: 0.0, dy: 0.0 };

    /// Place à l'écran d'un point de la scène.
    pub fn ecran(self, (x, y): (f64, f64)) -> (f64, f64) {
        if self == Self::NEUTRE {
            return (x, y);
        }
        (0.5 + (x - 0.5) * self.echelle + self.dx, 0.5 + (y - 0.5) * self.echelle + self.dy)
    }

    /// Le contraire : le point de la scène qu'on voit à cette place.
    pub fn scene(self, (x, y): (f64, f64)) -> (f64, f64) {
        if self == Self::NEUTRE {
            return (x, y);
        }
        (0.5 + (x - 0.5 - self.dx) / self.echelle, 0.5 + (y - 0.5 - self.dy) / self.echelle)
    }
}

/// Part du mouvement de la caméra qu'un calque suit : tout à 0, la moitié à 1, le double à -0,5.
pub fn proche(profondeur: f64) -> f64 {
    1.0 / (1.0 + profondeur.max(-0.8))
}

impl Projet {
    /// La caméra d'une scène, si elle en a une et qu'elle est allumée.
    pub fn camera(&self, scene: Id) -> Option<&Calque> {
        self.calques.iter().find(|c| c.scene == scene && c.forme == Forme::Camera && c.visible)
    }

    /// Ce que la caméra fait à un calque à l'image `n` du film. Avant et après elle, elle ne bouge pas.
    /// Une caméra au repos ne change rien, quelle que soit la profondeur. Un fond reste au loin :
    /// ses bords ne se découvrent jamais.
    pub fn vue(&self, c: &Calque, n: Images) -> Vue {
        let Some(k) = self.camera(c.scene).filter(|_| !matches!(c.forme, Forme::Fond | Forme::Camera)) else { return Vue::NEUTRE };
        let t = k.moment(n);
        let part = proche(c.profondeur.a(n.saturating_sub(c.debut)));
        let echelle = k.taille.a(t).clamp(0.2, 5.0).powf(part).min(20.0);
        Vue { echelle, dx: (0.5 - k.x.a(t)) * part * echelle, dy: (0.5 - k.y.a(t)) * part * echelle }
    }

    /// Flou de ce calque parce qu'il est loin de l'endroit net, de 0 à 1.
    pub fn flou_de_distance(&self, c: &Calque, n: Images) -> f64 {
        let Some(k) = self.camera(c.scene).filter(|k| k.flou > 0.0 && !matches!(c.forme, Forme::Fond | Forme::Lueur)) else { return 0.0 };
        let ecart = proche(c.profondeur.a(n.saturating_sub(c.debut))) - proche(k.profondeur.a(k.moment(n)));
        // Tout près de l'endroit net, rien ne se trouble : un titre posé juste devant reste lisible.
        (k.flou * ((ecart.abs() - 0.3) / 0.7).max(0.0)).min(1.0)
    }
}

impl Calque {
    /// Moment du calque à l'image `n` du film, ou le plus proche.
    pub fn moment(&self, n: Images) -> Images {
        n.saturating_sub(self.debut).min(self.duree.saturating_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Format, Propriete};

    #[test]
    fn la_camera_deplace_plus_ce_qui_est_pres_et_rien_au_repos() {
        let mut p = Projet::nouveau(Format::Paysage);
        let mut poser = |forme, profondeur: f64| {
            let id = p.appliquer(Action::AjouterCalque { debut: 0, forme, scene: None, media: None }).unwrap().unwrap();
            p.appliquer(Action::ReglerCalque { id, propriete: Propriete::Profondeur, valeur: profondeur, image: None }).unwrap();
            id
        };
        let (_, loin, pres) = (poser(Forme::Fond, 0.0), poser(Forme::Rond, 1.0), poser(Forme::Rond, -0.5));
        let camera = poser(Forme::Camera, 0.0);
        let vue = |p: &Projet, id, n| p.vue(p.calques.iter().find(|c| c.id == id).unwrap(), n);
        assert_eq!(vue(&p, loin, 0), Vue::NEUTRE);
        for (image, x, zoom) in [(0, 0.5, 1.0), (149, 0.6, 1.44)] {
            for (propriete, valeur) in [(Propriete::X, x), (Propriete::Taille, zoom)] {
                p.appliquer(Action::ReglerCalque { id: camera, propriete, valeur, image: Some(image) }).unwrap();
            }
        }
        let (l, r) = (vue(&p, loin, 149), vue(&p, pres, 149));
        assert!((l.echelle - 1.2).abs() < 1e-9 && (r.echelle - 1.44_f64.powi(2)).abs() < 1e-9);
        assert!(r.dx < 3.0 * l.dx && l.dx < 0.0, "{l:?} {r:?}");
        assert_eq!((vue(&p, 1, 149), vue(&p, loin, 5000)), (Vue::NEUTRE, l), "le fond reste, et après la caméra rien ne saute");
        let (x, y) = r.scene(r.ecran((0.3, 0.8)));
        assert!((x - 0.3).abs() < 1e-9 && (y - 0.8).abs() < 1e-9);
        assert_eq!(p.flou_de_distance(&p.calques[1], 0), 0.0);
        p.calques.iter_mut().for_each(|c| c.flou = 0.5);
        assert!((p.flou_de_distance(&p.calques[1], 0) - 0.5 * 0.2 / 0.7).abs() < 1e-9);
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
    }

    /// Un calque tel que l'écrit Studio 0.5.0.
    #[test]
    fn un_film_de_la_cinquieme_version_s_ouvre_sans_effet_nouveau() {
        let ancien = r#"{"version":5,"format":"paysage","medias":[],"clips":[],"titres":[],"musiques":[],"calques":[{"id":2,"nom":"","forme":"carre","texte":"","couleur":[1,2,3],"couleurs":[],"visible":true,"debut":0,"duree":150,"x":{"base":0.5,"cles":[]},"y":{"base":0.5,"cles":[]},"taille":{"base":0.4,"cles":[]},"rotation":{"base":0.0,"cles":[]},"opacite":{"base":1.0,"cles":[]},"largeur":{"base":1.0,"cles":[]},"scene":1,"police":"Jost","media":null,"entree":{"effet":"gauche","duree":18},"sortie":null,"continu":null,"epaisseur":0.0,"colonne":0.0}],"scenes":[{"id":1,"nom":"","debut":0,"lien":null,"rangee":false,"element":false}],"coupees":[],"tout_suit":true,"prochain_id":3}"#;
        let p = Projet::lire(ancien).unwrap();
        let c = &p.calques[0];
        let neuf = Calque::nouveau(2, 1, 0, Forme::Carre, None);
        assert_eq!(*c, Calque { couleur: [1, 2, 3], entree: c.entree, ..neuf });
        assert_eq!((c.ombre, c.halo, c.flou, c.arrondi, c.profondeur.base, c.degrade, c.entree.unwrap().courbe), (0.0, 0.0, 0.0, 0.0, 0.0, None, None));
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
    }

    #[test]
    fn des_effets_fous_sont_refuses() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Carre, scene: None, media: None }).unwrap();
        let c = p.calques[0].clone();
        for calque in [
            Calque { ombre: 2.0, ..c.clone() }, Calque { halo: f64::NAN, ..c.clone() }, Calque { flou: -0.1, ..c.clone() },
            Calque { grain: 9.0, ..c.clone() }, Calque { arrondi: f64::INFINITY, ..c.clone() }, Calque { contour: 0.6, ..c.clone() },
            Calque { flou_mouvement: 1.1, ..c.clone() }, Calque { degrade_angle: f64::NAN, ..c.clone() },
            Calque { entree: Some(crate::Passage { effet: anim::Effet::Monte, duree: 9, courbe: Some(anim::Courbe(2.0, 0.0, 0.0, 0.0)) }), ..c.clone() },
        ] {
            assert!(p.appliquer(Action::ModifierCalque { calque }).is_err());
            assert_eq!(p.calques[0], c);
        }
    }
}
