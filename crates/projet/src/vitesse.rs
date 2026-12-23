//! La vitesse d'un clip. `depuis` compte en images du fichier, `duree` en images du film :
//! tous les passages de l'un à l'autre sont ici, en nombres entiers, pour ne jamais dépasser le fichier.

use super::*;
use crate::action::{INTROUVABLE, TEMPS_MAX, TROP_COURT, TROP_LOIN};

pub const VITESSES: std::ops::RangeInclusive<f32> = 0.25..=4.0;

pub(crate) fn normale() -> f32 {
    1.0
}

impl Clip {
    /// La vitesse en centièmes.
    fn centiemes(&self) -> i64 {
        (f64::from(self.vitesse) * 100.0).round() as i64
    }

    /// Images du fichier passées en `film` images du film.
    pub fn du_fichier(&self, film: i64) -> i64 {
        (film * self.centiemes()).div_euclid(100)
    }

    /// Images du film que dure ce nombre d'images du fichier, arrondi vers le bas.
    pub fn du_film(&self, fichier: i64) -> i64 {
        (fichier * 100).div_euclid(self.centiemes())
    }

    /// Images du fichier montrées par ce clip, de la première à la dernière.
    pub fn couvre(&self) -> Images {
        (self.du_fichier(i64::from(self.duree) - 1) + 1).max(0) as Images
    }

    /// Première image du fichier si le début du clip avance ou recule de `ecart` images du film.
    pub fn depuis_decale(&self, ecart: i64) -> Images {
        (i64::from(self.depuis) + self.du_fichier(ecart)).max(0) as Images
    }

    /// Le plus long que puisse durer ce clip, sans changer son début.
    pub fn duree_max(&self, m: &Media) -> Images {
        if m.genre == Genre::Image {
            return TEMPS_MAX;
        }
        // Arrondi vers le haut : la dernière image montrée est encore dans le fichier.
        (-self.du_film(-i64::from(m.duree.saturating_sub(self.depuis)))) as Images
    }
}

impl Projet {
    pub(crate) fn regler_la_vitesse(&mut self, id: Id, vitesse: f32) -> Result<(), Refus> {
        let rang = self.clips.iter().position(|c| c.id == id).ok_or(INTROUVABLE)?;
        let media = self.media(self.clips[rang].media).ok_or(INTROUVABLE)?;
        if media.genre == Genre::Image {
            return Err(Refus("Une photo n'a pas de vitesse. Changez plutôt sa durée."));
        }
        if !VITESSES.contains(&vitesse) {
            return Err(Refus("La vitesse va de 0,25 à 4."));
        }
        let mut c = self.clips[rang].clone();
        // La même partie du fichier, à l'arrondi près : aller à 4 puis revenir à 1 rend le clip d'avant.
        let montre = c.du_fichier(i64::from(c.duree)).min(i64::from(media.duree - c.depuis));
        c.vitesse = (vitesse * 100.0).round() / 100.0;
        c.duree = (-c.du_film(-montre)) as Images;
        if c.duree < DUREE_MIN {
            return Err(TROP_COURT);
        }
        if c.duree > TEMPS_MAX {
            return Err(TROP_LOIN);
        }
        self.clips[rang] = c;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film(duree: Images) -> (Projet, Id) {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        let id = p.clips[0].id;
        (p, id)
    }
    fn relire(p: &Projet) {
        assert_eq!(Projet::lire(&p.ecrire()).as_ref(), Ok(p));
    }

    #[test]
    fn accelerer_raccourcit_et_revenir_rend_le_clip() {
        for duree in [90, 100, 101, 333] {
            for v in [0.25, 0.33, 0.5, 0.75, 1.1, 1.25, 1.5, 2.0, 3.7, 4.0] {
                let (mut p, id) = film(duree);
                p.appliquer(Action::Vitesse { id, vitesse: v }).unwrap();
                assert!((p.duree() as f32 - duree as f32 / v).abs() <= 1.0, "{duree} {v} {}", p.duree());
                relire(&p);
                p.appliquer(Action::Vitesse { id, vitesse: 1.0 }).unwrap();
                assert_eq!(p.duree(), duree, "{v}");
            }
        }
    }

    #[test]
    fn couper_et_rogner_restent_dans_le_fichier() {
        for v in [0.25, 0.37, 0.75, 1.1, 1.5, 3.3, 4.0] {
            let (mut p, id) = film(200);
            p.appliquer(Action::Vitesse { id, vitesse: v }).unwrap();
            let duree = p.duree();
            for image in DUREE_MIN..=duree - DUREE_MIN {
                let mut essai = p.clone();
                essai.appliquer(Action::Couper { image, id: None }).unwrap();
                assert_eq!((essai.duree(), essai.clips[1].depuis), (duree, p.clips[0].du_fichier(image.into()) as Images));
                relire(&essai);
                // Tirer le bord gauche du morceau de droite jusqu'au début du fichier.
                let c = essai.clips[1].clone();
                let avant = c.du_film(c.depuis.into());
                let a = Action::Rogner { id: c.id, depuis: c.depuis_decale(-avant), duree: c.duree + avant as Images };
                essai.appliquer(a).unwrap();
                relire(&essai);
            }
            let c = &p.clips[0];
            let max = c.duree_max(&p.medias[0]);
            assert_eq!(max, duree, "{v}");
            assert!(p.clone().appliquer(Action::Rogner { id, depuis: 0, duree: max + 1 + (1.0 / v) as Images }).is_err());
        }
    }

    #[test]
    fn refus_et_anciens_films() {
        let (mut p, id) = film(10);
        for v in [0.2, 5.0, f32::NAN, 4.0 + 0.1] {
            assert!(p.appliquer(Action::Vitesse { id, vitesse: v }).is_err(), "{v}");
        }
        p.appliquer(Action::Rogner { id, depuis: 0, duree: 6 }).unwrap();
        assert!(p.appliquer(Action::Vitesse { id, vitesse: 4.0 }).is_err(), "trop court");
        let mut v: serde_json::Value = serde_json::from_str(&p.ecrire()).unwrap();
        v["clips"][0].as_object_mut().unwrap().remove("vitesse").unwrap();
        assert_eq!(Projet::lire(&v.to_string()).as_ref(), Ok(&p));
        v["clips"][0]["vitesse"] = 0.into();
        assert!(Projet::lire(&v.to_string()).is_err());
    }
}
