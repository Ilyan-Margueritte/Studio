//! Les calques de la page Motion : un dessin dont chaque réglage peut changer avec le temps.

use crate::action::{DUREE_MIN, Refus, TEMPS_MAX, TROP_COURT, TROP_LOIN};
use crate::{IMAGES_PAR_SECONDE, Id, Images};
use anim::{Cle, Courbe, valeur_a};
use serde::{Deserialize, Serialize};

const DUREE_NEUF: Images = 5 * IMAGES_PAR_SECONDE;
const CLES_MAX: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Forme {
    Texte,
    Rond,
    Carre,
    /// Couvre toute l'image quand sa taille est 1.
    Fond,
}

/// Un réglage : fixe tant qu'il n'a pas d'image clé.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Valeur {
    pub base: f64,
    /// Triées. `t` compte des images entières depuis le début du calque.
    #[serde(default)]
    pub cles: Vec<Cle>,
}

impl Valeur {
    fn fixe(base: f64) -> Self {
        Self { base, cles: vec![] }
    }

    /// Valeur `t` images après le début du calque.
    pub fn a(&self, t: Images) -> f64 {
        valeur_a(&self.cles, f64::from(t)).unwrap_or(self.base)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Propriete {
    X,
    Y,
    Taille,
    Rotation,
    Opacite,
}

impl Propriete {
    pub const TOUTES: [Self; 5] = [Self::X, Self::Y, Self::Taille, Self::Rotation, Self::Opacite];

    pub fn limites(self) -> std::ops::RangeInclusive<f64> {
        match self {
            // Hors de l'image aussi : un calque peut arriver de l'extérieur.
            Self::X | Self::Y => -3.0..=4.0,
            Self::Taille => 0.0..=5.0,
            Self::Rotation => -3600.0..=3600.0,
            Self::Opacite => 0.0..=1.0,
        }
    }
}

/// Entrées en un clic. Elles posent de simples images clés, modifiables ensuite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modele {
    Apparait,
    Glisse,
    Rebondit,
    Tourne,
    Grossit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calque {
    pub id: Id,
    pub forme: Forme,
    /// Pour un calque de texte.
    #[serde(default)]
    pub texte: String,
    pub couleur: [u8; 3],
    pub visible: bool,
    pub debut: Images,
    pub duree: Images,
    /// Centre, en part de la largeur et de la hauteur de l'image.
    pub x: Valeur,
    pub y: Valeur,
    /// Hauteur, en part du petit côté de l'image.
    pub taille: Valeur,
    /// En degrés, dans le sens des aiguilles d'une montre.
    pub rotation: Valeur,
    pub opacite: Valeur,
}

impl Calque {
    pub(crate) fn nouveau(id: Id, debut: Images, forme: Forme) -> Self {
        let (texte, couleur, taille) = match forme {
            Forme::Texte => ("Votre texte", [255, 255, 255], 0.16),
            Forme::Rond => ("", [242, 84, 45], 0.4),
            Forme::Carre => ("", [75, 123, 255], 0.4),
            Forme::Fond => ("", [249, 200, 14], 1.0),
        };
        Self {
            id,
            forme,
            texte: texte.into(),
            couleur,
            visible: true,
            debut,
            duree: DUREE_NEUF,
            x: Valeur::fixe(0.5),
            y: Valeur::fixe(0.5),
            taille: Valeur::fixe(taille),
            rotation: Valeur::fixe(0.0),
            opacite: Valeur::fixe(1.0),
        }
    }

    pub fn valeur(&self, p: Propriete) -> &Valeur {
        match p {
            Propriete::X => &self.x,
            Propriete::Y => &self.y,
            Propriete::Taille => &self.taille,
            Propriete::Rotation => &self.rotation,
            Propriete::Opacite => &self.opacite,
        }
    }

    pub fn valeur_mut(&mut self, p: Propriete) -> &mut Valeur {
        match p {
            Propriete::X => &mut self.x,
            Propriete::Y => &mut self.y,
            Propriete::Taille => &mut self.taille,
            Propriete::Rotation => &mut self.rotation,
            Propriete::Opacite => &mut self.opacite,
        }
    }

    /// Pose une image clé, ou change celle qui est déjà là.
    pub fn poser_cle(&mut self, p: Propriete, t: Images, valeur: f64) {
        let (cles, t) = (&mut self.valeur_mut(p).cles, f64::from(t));
        let i = cles.partition_point(|c| c.t < t);
        match cles.get_mut(i) {
            Some(c) if c.t == t => c.valeur = valeur,
            _ => cles.insert(i, Cle { t, valeur, courbe: Courbe::DOUCE }),
        }
    }

    pub(crate) fn animer(&mut self, m: Modele) {
        let (p, images, courbe) = match m {
            Modele::Apparait => (Propriete::Opacite, 15, Courbe::DOUCE),
            Modele::Glisse => (Propriete::X, 21, Courbe::SORTIE),
            Modele::Rebondit => (Propriete::Taille, 18, Courbe::REBOND),
            Modele::Tourne => (Propriete::Rotation, 30, Courbe::SORTIE),
            Modele::Grossit => (Propriete::Taille, self.duree - 1, Courbe::DROITE),
        };
        let fin = images.min(self.duree - 1);
        let arrivee = self.valeur(p).a(fin);
        let depart = match m {
            Modele::Apparait | Modele::Rebondit => 0.0,
            Modele::Glisse => -0.5,
            Modele::Tourne => arrivee - 360.0,
            Modele::Grossit => arrivee * 0.7,
        };
        let l = p.limites();
        // Ce qui est réglé après l'entrée reste en place.
        self.valeur_mut(p).cles.retain(|c| c.t > f64::from(fin));
        self.poser_cle(p, 0, depart.clamp(*l.start(), *l.end()));
        self.poser_cle(p, fin, arrivee);
        self.valeur_mut(p).cles[0].courbe = courbe;
    }

    /// Un fichier ou une action venue d'ailleurs ne doit jamais faire planter le dessin.
    pub(crate) fn verifier(&self) -> Result<(), Refus> {
        if self.duree < DUREE_MIN {
            return Err(TROP_COURT);
        }
        if self.debut > TEMPS_MAX || self.duree > TEMPS_MAX {
            return Err(TROP_LOIN);
        }
        if self.texte.chars().count() > 500 {
            return Err(Refus("Ce texte est trop long."));
        }
        for p in Propriete::TOUTES {
            let (v, l) = (self.valeur(p), p.limites());
            if !l.contains(&v.base) || !v.cles.iter().all(|c| l.contains(&c.valeur)) {
                return Err(Refus("Cette valeur est trop grande ou trop petite."));
            }
            let temps_bon = |t: f64| (0.0..=f64::from(TEMPS_MAX)).contains(&t) && t.fract() == 0.0;
            let courbe_bonne = |c: Courbe| [c.0, c.2].iter().all(|x| (0.0..=1.0).contains(x)) && [c.1, c.3].iter().all(|y| (-3.0..=4.0).contains(y));
            if v.cles.len() > CLES_MAX
                || !v.cles.iter().all(|c| temps_bon(c.t) && courbe_bonne(c.courbe))
                || !v.cles.is_sorted_by(|a, b| a.t < b.t)
            {
                return Err(Refus("Les images clés de ce calque sont en désordre."));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Format, Projet};

    fn film(forme: Forme) -> (Projet, Id) {
        let mut p = Projet::nouveau(Format::Paysage);
        let id = p.appliquer(Action::AjouterCalque { debut: 30, forme }).unwrap().unwrap();
        (p, id)
    }

    #[test]
    fn une_image_cle_se_pose_au_moment_du_film_et_s_anime() {
        let (mut p, id) = film(Forme::Rond);
        assert_eq!(p.duree(), 180);
        let regler = |valeur, image| Action::ReglerCalque { id, propriete: Propriete::X, valeur, image };
        p.appliquer(regler(0.0, Some(40))).unwrap();
        p.appliquer(regler(1.0, Some(60))).unwrap();
        p.appliquer(regler(0.2, Some(40))).unwrap();
        let x = &p.calques[0].x;
        assert_eq!(x.cles.iter().map(|c| (c.t, c.valeur)).collect::<Vec<_>>(), [(10.0, 0.2), (30.0, 1.0)]);
        assert!((x.a(20) - 0.6).abs() < 1e-6 && x.a(0) == 0.2 && x.a(100) == 1.0);
        assert!(p.appliquer(regler(1.0, Some(10))).is_err(), "avant le début du calque");
    }

    #[test]
    fn les_entrees_finissent_ou_le_calque_etait() {
        for m in [Modele::Apparait, Modele::Glisse, Modele::Rebondit, Modele::Tourne, Modele::Grossit] {
            for duree in [DUREE_MIN, 150] {
                let (mut p, id) = film(Forme::Texte);
                p.calques[0].duree = duree;
                let avant = p.calques[0].clone();
                p.appliquer(Action::AnimerCalque { id, modele: m }).unwrap();
                p.appliquer(Action::AnimerCalque { id, modele: m }).unwrap();
                assert_ne!(p.calques[0], avant);
                for q in Propriete::TOUTES {
                    assert!((p.calques[0].valeur(q).a(duree - 1) - avant.valeur(q).base).abs() < 1e-6, "{m:?} {q:?}");
                }
            }
        }
    }

    #[test]
    fn un_calque_fou_est_refuse_sans_rien_changer() {
        let (mut p, id) = film(Forme::Carre);
        let avant = p.clone();
        let cle = |t| Cle { t, valeur: 0.5, courbe: Courbe::DROITE };
        let mut fous = vec![];
        for cles in [vec![cle(5.0), cle(5.0)], vec![cle(f64::NAN)], vec![cle(1.5)], vec![Cle { valeur: f64::INFINITY, ..cle(0.0) }], vec![Cle { courbe: Courbe(2.0, 0.0, 0.0, f64::NAN), ..cle(0.0) }]] {
            let mut c = avant.calques[0].clone();
            c.y.cles = cles;
            fous.push(Action::ModifierCalque { calque: c });
        }
        fous.push(Action::ReglerCalque { id, propriete: Propriete::Opacite, valeur: 2.0, image: None });
        fous.push(Action::AjouterCalque { debut: u32::MAX, forme: Forme::Rond });
        for a in fous {
            assert!(p.appliquer(a.clone()).is_err(), "{a:?}");
            assert_eq!(p, avant);
        }
        p.appliquer(Action::Supprimer { id }).unwrap();
        assert!(p.calques.is_empty());
    }

    #[test]
    fn un_film_de_la_premiere_version_s_ouvre_et_monte_de_version() {
        let ancien = r#"{"version":1,"format":"paysage","medias":[],"clips":[],"titres":[],"musiques":[],"coupees":[],"prochain_id":1}"#;
        let mut p = Projet::lire(ancien).unwrap();
        assert_eq!(p.version, crate::VERSION);
        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Fond }).unwrap();
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
    }
}
