//! Les effets d'un calque ou d'un titre : arriver, partir, bouger sans s'arrêter.

use crate::Courbe;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// Comment un calque arrive, comment il part, ou ce qu'il fait sans s'arrêter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effet {
    Fondu,
    Gauche,
    Droite,
    Haut,
    Bas,
    Rebondit,
    /// Petit glissé vers le haut, en fondu.
    Monte,
    /// Grandit à peine, en fondu.
    Grandit,
    Zoom,
    Tourne,
    Tombe,
    Balance,
    Etire,
    Deroule,
    /// Se retourne comme une carte.
    Pivote,
    Gelatine,
    /// Un bord droit passe et découvre le calque.
    Devoile,
    /// Sort du flou en se posant.
    Flou,
    Lettres,
    Mots,
    Machine,
    /// Machine à écrire, avec son curseur.
    Curseur,
    LettresGrandissent,
    LettresTournent,
    /// Les lettres arrivent de partout.
    Eparpille,
    /// Le premier nombre du texte monte depuis zéro.
    Compteur,
    // Sans s'arrêter.
    Flotte,
    Pulse,
    Tremble,
    TourneSansFin,
    ZoomLent,
    Berce,
    Clignote,
    Saute,
    Secoue,
    VaEtVient,
    /// Deux battements, une pause.
    Battement,
    /// Les lettres montent et descendent l'une après l'autre.
    Vague,
}

/// Où se trouve un calque par rapport à sa place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mouvement {
    /// En largeurs et hauteurs d'image. Pour un morceau de texte, en hauteurs de texte.
    pub dx: f64,
    pub dy: f64,
    /// Part du chemin jusque juste hors de l'image : -1 à gauche ou en haut, 1 à droite ou en bas.
    /// Seul le dessin connaît la taille du calque, donc la longueur de ce chemin.
    pub hors: (f64, f64),
    pub large: f64,
    pub haut: f64,
    /// En degrés.
    pub rotation: f64,
    pub opacite: f64,
    /// Bande visible, de gauche à droite, en part de la largeur du calque.
    pub bande: (f64, f64),
    /// 0 : net. 1 : le plus flou.
    pub flou: f64,
}

impl Mouvement {
    pub const POSE: Self =
        Self { dx: 0.0, dy: 0.0, hors: (0.0, 0.0), large: 1.0, haut: 1.0, rotation: 0.0, opacite: 1.0, bande: (0.0, 1.0), flou: 0.0 };

    pub fn avec(self, b: Self) -> Self {
        Self {
            dx: self.dx + b.dx,
            dy: self.dy + b.dy,
            hors: (self.hors.0 + b.hors.0, self.hors.1 + b.hors.1),
            large: self.large * b.large,
            haut: self.haut * b.haut,
            rotation: self.rotation + b.rotation,
            opacite: self.opacite * b.opacite,
            bande: (self.bande.0.max(b.bande.0), self.bande.1.min(b.bande.1)),
            flou: self.flou.max(b.flou),
        }
    }

    /// Rien à voir : transparent, écrasé, caché ou hors de l'image.
    pub fn absent(self) -> bool {
        self.opacite < 1e-3
            || self.large.min(self.haut) < 1e-3
            || self.bande.1 - self.bande.0 < 1e-3
            || self.hors.0.abs().max(self.hors.1.abs()) > 0.999
    }
}

