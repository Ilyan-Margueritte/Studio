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
    /// Recule un peu avant de partir.
    pub const ELAN: Self = Self(0.36, 0.0, 0.66, -0.4);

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

/// Effets d'un calque : comment il arrive, comment il part, ou ce qu'il fait sans s'arrêter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effet {
    Fondu,
    Gauche,
    Droite,
    Haut,
    Bas,
    Rebondit,
    Zoom,
    Tourne,
    Tombe,
    Balance,
    Etire,
    Deroule,
    Lettres,
    Mots,
    Machine,
    // Sans s'arrêter.
    Flotte,
    Pulse,
    Tremble,
    TourneSansFin,
    ZoomLent,
    Berce,
    Clignote,
}

/// Où se trouve un calque par rapport à sa place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mouvement {
    /// En largeurs et hauteurs d'image. Pour un morceau de texte, en hauteurs de texte.
    pub dx: f64,
    pub dy: f64,
    pub large: f64,
    pub haut: f64,
    /// En degrés.
    pub rotation: f64,
    pub opacite: f64,
}

impl Mouvement {
    pub const POSE: Self = Self { dx: 0.0, dy: 0.0, large: 1.0, haut: 1.0, rotation: 0.0, opacite: 1.0 };

    pub fn avec(self, b: Self) -> Self {
        Self {
            dx: self.dx + b.dx,
            dy: self.dy + b.dy,
            large: self.large * b.large,
            haut: self.haut * b.haut,
            rotation: self.rotation + b.rotation,
            opacite: self.opacite * b.opacite,
        }
    }
}

/// Dépasse l'arrivée, revient, se pose.
fn elastique(p: f64) -> f64 {
    1.0 - (-7.0 * p).exp() * (p * 2.5 * std::f64::consts::PI).cos()
}

/// Tombe et rebondit au sol trois fois.
fn chute(p: f64) -> f64 {
    let (n, d) = (7.5625, 2.75);
    match p * d {
        x if x < 1.0 => n * p * p,
        x if x < 2.0 => n * (p - 1.5 / d).powi(2) + 0.75,
        x if x < 2.5 => n * (p - 2.25 / d).powi(2) + 0.9375,
        _ => n * (p - 2.625 / d).powi(2) + 0.984375,
    }
}

impl Effet {
    /// Pour arriver ou partir. Les trois derniers découpent un texte.
    pub const PASSAGES: [Self; 15] = [
        Self::Fondu, Self::Gauche, Self::Droite, Self::Haut, Self::Bas, Self::Rebondit, Self::Zoom, Self::Tourne,
        Self::Tombe, Self::Balance, Self::Etire, Self::Deroule, Self::Lettres, Self::Mots, Self::Machine,
    ];
    pub const SANS_FIN: [Self; 7] =
        [Self::Flotte, Self::Pulse, Self::Tremble, Self::TourneSansFin, Self::ZoomLent, Self::Berce, Self::Clignote];

    /// Anime le texte morceau par morceau.
    pub fn decoupe(self) -> bool {
        matches!(self, Self::Lettres | Self::Mots | Self::Machine)
    }

    /// Le calque entier. `p` va de 0 (absent) à 1 (posé). Au départ, `p` redescend.
    pub fn passage(self, p: f64, depart: bool) -> Mouvement {
        let m = Mouvement::POSE;
        if p >= 1.0 {
            return m;
        }
        let p = p.max(0.0);
        let s = Courbe::SORTIE.valeur(p);
        let vite = (p / 0.35).min(1.0);
        match self {
            Self::Fondu => Mouvement { opacite: Courbe::DOUCE.valeur(p), ..m },
            Self::Gauche => Mouvement { dx: s - 1.0, ..m },
            Self::Droite => Mouvement { dx: 1.0 - s, ..m },
            Self::Haut => Mouvement { dy: s - 1.0, ..m },
            Self::Bas => Mouvement { dy: 1.0 - s, ..m },
            Self::Rebondit => {
                // Au départ, un petit élan suffit.
                let e = if depart { Courbe::REBOND.valeur(p) } else { elastique(p) }.max(0.0);
                Mouvement { large: e, haut: e, ..m }
            }
            Self::Zoom => {
                let e = 1.0 + (1.0 - s) * 1.5;
                Mouvement { large: e, haut: e, opacite: vite, ..m }
            }
            Self::Tourne => Mouvement { rotation: (s - 1.0) * 180.0, large: s, haut: s, opacite: vite, ..m },
            Self::Tombe if depart => Mouvement { dy: (1.0 - p).powi(2) * 1.2, ..m },
            Self::Tombe => Mouvement { dy: chute(p) - 1.0, ..m },
            Self::Balance => {
                let r = 35.0 * (1.0 - p) * (-2.0 * p).exp() * (p * 3.0 * std::f64::consts::PI).cos();
                Mouvement { rotation: r, opacite: vite, ..m }
            }
            Self::Etire => Mouvement { large: s, ..m },
            Self::Deroule => Mouvement { haut: s, ..m },
            _ => m,
        }
    }

