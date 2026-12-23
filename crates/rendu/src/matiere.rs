//! Lumière et matière : ce qui se dessine d'abord à part, en petit, puis se floute et se repose sur
//! l'image. Un flou n'a pas de détail : le calculer sur une image réduite ne se voit pas, et coûte
//! de quatre à deux cent cinquante fois moins.

use vello_cpu::peniko::color::{AlphaColor, Srgb};
use vello_cpu::{Pixmap, RasterizerSettings, RenderContext, RenderMode, Resources, TargetInit};

/// Réductions possibles : 2, 4, 8 et 16 fois.
pub const REDUCTIONS: usize = 4;

/// Une petite image à part, avec une marge : le flou a besoin de ce qui est juste hors de l'image.
pub struct Toile {
    pub contexte: RenderContext,
    pub ressources: Resources,
}

/// Marge autour de l'image, en pixels de l'image.
pub fn marge(cote: u16) -> u16 {
    (cote / 8).next_multiple_of(16)
}

impl Toile {
    pub fn nouvelle((l, h): (u16, u16), reduction: usize) -> Self {
        let m = 2 * marge(l.min(h));
        let petit = |v: u16| (v + m).div_ceil(1 << reduction);
        Self { contexte: RenderContext::new(petit(l), petit(h)), ressources: Resources::new() }
    }

    /// `fin` : additionne sans arrondir les couleurs, plus lentement.
    pub fn peindre(&mut self, fin: bool) -> Pixmap {
        self.contexte.flush();
        let mut image = Pixmap::new(self.contexte.width(), self.contexte.height());
        self.contexte.render_with(
            image.as_mut(),
            &mut self.ressources,
            RasterizerSettings {
                render_mode: if fin { RenderMode::OptimizeQuality } else { RenderMode::OptimizeSpeed },
                target_init: TargetInit::Clear(AlphaColor::<Srgb>::TRANSPARENT),
                ..Default::default()
            },
        );
        image
    }
}

/// Combien réduire pour un flou de `rayon` pixels : il en reste entre 1,5 et 3, assez pour être lisse.
pub fn reduction(rayon: f64) -> usize {
    ((rayon / 1.5).max(1.0).log2().floor() as usize).clamp(1, REDUCTIONS)
}

/// Rectangle de l'image où il y a quelque chose : gauche, haut, droite et bas, ces deux-là exclus.
pub fn occupe(image: &Pixmap) -> Option<[usize; 4]> {
    let l = usize::from(image.width());
    let mut r = [usize::MAX, usize::MAX, 0, 0];
    for (y, ligne) in image.data_as_u8_slice().chunks_exact(l * 4).enumerate() {
        let pixels = ligne.as_chunks::<4>().0;
        let Some(g) = pixels.iter().position(|p| p[3] != 0) else { continue };
        let d = pixels.iter().rposition(|p| p[3] != 0).unwrap_or(g) + 1;
        r = [r[0].min(g), r[1].min(y), r[2].max(d), y + 1];
    }
    (r[2] > 0).then_some(r)
}