/// Dépasse nettement l'arrivée, revient, se pose.
fn elastique(p: f64) -> f64 {
    1.0 - (-5.0 * p).exp() * (p * 3.0 * PI).cos()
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

/// Où en est le mouvement quand `p` du temps est là. Jouée à l'envers, une courbe d'arrivée finit
/// très vite : un départ lit la sienne depuis son début.
fn avancee(p: f64, depart: bool, choisie: Option<Courbe>, arriver: Courbe, partir: Courbe) -> f64 {
    if depart { 1.0 - choisie.unwrap_or(partir).valeur(1.0 - p) } else { choisie.unwrap_or(arriver).valeur(p) }
}

/// Un nombre entre -1 et 1, toujours le même pour la même lettre.
fn hasard(rang: usize, sorte: f64) -> f64 {
    let v = (rang as f64 * 12.9898 + sorte * 78.233).sin() * 43758.5453;
    v.rem_euclid(1.0) * 2.0 - 1.0
}

impl Effet {
    /// Pour arriver ou partir. À partir de `Lettres`, ils découpent un texte.
    pub const PASSAGES: [Self; 26] = [
        Self::Fondu, Self::Gauche, Self::Droite, Self::Haut, Self::Bas, Self::Rebondit, Self::Monte, Self::Grandit, Self::Zoom,
        Self::Tourne, Self::Tombe, Self::Balance, Self::Etire, Self::Deroule, Self::Pivote, Self::Gelatine, Self::Devoile, Self::Flou,
        Self::Lettres, Self::Mots, Self::Machine, Self::Curseur, Self::LettresGrandissent, Self::LettresTournent, Self::Eparpille,
        Self::Compteur,
    ];
    pub const SANS_FIN: [Self; 12] = [
        Self::Flotte, Self::Pulse, Self::Tremble, Self::TourneSansFin, Self::ZoomLent, Self::Berce, Self::Clignote, Self::Saute,
        Self::Secoue, Self::VaEtVient, Self::Battement, Self::Vague,
    ];

    /// Anime le texte morceau par morceau : sans effet sur autre chose.
    pub fn decoupe(self) -> bool {
        use Effet::*;
        matches!(self, Lettres | Mots | Machine | Curseur | LettresGrandissent | LettresTournent | Eparpille | Compteur | Vague)
    }

    /// Le calque entier. `p` va de 0 (absent) à 1 (posé). Au départ, `p` redescend.
    pub fn passage(self, p: f64, depart: bool) -> Mouvement {
        self.passage_a(p, depart, None)
    }

    /// Le même, à une vitesse choisie : `courbe` mène du départ à l'arrivée du mouvement.
    pub fn passage_a(self, p: f64, depart: bool, courbe: Option<Courbe>) -> Mouvement {
        let m = Mouvement::POSE;
        if p >= 1.0 {
            return m;
        }
        let p = p.max(0.0);
        // Jouée à l'envers, une courbe d'arrivée finit très vite : le départ a les siennes.
        let s = avancee(p, depart, courbe, Courbe::SORTIE, Courbe::DEPART);
        // Ces effets ont leur propre rythme : la vitesse choisie le presse ou le retient.
        let p = match courbe {
            Some(_) if matches!(self, Self::Rebondit | Self::Tombe | Self::Pivote | Self::Gelatine) => s.clamp(0.0, 1.0),
            _ => p,
        };
        let clair = (p / if depart { 0.6 } else { 0.35 }).min(1.0);
        match self {
            Self::Fondu => Mouvement { opacite: avancee(p, depart, courbe, Courbe::DOUCE, Courbe::DOUCE).clamp(0.0, 1.0), ..m },
            Self::Gauche => Mouvement { hors: (s - 1.0, 0.0), ..m },
            Self::Droite => Mouvement { hors: (1.0 - s, 0.0), ..m },
            Self::Haut => Mouvement { hors: (0.0, s - 1.0), ..m },
            Self::Bas => Mouvement { hors: (0.0, 1.0 - s), ..m },
            Self::Rebondit => {
                let e = if depart { 1.0 - Courbe::RECUL.valeur(1.0 - p) } else { elastique(p) }.max(0.0);
                Mouvement { large: e, haut: e, ..m }
            }
            Self::Monte => Mouvement { dy: (1.0 - s) * 0.08, opacite: clair, ..m },
            Self::Grandit => {
                let e = 0.8 + 0.2 * s;
                Mouvement { large: e, haut: e, opacite: clair, ..m }
            }
            Self::Zoom => {
                let e = 1.0 + (1.0 - s) * 1.5;
                Mouvement { large: e, haut: e, opacite: clair, ..m }
            }
            Self::Tourne => Mouvement { rotation: (s - 1.0) * 180.0, large: s, haut: s, opacite: clair, ..m },
            Self::Tombe if depart => Mouvement { hors: (0.0, (1.0 - p).powi(2)), ..m },
            Self::Tombe => Mouvement { hors: (0.0, chute(p) - 1.0), ..m },
            Self::Balance => {
                let r = if depart {
                    18.0 * (1.0 - p) * ((1.0 - p) * TAU).sin()
                } else {
                    35.0 * (1.0 - p) * (-2.0 * p).exp() * (p * 3.0 * PI).cos()
                };
                Mouvement { rotation: r, opacite: clair, ..m }
            }
            Self::Etire => Mouvement { large: s, ..m },
            Self::Deroule => Mouvement { haut: s, ..m },
            Self::Pivote => {
                // Trois quarts de tour pour arriver, un quart pour partir.
                let angle = if depart { (1.0 - s) * 0.5 } else { (1.0 - p).powf(1.5) * 1.5 };
                Mouvement { large: (angle * PI).cos().abs(), ..m }
            }
            Self::Gelatine => {
                let (e, plie) = if depart {
                    (1.0 - Courbe::RECUL.valeur(1.0 - p), 0.1 * (p * TAU).sin())
                } else {
                    (1.0 - (-9.0 * p).exp(), 0.35 * (-3.5 * p).exp() * (p * 5.0 * PI).sin())
                };
                Mouvement { large: (e * (1.0 + plie)).max(0.0), haut: (e * (1.0 - plie)).max(0.0), ..m }
            }
            Self::Devoile if depart => Mouvement { bande: (courbe.unwrap_or(Courbe::DOUCE).valeur(1.0 - p).max(0.0), 1.0), ..m },
            Self::Devoile => Mouvement { bande: (0.0, courbe.unwrap_or(Courbe::DOUCE).valeur(p).min(1.0)), ..m },
            Self::Flou => {
                let e = 1.0 + 0.08 * (1.0 - s);
                Mouvement { large: e, haut: e, opacite: (p / 0.6).min(1.0), flou: (1.0 - s).clamp(0.0, 1.0), ..m }
            }
            _ => m,
        }
    }

    /// Un morceau du texte : lettre ou mot numéro `rang` parmi `total`.
    pub fn morceau(self, p: f64, depart: bool, rang: usize, total: usize) -> Mouvement {
        self.morceau_a(p, depart, rang, total, None)
    }

    /// Le même, à une vitesse choisie.
    pub fn morceau_a(self, p: f64, depart: bool, rang: usize, total: usize, courbe: Option<Courbe>) -> Mouvement {
        let m = Mouvement::POSE;
        if p >= 1.0 {
            return m;
        }
        // Le début du texte part en premier, sauf à la machine, qui efface depuis la fin.
        let machine = matches!(self, Self::Machine | Self::Curseur);
        let tour = if depart && !machine { total.saturating_sub(rang + 1) } else { rang };
        let part = tour as f64 / total.max(1) as f64;
        // Chaque morceau part à son tour et prend la moitié du temps.
        let l = ((p - part * 0.5) / 0.5).clamp(0.0, 1.0);
        let s = avancee(l, depart, courbe, Courbe::SORTIE, Courbe::DEPART);
        let r = avancee(l, depart, courbe, Courbe::REBOND, Courbe::RECUL);
        let opacite = (l / if depart { 0.7 } else { 0.35 }).min(1.0);
        match self {
            Self::Machine | Self::Curseur => Mouvement { opacite: if p > part { 1.0 } else { 0.0 }, ..m },
            Self::Lettres => Mouvement { dy: (1.0 - r) * 0.8, opacite, ..m },
            Self::Mots => Mouvement { dy: (1.0 - s) * 0.5, opacite, ..m },
            Self::LettresGrandissent => Mouvement { large: r.max(0.0), haut: r.max(0.0), opacite, ..m },
            Self::LettresTournent => Mouvement { rotation: (s - 1.0) * 120.0, large: s, haut: s, opacite, ..m },
            Self::Eparpille => {
                let loin = 1.0 - s;
                let v = |sorte: f64| hasard(rang, sorte) * loin;
                Mouvement { dx: v(1.0) * 3.0, dy: v(2.0) * 2.5, rotation: v(3.0) * 180.0, opacite, ..m }
            }
            Self::Compteur => Mouvement { opacite: (p / 0.2).clamp(0.0, 1.0), ..m },
            _ => m,
        }
    }

    /// Sans s'arrêter : `t` en secondes depuis le début du calque, `part` de 0 à 1 sur sa durée.
    /// Tous partent de la place du calque.
    pub fn sans_fin(self, t: f64, part: f64) -> Mouvement {
        let m = Mouvement::POSE;
        let onde = |periode: f64| (t / periode * TAU).sin();
        // Un geste de `long` secondes, puis une pause jusqu'à `periode` : son avancée.
        let geste = |periode: f64, long: f64| (t % periode / long).min(1.0);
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
            // Une fois par seconde : jamais assez vite pour gêner les yeux.
            Self::Clignote => Mouvement { opacite: if t % 1.0 < 0.6 { 1.0 } else { 0.0 }, ..m },
            Self::Saute => {
                let g = geste(0.9, 0.55);
                Mouvement { dy: -0.32 * g * (1.0 - g), ..m }
            }
            Self::Secoue => {
                let g = geste(1.6, 0.6);
                let va = (g * 4.0 * TAU).sin() * (1.0 - g);
                Mouvement { dx: 0.012 * va, rotation: 6.0 * va, ..m }
            }
            Self::VaEtVient => Mouvement { dx: 0.06 * onde(2.6), ..m },
            Self::Battement => {
                let bosse = |centre: f64| (-((t % 1.2 - centre) / 0.055).powi(2)).exp();
                let e = 1.0 + 0.14 * bosse(0.17) + 0.09 * bosse(0.42);
                Mouvement { large: e, haut: e, ..m }
            }
            _ => m,
        }
    }

    /// Sans s'arrêter, pour la lettre numéro `rang`.
    pub fn lettre_sans_fin(self, t: f64, rang: usize) -> Mouvement {
        let m = Mouvement::POSE;
        if self != Self::Vague {
            return m;
        }
        // Prend de l'ampleur au début : aucune lettre ne saute.
        Mouvement { dy: -0.16 * (t / 0.5).min(1.0) * ((t / 1.5 - rang as f64 * 0.09) * TAU).sin(), ..m }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ecarts(m: Mouvement, n: Mouvement) -> [f64; 9] {
        [m.dx - n.dx, m.dy - n.dy, m.hors.0 - n.hors.0, m.hors.1 - n.hors.1, m.large - n.large, m.haut - n.haut,
            (m.rotation - n.rotation) / 180.0, m.opacite - n.opacite, (m.bande.1 - m.bande.0) - (n.bande.1 - n.bande.0)]
    }

    #[test]
    fn chaque_effet_part_de_rien_et_finit_en_place() {
        for e in Effet::PASSAGES {
            for depart in [false, true] {
                assert_eq!(e.passage(1.0, depart), Mouvement::POSE);
                assert_eq!(e.morceau(1.0, depart, 3, 4), Mouvement::POSE);
                let rien = |rang| e.passage(0.0, depart).absent() || e.morceau(0.0, depart, rang, 4).absent();
                assert!((0..4).all(rien), "{e:?} {depart}");
                if matches!(e, Effet::Machine | Effet::Curseur) {
                    continue;
                }
                // Juste avant la fin, aucun saut visible.
                for m in [e.passage(0.99, depart), e.morceau(0.99, depart, 3, 4)] {
                    assert!(ecarts(m, Mouvement::POSE).iter().all(|x| x.abs() < 0.06), "{e:?} {depart} {m:?}");
                }
            }
        }
    }

    #[test]
    fn un_depart_est_regulier_d_une_image_a_l_autre() {
        // Douze images : la durée normale d'une sortie.
        let images = 12;
        for e in Effet::PASSAGES.into_iter().filter(|e| !e.decoupe()) {
            for i in 0..images {
                let [a, b] = [i, i + 1].map(|i| e.passage(1.0 - f64::from(i) / f64::from(images), true));
                let saut = ecarts(a, b).into_iter().map(f64::abs).fold(0.0, f64::max);
                assert!(saut < 0.26, "{e:?}, image {i} : {saut}");
            }
        }
    }

    #[test]
    fn une_vitesse_choisie_garde_le_depart_et_l_arrivee() {
        for e in Effet::PASSAGES {
            for c in [Courbe::DROITE, Courbe::ENTREE, Courbe::REBOND, Courbe::ELAN] {
                for depart in [false, true] {
                    assert_eq!(e.passage_a(1.0, depart, Some(c)), Mouvement::POSE);
                    assert!((0..4).all(|i| e.passage_a(0.0, depart, Some(c)).absent() || e.morceau_a(0.0, depart, i, 4, Some(c)).absent()), "{e:?} {depart}");
                }
            }
        }
        let a = |c| Effet::Gauche.passage_a(0.5, false, c).hors.0;
        assert!((a(Some(Courbe::DROITE)) + 0.5).abs() < 1e-6 && a(None) > -0.1 && a(Some(Courbe::ENTREE)) < -0.8);
        assert!(Effet::Gauche.passage_a(0.8, false, Some(Courbe::REBOND)).hors.0 > 0.0, "il dépasse, puis revient");
    }

    #[test]
    fn le_rebond_se_voit() {
        let sommet = (0..=18).map(|i| Effet::Rebondit.passage(f64::from(i) / 18.0, false).large).fold(0.0, f64::max);
        assert!((1.15..1.3).contains(&sommet), "{sommet}");
    }

    #[test]
    fn un_effet_continu_part_en_place_et_bouge() {
        let tout = |e: Effet, t: f64| e.sans_fin(t, t / 5.0).avec(e.lettre_sans_fin(t, 2));
        for e in Effet::SANS_FIN {
            let depart = ecarts(tout(e, 0.0), Mouvement::POSE);
            assert!(depart.iter().all(|x| x.abs() < 1e-3), "{e:?} {depart:?}");
            assert!((0..90).any(|i| ecarts(tout(e, f64::from(i) / 30.0), Mouvement::POSE).iter().any(|x| x.abs() > 1e-3)), "{e:?}");
            assert!((0..90).all(|i| (0.0..=1.0).contains(&tout(e, f64::from(i) / 30.0).opacite)));
        }
        assert_eq!([0.0, 0.5, 0.7, 1.1].map(|t| Effet::Clignote.sans_fin(t, 0.0).opacite), [1.0, 1.0, 0.0, 1.0]);
    }
}