    /// Un morceau du texte : lettre ou mot numéro `rang` parmi `total`.
    pub fn morceau(self, p: f64, rang: usize, total: usize) -> Mouvement {
        let m = Mouvement::POSE;
        if p >= 1.0 {
            return m;
        }
        let part = rang as f64 / total.max(1) as f64;
        // Chaque morceau part à son tour et prend la moitié du temps.
        let l = (p - part * 0.5) / 0.5;
        match self {
            Self::Machine => Mouvement { opacite: if p > part { 1.0 } else { 0.0 }, ..m },
            Self::Lettres => Mouvement { dy: (1.0 - Courbe::REBOND.valeur(l)) * 0.8, opacite: (l / 0.3).clamp(0.0, 1.0), ..m },
            Self::Mots => Mouvement { dy: (1.0 - Courbe::SORTIE.valeur(l)) * 0.5, opacite: (l / 0.4).clamp(0.0, 1.0), ..m },
            _ => m,
        }
    }

    /// Sans s'arrêter : `t` en secondes depuis le début du calque, `part` de 0 à 1 sur sa durée.
    pub fn sans_fin(self, t: f64, part: f64) -> Mouvement {
        let m = Mouvement::POSE;
        let onde = |periode: f64| (t / periode * std::f64::consts::TAU).sin();
        match self {
            Self::Flotte => Mouvement { dy: 0.018 * onde(2.6), ..m },
            Self::Pulse => {
                let e = 1.0 + 0.06 * onde(1.0);
                Mouvement { large: e, haut: e, ..m }
            }
            Self::Tremble => Mouvement { dx: 0.004 * onde(0.11), dy: 0.006 * onde(0.083), rotation: 1.2 * onde(0.17), ..m },
            Self::TourneSansFin => Mouvement { rotation: (t * 90.0) % 360.0, ..m },
            Self::ZoomLent => {
                let e = 1.0 + 0.2 * part;
                Mouvement { large: e, haut: e, ..m }
            }
            Self::Berce => Mouvement { rotation: 6.0 * onde(2.2), ..m },
            Self::Clignote => Mouvement { opacite: 0.6 + 0.4 * onde(0.8), ..m },
            _ => m,
        }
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

    #[test]
    fn chaque_effet_part_de_loin_et_finit_en_place() {
        for e in Effet::PASSAGES {
            for depart in [false, true] {
                assert_eq!(e.passage(1.0, depart), Mouvement::POSE);
                assert_eq!(e.morceau(1.0, 3, 4), Mouvement::POSE);
                // Juste avant la fin, aucun saut visible.
                for m in [e.passage(0.99, depart), e.morceau(0.99, 3, 4)] {
                    let ecart = [m.dx, m.dy, m.large - 1.0, m.haut - 1.0, m.rotation / 90.0, m.opacite - 1.0];
                    assert!(ecart.iter().all(|x| x.abs() < 0.06), "{e:?} {m:?}");
                }
                let m = if e.decoupe() { e.morceau(0.0, 0, 4) } else { e.passage(0.0, depart) };
                let absent = m.opacite < 0.01 || m.large < 0.01 || m.haut < 0.01 || m.dx.abs() > 0.99 || m.dy.abs() > 0.99;
                assert!(absent, "{e:?} {m:?}");
            }
        }
        for e in Effet::SANS_FIN {
            assert_ne!(e.sans_fin(0.4, 0.5), Mouvement::POSE, "{e:?}");
            assert!((0.0..=1.0).contains(&e.sans_fin(0.6, 0.5).opacite));
        }
    }
}
