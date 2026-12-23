//! De quoi fabriquer un son : hasard répétable, filtre, sons de base, réverbération, finition.

use std::f32::consts::TAU;

pub const FREQUENCE: usize = 48_000;
/// Instants dans une image du film. Un son en compte toujours un nombre entier.
pub const PAR_IMAGE: usize = FREQUENCE / projet::IMAGES_PAR_SECONDE as usize;
/// Plus court, un son ne se laisserait ni importer, ni attraper à la souris.
pub const IMAGES_MIN: usize = projet::DUREE_MIN as usize + 1;
/// Sommet permis à la force normale. À la force la plus grande (1,5), il reste sous 1.
const SOMMET: f32 = 0.6;
/// Force visée à l'oreille, sur les 50 ms les plus fortes.
const NIVEAU: f32 = 0.16;

pub type Son = Vec<f32>;

/// Filtre à trois sorties, stable même quand sa fréquence bouge sans arrêt.
#[derive(Default)]
pub struct Filtre(f32, f32);

impl Filtre {
    /// Rend les graves, la bande autour de `f`, et les aigus.
    pub fn passe(&mut self, x: f32, f: f32, q: f32) -> [f32; 3] {
        let g = (TAU / 2.0 * f.clamp(10.0, 21_000.0) / FREQUENCE as f32).tan();
        let k = 1.0 / q;
        let a = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.1;
        let bande = a * self.0 + a * g * v3;
        let bas = self.1 + a * g * self.0 + a * g * g * v3;
        (self.0, self.1) = (2.0 * bande - self.0, 2.0 * bas - self.1);
        [bas, k * bande, x - k * bande - bas]
    }
}

/// Ce que chaque son reçoit : la hauteur et la durée voulues, et son hasard à lui.
pub struct Atelier {
    pub h: f32,
    pub d: f32,
    graine: u64,
}

impl Atelier {
    pub fn nouveau(cle: &str, variante: u32, h: f32, d: f32) -> Self {
        let graine = cle.bytes().chain(variante.to_le_bytes()).fold(0xcbf2_9ce4_8422_2325, |g: u64, o| (g ^ u64::from(o)).wrapping_mul(0x100_0000_01b3));
        let mut a = Self { h, d, graine };
        // La première version est à la hauteur annoncée ; les autres s'en écartent un peu.
        if variante > 0 {
            a.h *= a.entre(0.88, 1.14);
            a.d *= a.entre(0.9, 1.12);
        }
        a
    }