/// Floute l'image sur place. `zone` est ce qui est occupé ; rend ce qui l'est après.
pub fn flouter(image: &mut Pixmap, [g, h, d, b]: [usize; 4], rayon: f64) -> [usize; 4] {
    if rayon < 0.25 {
        return [g, h, d, b];
    }
    let portee = ((rayon * 2.5).ceil() as usize).max(1);
    // Une cloche, dont la somme fait 256 tout juste : un aplat garde sa couleur.
    let brute: Vec<f64> = (0..=portee).map(|i| (-(i as f64).powi(2) / (2.0 * rayon * rayon)).exp()).collect();
    let somme = brute[0] + 2.0 * brute[1..].iter().sum::<f64>();
    let mut poids: Vec<u16> = brute.iter().map(|p| (p / somme * 256.0).round() as u16).collect();
    poids[0] = 256 - 2 * poids[1..].iter().sum::<u16>();

    let (l, haut) = (usize::from(image.width()), usize::from(image.height()));
    let (g2, d2) = (g.saturating_sub(portee), (d + portee).min(l));
    let (h2, b2) = (h.saturating_sub(portee), (b + portee).min(haut));
    let large = (d2 - g2) * 4;
    let pixels = image.data_as_u8_slice_mut();
    let mut cumul = vec![0_u16; large];
    // En large : chaque ligne, avec un peu de vide de chaque côté.
    let mut tampon = vec![0_u8; large + 8 * portee];
    let mut milieu = vec![0_u8; large * (b - h)];
    for (y, sortie) in (h..b).zip(milieu.chunks_exact_mut(large)) {
        tampon[4 * portee..][..large].copy_from_slice(&pixels[(y * l + g2) * 4..][..large]);
        cumul.fill(128);
        for (i, p) in poids.iter().enumerate() {
            ajouter(&mut cumul, &tampon[4 * (portee - i)..][..large], *p);
            if i > 0 {
                ajouter(&mut cumul, &tampon[4 * (portee + i)..][..large], *p);
            }
        }
        ecrire(sortie, &cumul);
    }
    // En haut : des lignes entières à la fois.
    for y in h2..b2 {
        cumul.fill(128);
        for (i, p) in poids.iter().enumerate() {
            let mut ligne = |v: Option<usize>| {
                if let Some(v) = v.filter(|v| (h..b).contains(v)) {
                    ajouter(&mut cumul, &milieu[(v - h) * large..][..large], *p);
                }
            };
            ligne(y.checked_sub(i));
            if i > 0 {
                ligne(Some(y + i));
            }
        }
        ecrire(&mut pixels[(y * l + g2) * 4..][..large], &cumul);
    }
    [g2, h2, d2, b2]
}

fn ajouter(cumul: &mut [u16], ligne: &[u8], poids: u16) {
    // 256 fois 255, plus l'arrondi : tient dans 16 bits.
    for (c, v) in cumul.iter_mut().zip(ligne) {
        *c += u16::from(*v) * poids;
    }
}

fn ecrire(sortie: &mut [u8], cumul: &[u16]) {
    for (s, c) in sortie.iter_mut().zip(cumul) {
        *s = (c >> 8) as u8;
    }
}

/// Garde la forme, change la couleur : une ombre.
pub fn teinter(image: &mut Pixmap, [r, v, b]: [u8; 3]) {
    for p in image.data_as_u8_slice_mut().as_chunks_mut::<4>().0 {
        let a = u16::from(p[3]);
        let part = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
        *p = [part(r), part(v), part(b), p[3]];
    }
}

/// Rend une lumière plus dense, `fois` 16 fois, sans dépasser l'opaque.
pub fn renforcer(image: &mut Pixmap, fois: u16) {
    for p in image.data_as_u8_slice_mut().as_chunks_mut::<4>().0 {
        // La plus forte des quatre valeurs est la transparence : elle fixe la limite, la teinte reste.
        let a = u16::from(p[3]).max(1);
        let f = fois.min(255 * 16 / a);
        *p = p.map(|v| ((u16::from(v) * f) >> 4) as u8);
    }
}

/// Grain de film. Une seule plaque, posée à un endroit différent toutes les deux images.
pub struct Grain {
    /// Ce qu'on ajoute, puis ce qu'on enlève à chaque point.
    plus: Vec<u8>,
    moins: Vec<u8>,
    reglage: (u8, usize),
}

/// Côté de la plaque, en points.
const PLAQUE: usize = 256;

fn melange(graine: &mut u32) -> u32 {
    *graine ^= *graine << 13;
    *graine ^= *graine >> 17;
    *graine ^= *graine << 5;
    *graine
}

