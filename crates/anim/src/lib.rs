//! Mouvement : des fonctions pures du temps, sans dessin ni interface.

use serde::{Deserialize, Serialize};

/// Réponse d'un ressort qui va de 0 à 1, `t` secondes après le départ.
/// `frequence` en oscillations par seconde, `amorti` entre 0 (rebondit sans fin) et 1 (aucun rebond).
pub fn ressort(t: f64, frequence: f64, amorti: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    let z = amorti.clamp(0.01, 0.999);
    let w0 = frequence * std::f64::consts::TAU;
    let w = w0 * (1.0 - z * z).sqrt();
    1.0 - (-z * w0 * t).exp() * ((w * t).cos() + z * w0 / w * (w * t).sin())
}

/// Courbe de Bézier `cubic-bezier(x1, y1, x2, y2)`, de (0,0) à (1,1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Courbe(pub f64, pub f64, pub f64, pub f64);

impl Courbe {
    pub const DROITE: Self = Self(0.0, 0.0, 1.0, 1.0);
    /// Part vite et se pose en douceur.
    pub const SORTIE: Self = Self(0.16, 1.0, 0.3, 1.0);
    /// Démarre doucement et accélère.
    pub const ENTREE: Self = Self(0.7, 0.0, 0.84, 0.0);
    pub const DOUCE: Self = Self(0.65, 0.0, 0.35, 1.0);
    /// Dépasse un peu l'arrivée puis revient.
    pub const REBOND: Self = Self(0.34, 1.56, 0.64, 1.0);

    pub fn valeur(self, x: f64) -> f64 {
        let x = x.clamp(0.0, 1.0);
        let b = |a: f64, c: f64, s: f64| {
            3.0 * (1.0 - s).powi(2) * s * a + 3.0 * (1.0 - s) * s * s * c + s.powi(3)
        };
        // x(s) est croissante quand x1 et x2 sont entre 0 et 1 : la dichotomie trouve toujours.
        let (x1, x2) = (self.0.clamp(0.0, 1.0), self.2.clamp(0.0, 1.0));
        let (mut bas, mut haut) = (0.0, 1.0);
        for _ in 0..30 {
            let s = (bas + haut) / 2.0;
            if b(x1, x2, s) < x { bas = s } else { haut = s }
        }
        b(self.1, self.3, (bas + haut) / 2.0)
    }
}

/// Une valeur à un moment donné. `courbe` mène de cette clé à la suivante.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cle {
    pub t: f64,
    pub valeur: f64,
    pub courbe: Courbe,
}

/// Valeur à `t` d'une suite de clés triées par temps. `None` s'il n'y en a aucune.
pub fn valeur_a(cles: &[Cle], t: f64) -> Option<f64> {
    let i = cles.partition_point(|c| c.t <= t);
    let Some(suivante) = cles.get(i) else { return Some(cles.last()?.valeur) };
    let Some(avant) = i.checked_sub(1).map(|i| cles[i]) else { return Some(suivante.valeur) };
    let p = avant.courbe.valeur((t - avant.t) / (suivante.t - avant.t));
    Some(avant.valeur + (suivante.valeur - avant.valeur) * p)
}

/// Animations de titre en un clic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Animation {
    Aucune,
    Apparait,
    Glisse,
    Rebondit,
    LettreParLettre,
}

/// Où se trouve une lettre par rapport à sa place finale. Les distances sont en hauteurs de texte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub dx: f64,
    pub dy: f64,
    pub echelle: f64,
    pub opacite: f64,
}

impl Pose {
    pub const POSEE: Self = Self { dx: 0.0, dy: 0.0, echelle: 1.0, opacite: 1.0 };
}

/// Durée du départ, en secondes.
const SORTIE: f64 = 0.3;