    pub fn entre(&mut self, a: f32, b: f32) -> f32 {
        // SplitMix64.
        self.graine = self.graine.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.graine;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        a + (b - a) * ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// De l'air qui passe : du bruit filtré, qui s'ouvre jusqu'à `pic` (de 0 à 1) puis se referme.
    pub fn vent(&mut self, v: &mut Son, debut: f32, duree: f32, pic: f32, (f0, f1): (f32, f32), force: f32) {
        let (mut fin, mut gros) = (Filtre::default(), Filtre::default());
        let (vitesse, phase) = (self.entre(5.0, 9.0), self.entre(0.0, TAU));
        couche(v, debut, duree, |t| {
            let u = t / duree;
            let x = if u < pic { u / pic } else { (1.0 - u) / (1.0 - pic) };
            let e = (0.5 - 0.5 * (x.clamp(0.0, 1.0) * TAU / 2.0).cos()).powf(1.3);
            let f = f0 * (f1 / f0).powf(e) * (1.0 + 0.06 * (vitesse * TAU * t + phase).sin());
            let b = self.entre(-1.0, 1.0);
            force * e * (fin.passe(b, f, 1.2)[1] + 0.7 * gros.passe(b, f * 0.45, 0.8)[1])
        });
    }

    /// Un éclat de bruit autour de `f`, qui s'éteint en `chute` secondes.
    pub fn eclat(&mut self, v: &mut Son, debut: f32, f: f32, q: f32, chute: f32, force: f32) {
        let mut filtre = Filtre::default();
        couche(v, debut, chute * 7.0, |t| force * (-t / chute).exp() * filtre.passe(self.entre(-1.0, 1.0), f, q)[1]);
    }
}

/// Ajoute à `v` un son décrit instant par instant, en secondes depuis `debut`.
pub fn couche(v: &mut Son, debut: f32, duree: f32, mut f: impl FnMut(f32) -> f32) {
    let (d, n) = ((debut * FREQUENCE as f32) as usize, (duree * FREQUENCE as f32) as usize);
    if v.len() < d + n {
        v.resize(d + n, 0.0);
    }
    for (i, s) in v[d..d + n].iter_mut().enumerate() {
        *s += f(i as f32 / FREQUENCE as f32);
    }
}

/// Un oscillateur dont la fréquence bouge : `f(t)` rend la fréquence et la force.
pub fn onde(v: &mut Son, debut: f32, duree: f32, forme: fn(f32) -> f32, mut f: impl FnMut(f32) -> (f32, f32)) {
    let mut tour = 0.0_f32;
    couche(v, debut, duree, |t| {
        let (freq, force) = f(t);
        let s = forme(tour) * force;
        tour = (tour + freq / FREQUENCE as f32).fract();
        s
    });
}

/// Formes d'onde, pour un tour de 0 à 1.
pub fn rond(tour: f32) -> f32 {
    (tour * TAU).sin()
}
/// Un peu plus de corps qu'un son pur, sans agacer.
pub fn doux(tour: f32) -> f32 {
    rond(tour) + 0.3 * rond(tour * 2.0) + 0.12 * rond(tour * 3.0)
}
/// Riche, comme une corde frottée.
pub fn corde(tour: f32) -> f32 {
    (1..=7).map(|k| rond(tour * k as f32) / k as f32).sum()
}

/// Une matière frappée : un son pur qui s'éteint en `chute` secondes.
pub fn frappe(v: &mut Son, debut: f32, freq: f32, chute: f32, force: f32) {
    onde(v, debut, chute * 7.0, rond, |t| (freq, force * (t / 0.0008).min(1.0) * (-t / chute).exp()));
}

/// Une petite cloche.
pub fn cloche(v: &mut Son, debut: f32, freq: f32, chute: f32, force: f32) {
    for (k, part, vie) in [(1.0, 1.0, 1.0), (2.0, 0.35, 0.6), (3.01, 0.18, 0.35), (4.17, 0.08, 0.2)] {
        frappe(v, debut, freq * k, chute * vie, force * part);
    }
}

/// Une petite salle. `duree` : le temps que l'écho met à disparaître.
pub fn salle(v: &mut Son, part: f32, duree: f32) {
    let sec = v.clone();
    v.resize(sec.len() + (duree * FREQUENCE as f32) as usize, 0.0);
    let mut echo = vec![0.0; v.len()];
    for retard in [1427_usize, 1781, 1973, 2099] {
        let (mut ligne, mut voile) = (vec![0.0_f32; retard], 0.0);
        let garde = 0.001_f32.powf(retard as f32 / FREQUENCE as f32 / duree);
        for (i, e) in echo.iter_mut().enumerate() {
            let sort = ligne[i % retard];
            // Chaque tour perd un peu d'aigus, comme dans une vraie pièce.
            voile += 0.6 * (sort - voile);
            ligne[i % retard] = sec.get(i).copied().unwrap_or(0.0) + voile * garde;
            *e += sort * 0.25;
        }
    }
    for retard in [241_usize, 83] {
        let mut ligne = vec![0.0_f32; retard];
        for (i, e) in echo.iter_mut().enumerate() {
            let garde = ligne[i % retard];
            let x = *e + 0.7 * garde;
            ligne[i % retard] = x;
            *e = garde - 0.7 * x;
        }
    }
    v.iter_mut().zip(echo).for_each(|(s, e)| *s += part * e);
}

/// Force entendue des 50 ms les plus fortes : l'oreille entend mal les graves et bien les aigus.
pub fn niveau(v: &[f32]) -> f32 {
    const FENETRE: usize = FREQUENCE / 20;
    let (mut grave, mut aigu) = (Filtre::default(), Filtre::default());
    let carres: Vec<f32> = v.iter().map(|s| {
        let s = grave.passe(*s, 60.0, 0.7)[2];
        (s + 0.6 * aigu.passe(s, 1500.0, 0.7)[2]).powi(2)
    }).collect();
    (0..carres.len()).step_by(FENETRE / 4)
        .map(|i| carres[i..carres.len().min(i + FENETRE)].iter().sum::<f32>() / FENETRE as f32)
        .fold(0.0, f32::max).sqrt()
}

/// Coupe le silence, égalise la force, adoucit les bords, et finit sur une image entière.
pub fn finir(mut v: Son, force: f32) -> Son {
    let (mut grave, mut voile) = (Filtre::default(), Filtre::default());
    // Un son doux est aussi moins brillant.
    let clarte = (14_000.0 * force * force).min(20_000.0);
    for s in &mut v {
        *s = voile.passe(grave.passe(*s, 25.0, 0.7)[2], clarte, 0.6)[0];
    }
    let sommet = |v: &[f32]| v.iter().fold(0.0_f32, |a, s| a.max(s.abs()));
    let seuil = sommet(&v) * 0.001;
    v.truncate(v.iter().rposition(|s| s.abs() > seuil).map_or(0, |i| i + 1));
    let (entree, sortie) = ((FREQUENCE / 1000).min(v.len()), (FREQUENCE / 50).min(v.len()));
    let fin = v.len();
    let bord = |x: f32| 0.5 - 0.5 * (x * TAU / 2.0).cos();
    for i in 0..entree {
        v[i] *= bord(i as f32 / entree as f32);
    }
    for i in 0..sortie {
        v[fin - 1 - i] *= bord(i as f32 / sortie as f32);
    }
    let gain = force * (NIVEAU / niveau(&v).max(1e-9)).min(SOMMET / sommet(&v).max(1e-9));
    v.iter_mut().for_each(|s| *s *= gain);
    v.resize(v.len().next_multiple_of(PAR_IMAGE).max(IMAGES_MIN * PAR_IMAGE), 0.0);
    v
}
