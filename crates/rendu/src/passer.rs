//! Les couleurs d'un clip et son passage au suivant, pixel par pixel, sans carte graphique.

use super::{agrandir, eclairer, meler};
use projet::{Filtre, Transition};

/// Donne à une image les couleurs d'un filtre, et sa lumière, en un seul passage.
pub fn filtrer(image: &mut [u8], filtre: Filtre, lumiere: f32) {
    // En 4096e : des entiers vont bien plus vite, et l'écart ne se voit pas.
    let [r, v, b] = filtre.matrice().map(|l| l.map(|x| (x * lumiere * 4096.0).round() as i32));
    for p in image.as_chunks_mut::<4>().0 {
        let [x, y, z] = [p[0], p[1], p[2]].map(i32::from);
        let neuf = |l: [i32; 4]| ((l[0] * x + l[1] * y + l[2] * z + l[3] + 2048) >> 12).clamp(0, 255) as u8;
        (p[0], p[1], p[2]) = (neuf(r), neuf(v), neuf(b));
    }
}

/// Passe d'`image`, le clip d'avant, à `dessus`, le suivant. `part` va de 0 à 1.
pub fn passer(image: &mut Vec<u8>, dessus: &[u8], largeur: usize, transition: Transition, part: f32) {
    let part = part.clamp(0.0, 1.0);
    let pas = largeur * 4;
    let hauteur = image.len() / pas;
    // Il part et s'arrête en douceur.
    let doux = part * part * (3.0 - 2.0 * part);
    let avance = |long: usize| (long as f32 * doux).round() as usize;
    match transition {
        Transition::Fondu => meler(image, dessus, part),
        Transition::Glisse => {
            let d = avance(largeur) * 4;
            for (l, neuve) in image.chunks_exact_mut(pas).zip(dessus.chunks_exact(pas)) {
                l.copy_within(d.., 0);
                l[pas - d..].copy_from_slice(&neuve[..d]);
            }
        }
        Transition::Monte => {
            let d = avance(hauteur) * pas;
            let reste = image.len() - d;
            image.copy_within(d.., 0);
            image[reste..].copy_from_slice(&dessus[..d]);
        }
        Transition::Volet => {
            let d = avance(largeur) * 4;
            for (l, neuve) in image.chunks_exact_mut(pas).zip(dessus.chunks_exact(pas)) {
                l[..d].copy_from_slice(&neuve[..d]);
            }
        }
        Transition::Rond => {
            let (cx, cy) = (largeur as f32 / 2.0, hauteur as f32 / 2.0);
            let r = cx.hypot(cy) * doux;
            for (y, (l, neuve)) in image.chunks_exact_mut(pas).zip(dessus.chunks_exact(pas)).enumerate() {
                let demi = (r * r - (y as f32 + 0.5 - cy).powi(2)).max(0.0).sqrt();
                let (a, b) = ((cx - demi).max(0.0).round() as usize * 4, (cx + demi).min(largeur as f32).round() as usize * 4);
                l[a..b].copy_from_slice(&neuve[a..b]);
            }
        }
        Transition::Zoom => {
            *image = agrandir(image, largeur, 1.0 + 0.6 * doux);
            meler(image, dessus, doux);
        }
        Transition::Noir if part < 0.5 => eclairer(image, 1.0 - 2.0 * part),
        Transition::Noir => {
            image.copy_from_slice(dessus);
            eclairer(image, 2.0 * part - 1.0);
        }
        Transition::Blanc => {
            if part >= 0.5 {
                image.copy_from_slice(dessus);
            }
            let k = ((1.0 - (2.0 * part - 1.0).abs()) * 256.0).round() as u16;
            for v in image.iter_mut() {
                *v = ((u16::from(*v) * (256 - k) + 255 * k + 128) >> 8) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::StyleFiltre;

    const L: usize = 64;
    const H: usize = 36;

    fn image(f: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        (0..L * H).flat_map(|i| { let [r, v, b] = f(i % L, i / L); [r, v, b, 255] }).collect()
    }

    #[test]
    fn chaque_transition_part_du_premier_clip_et_finit_sur_le_second() {
        let a = image(|x, y| [x as u8 * 3, y as u8 * 5, 40]);
        let b = image(|x, y| [200, x as u8 * 2, y as u8 * 7]);
        let mut milieux = vec![];
        for t in Transition::TOUTES {
            let vue = |part| {
                let mut i = a.clone();
                passer(&mut i, &b, L, t, part);
                assert!(i.len() == a.len() && i.as_chunks::<4>().0.iter().all(|p| p[3] == 255), "{t:?} {part}");
                i
            };
            assert!(vue(0.0) == a && vue(1.0) == b, "{t:?}");
            let m = vue(0.4);
            assert!(m != a && m != b && !milieux.contains(&m), "{t:?}");
            milieux.push(m);
        }
        // Le volet et le rond découvrent le second sans le bouger.
        let point = |i: &[u8], x: usize, y: usize| i[(y * L + x) * 4..][..4].to_vec();
        assert_eq!((point(&milieux[3], 2, 9), point(&milieux[3], 60, 9)), (point(&b, 2, 9), point(&a, 60, 9)));
        assert_eq!((point(&milieux[4], 32, 18), point(&milieux[4], 1, 1)), (point(&b, 32, 18), point(&a, 1, 1)));
    }

    #[test]
    fn les_filtres_changent_les_couleurs_et_gardent_la_lumiere_du_clip() {
        let base = image(|x, y| [x as u8 * 4, y as u8 * 7, 120]);
        let mut vues = vec![];
        for style in StyleFiltre::TOUS {
            let vue = |force, lumiere| {
                let mut i = base.clone();
                filtrer(&mut i, Filtre { style, force }, lumiere);
                i
            };
            assert_eq!(vue(0.0, 1.0), base, "{style:?}");
            let mut eclairee = base.clone();
            eclairer(&mut eclairee, 0.7);
            assert!(vue(0.0, 0.7).iter().zip(&eclairee).all(|(a, b)| a.abs_diff(*b) <= 1));
            let v = vue(1.0, 1.0);
            assert!(v != base && vue(0.5, 1.0) != v && !vues.contains(&v), "{style:?}");
            assert!(v.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
            if style == StyleFiltre::NoirEtBlanc {
                assert!(v.as_chunks::<4>().0.iter().all(|p| p[0] == p[1] && p[1] == p[2]));
            }
            vues.push(v);
        }
    }
}