impl Animation {
    pub const TOUTES: [Self; 5] =
        [Self::Aucune, Self::Apparait, Self::Glisse, Self::Rebondit, Self::LettreParLettre];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Aucune => "Aucune",
            Self::Apparait => "Apparaît",
            Self::Glisse => "Glisse",
            Self::Rebondit => "Rebondit",
            Self::LettreParLettre => "Lettre par lettre",
        }
    }

    /// Pose de la lettre `rang` parmi `lettres`, `t` secondes après le début d'un titre qui dure
    /// `duree` secondes.
    pub fn pose(self, t: f64, duree: f64, rang: usize, lettres: usize) -> Pose {
        if self == Self::Aucune {
            return Pose::POSEE;
        }
        // Un titre très court garde toujours un moment où il est entièrement lisible.
        let vitesse = (duree / 1.5).clamp(0.05, 1.0);
        let e = t / vitesse;
        let mut p = Pose::POSEE;
        match self {
            Self::Aucune => {}
            Self::Apparait => p.opacite = Courbe::DOUCE.valeur(e / 0.5),
            Self::Glisse => {
                let a = Courbe::SORTIE.valeur(e / 0.7);
                p.dx = (a - 1.0) * 3.0;
                p.opacite = (e / 0.25).clamp(0.0, 1.0);
            }
            Self::Rebondit => {
                p.echelle = ressort(e, 2.0, 0.42);
                p.opacite = (e / 0.12).clamp(0.0, 1.0);
            }
            Self::LettreParLettre => {
                // Toutes les lettres sont parties en 0,6 s au plus, même pour un long titre.
                let pas = (0.6 / lettres.max(1) as f64).min(0.05);
                let e = e - rang as f64 * pas;
                p.dy = (1.0 - ressort(e, 2.2, 0.55)) * 0.8;
                p.opacite = (e / 0.12).clamp(0.0, 1.0);
            }
        }
        let reste = (duree - t) / (SORTIE * vitesse);
        p.opacite *= Courbe::DOUCE.valeur(reste);
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_ressort_part_de_zero_depasse_puis_se_pose() {
        assert_eq!(ressort(-1.0, 2.0, 0.4), 0.0);
        assert!(ressort(0.001, 2.0, 0.4) < 0.01);
        let sommet = (0..200).map(|i| ressort(f64::from(i) / 100.0, 2.0, 0.4)).fold(0.0, f64::max);
        assert!(sommet > 1.1, "le rebond se voit : {sommet}");
        assert!((ressort(5.0, 2.0, 0.4) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn les_courbes_passent_par_les_bouts_et_la_droite_est_droite() {
        for c in [Courbe::DROITE, Courbe::SORTIE, Courbe::ENTREE, Courbe::DOUCE, Courbe::REBOND] {
            assert!(c.valeur(0.0).abs() < 1e-6 && (c.valeur(1.0) - 1.0).abs() < 1e-6);
        }
        assert!((Courbe::DROITE.valeur(0.3) - 0.3).abs() < 1e-6);
        assert!((Courbe::DOUCE.valeur(0.5) - 0.5).abs() < 1e-6);
        assert!(Courbe::SORTIE.valeur(0.3) > 0.7);
        assert!(Courbe::REBOND.valeur(0.7) > 1.05);
    }

    #[test]
    fn cles_avant_entre_et_apres() {
        let c = |t, valeur| Cle { t, valeur, courbe: Courbe::DROITE };
        assert_eq!(valeur_a(&[], 1.0), None);
        let k = [c(1.0, 10.0), c(3.0, 20.0)];
        assert_eq!(valeur_a(&k, 0.0), Some(10.0));
        assert!((valeur_a(&k, 2.0).unwrap() - 15.0).abs() < 1e-6);
        assert_eq!(valeur_a(&k, 9.0), Some(20.0));
    }

    #[test]
    fn chaque_animation_est_lisible_au_milieu_et_finie_a_la_fin() {
        for a in Animation::TOUTES {
            for duree in [0.5, 2.0, 5.0] {
                // Assez tard pour que tout soit arrivé, avant que le départ commence.
                let vitesse = (duree / 1.5_f64).clamp(0.05, 1.0);
                let p = a.pose(duree - 0.31 * vitesse, duree, 19, 20);
                assert!(p.opacite > 0.99, "{a:?} {duree} : {p:?}");
                assert!((p.echelle - 1.0).abs() < 0.06 && p.dx.abs() < 0.06 && p.dy.abs() < 0.06, "{a:?} {duree} : {p:?}");
            }
            if a != Animation::Aucune {
                assert!(a.pose(0.0, 2.0, 0, 5).opacite < 0.01, "{a:?} part de rien");
                assert!(a.pose(2.0, 2.0, 0, 5).opacite < 0.01, "{a:?} s'efface");
            }
        }
    }
}