impl Grain {
    /// `force` de 0 à 255. `point` : taille d'un grain en pixels, pour que l'export ressemble à l'aperçu.
    pub fn nouveau(force: u8, point: usize) -> Self {
        let mut graine = 0x2545_f491;
        let hasard: Vec<i32> = (0..PLAQUE * PLAQUE).map(|_| {
            // Quatre tirages : beaucoup de petits écarts, peu de grands.
            let n = melange(&mut graine);
            let somme: i32 = n.to_le_bytes().iter().map(|v| i32::from(*v) - 127).sum();
            somme * i32::from(force) / (255 * 10)
        }).collect();
        let cote = PLAQUE * point;
        let (mut plus, mut moins) = (Vec::with_capacity(cote * cote * 4), Vec::with_capacity(cote * cote * 4));
        for y in 0..cote {
            for x in 0..cote {
                let v = hasard[y / point * PLAQUE + x / point];
                plus.extend([v.max(0) as u8, v.max(0) as u8, v.max(0) as u8, 0]);
                moins.extend([(-v).max(0) as u8, (-v).max(0) as u8, (-v).max(0) as u8, 0]);
            }
        }
        Self { plus, moins, reglage: (force, point) }
    }

    pub fn va(&self, force: u8, point: usize) -> bool {
        self.reglage == (force, point)
    }

    pub fn poser(&self, image: &mut [u8], largeur: usize, n: u32) {
        let cote = PLAQUE * self.reglage.1;
        let mut graine = (n / 2).wrapping_mul(0x9e37_79b9) | 1;
        let (dx, dy) = (melange(&mut graine) as usize % cote, melange(&mut graine) as usize % cote);
        for (y, ligne) in image.chunks_exact_mut(largeur * 4).enumerate() {
            let rang = (y + dy) % cote * cote * 4;
            let (plus, moins) = (&self.plus[rang..][..cote * 4], &self.moins[rang..][..cote * 4]);
            let mut x = dx;
            let mut reste = ligne;
            while !reste.is_empty() {
                let long = ((cote - x) * 4).min(reste.len());
                let (morceau, suite) = reste.split_at_mut(long);
                for ((v, p), m) in morceau.iter_mut().zip(&plus[x * 4..]).zip(&moins[x * 4..]) {
                    *v = v.saturating_add(*p).saturating_sub(*m);
                }
                (reste, x) = (suite, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_flou_etale_sans_perdre_de_lumiere() {
        let mut i = Pixmap::new(64, 48);
        for y in 16..32 {
            for x in 24..40 {
                i.data_as_u8_slice_mut()[(y * 64 + x) * 4..][..4].copy_from_slice(&[200, 100, 0, 255]);
            }
        }
        let somme = |i: &Pixmap| i.data_as_u8_slice().as_chunks::<4>().0.iter().map(|p| u32::from(p[3])).sum::<u32>();
        let avant = somme(&i);
        let zone = occupe(&i).unwrap();
        assert_eq!(zone, [24, 16, 40, 32]);
        let apres = flouter(&mut i, zone, 2.5);
        assert!(apres[0] < 24 && apres[3] > 32 && occupe(&i).unwrap()[0] >= apres[0]);
        assert!(somme(&i).abs_diff(avant) < avant / 50, "{} {avant}", somme(&i));
        let point = |i: &Pixmap, x: usize, y: usize| i.data_as_u8_slice()[(y * 64 + x) * 4 + 3];
        assert_eq!(point(&i, 31, 23), 255, "le milieu reste plein");
        assert!((110..150).contains(&point(&i, 24, 23)) && point(&i, 21, 23) > 0);
        assert!(occupe(&Pixmap::new(8, 8)).is_none());
        // Tout au bord, rien ne déborde.
        flouter(&mut i, [0, 0, 64, 48], 9.0);
        teinter(&mut i, [0, 0, 0]);
        assert!(i.data_as_u8_slice().as_chunks::<4>().0.iter().all(|p| p[0] == 0));
    }

    #[test]
    fn le_grain_garde_la_lumiere_et_change_avec_le_temps() {
        for point in [1, 2] {
            let g = Grain::nouveau(120, point);
            let a = |n| { let mut i = [100, 120, 140, 255].repeat(700 * 300); g.poser(&mut i, 700, n); i };
            let (un, deux) = (a(0), a(2));
            let moyenne = un.iter().step_by(4).map(|v| f64::from(*v)).sum::<f64>() / (700.0 * 300.0);
            assert!((moyenne - 100.0).abs() < 1.0, "{moyenne}");
            assert!(un != deux && un == a(1) && un.iter().skip(3).step_by(4).all(|v| *v == 255));
        }
    }
}
