//! Les autocollants animés : des dessins de Studio, en tracés, dans une boîte de 100 sur 100 centrée sur zéro.
//! La couleur du calque est celle du dessin ; un bord blanc le détache de n'importe quelle vidéo.

use projet::Forme;
use vello_cpu::kurbo::Affine;

/// Épaisseur du bord blanc.
pub const BORD: f64 = 5.0;

#[derive(Clone, Copy)]
pub enum Teinte {
    /// Celle du calque.
    Corps,
    Clair,
    Fixe([u8; 3]),
}
use Teinte::{Clair, Corps, Fixe};

const ENCRE: Teinte = Fixe([23, 24, 28]);
const BLANC: Teinte = Fixe([255, 255, 255]);
const VIF: Teinte = Fixe([242, 84, 45]);

const DISQUE: &str = "M-44,0A44,44,0,1,1,44,0A44,44,0,1,1,-44,0Z";

type Morceau = (Affine, &'static str, Teinte);

/// Les morceaux du dessin, du dessous au dessus, `t` secondes après son arrivée. `None` : ce n'est pas un autocollant.
pub fn morceaux(forme: Forme, t: f64) -> Option<Vec<Morceau>> {
    // Va de -1 à 1 et revient en `periode` secondes.
    let onde = |periode: f64| (t / periode * std::f64::consts::TAU).sin();
    let autour = |degres: f64, x: f64, y: f64| Affine::rotate_about(degres.to_radians(), (x, y));
    let grandir = |x: f64, y: f64, (cx, cy): (f64, f64)| Affine::translate((cx, cy)) * Affine::scale_non_uniform(x, y) * Affine::translate((-cx, -cy));
    let ensemble = |place: Affine, morceaux: &[(&'static str, Teinte)]| -> Vec<Morceau> { morceaux.iter().map(|(d, c)| (place, *d, *c)).collect() };
    Some(match forme {
        Forme::Sourire => {
            let tete = autour(6.0 * onde(2.0), 0.0, 0.0);
            // Un clin d'œil des deux yeux, toutes les deux secondes et demie.
            let ferme = 1.0 - ((t + 1.5) % 2.5 - 0.1).abs() * 10.0;
            let yeux = tete * grandir(1.0, 1.0 - 0.9 * ferme.max(0.0), (0.0, -12.0));
            vec![
                (tete, DISQUE, Corps),
                (yeux, "M-21.5,-12A5.5,8.5,0,1,1,-10.5,-12A5.5,8.5,0,1,1,-21.5,-12Z", ENCRE),
                (yeux, "M10.5,-12A5.5,8.5,0,1,1,21.5,-12A5.5,8.5,0,1,1,10.5,-12Z", ENCRE),
                (tete, "M-26,8Q0,16,26,8Q23,33,0,33Q-23,33,-26,8Z", ENCRE),
                (tete, "M-13,27Q0,17,13,27Q7,33,0,33Q-7,33,-13,27Z", VIF),
            ]
        }
        Forme::Feu => {
            // Le bas ne bouge pas : la flamme s'étire et penche.
            let flamme = |p: f64, q: f64| Affine::translate((0.0, 45.0)) * Affine::skew(0.09 * onde(p), 0.0) * Affine::scale_non_uniform(1.0, 0.96 + 0.04 * onde(q)) * Affine::translate((0.0, -45.0));
            vec![
                (flamme(0.8, 0.5), "M2,-45C8,-28,33,-14,33,14C33,33,18,45,0,45C-18,45,-33,33,-33,14C-33,0,-25,-9,-19,-20C-15,-14,-13,-10,-8,-8C-9,-22,-6,-36,2,-45Z", Corps),
                (flamme(0.6, 0.4), "M3,-6C6,6,17,10,17,25C17,37,9,45,0,45C-9,45,-17,37,-17,26C-17,17,-11,13,-8,6C-5,9,-3,11,-1,12C-2,5,-1,-1,3,-6Z", Clair),
            ]
        }
        Forme::Eclair => {
            // Deux coups brefs, puis une pause.
            let coup = |debut: f64| (1.0 - ((t % 1.4 - debut) / 0.1).abs()).max(0.0);
            let force = coup(0.1).max(coup(0.35));
            ensemble(autour(-5.0 * force, 0.0, 0.0) * Affine::scale(0.92 + 0.08 * force), &[("M10,-45L-28,8L-5,8L-13,45L28,-12L5,-12Z", if force > 0.5 { Clair } else { Corps })])
        }
        Forme::Soleil => {
            let mut v: Vec<Morceau> = (0..8).map(|i| (autour(45.0 * f64::from(i) + 30.0 * t, 0.0, 0.0), "M-6,-29L6,-29L0,-44Z", Corps)).collect();
            v.extend(ensemble(Affine::IDENTITY, &[("M-24,0A24,24,0,1,1,24,0A24,24,0,1,1,-24,0Z", Corps), ("M-15,0A15,15,0,1,1,15,0A15,15,0,1,1,-15,0Z", Clair)]));
            v
        }
        Forme::Couronne => {
            let place = Affine::translate((0.0, 3.0 * onde(1.0).abs() - 1.0)) * autour(4.0 * onde(2.0), 0.0, 30.0);
            ensemble(place, &[
                ("M-40,-20L-20,2L0,-32L20,2L40,-20L33,30L-33,30Z", Corps),
                ("M-45,-22A5,5,0,1,1,-35,-22A5,5,0,1,1,-45,-22Z", Corps),
                ("M-5,-34A5,5,0,1,1,5,-34A5,5,0,1,1,-5,-34Z", Corps),
                ("M35,-22A5,5,0,1,1,45,-22A5,5,0,1,1,35,-22Z", Corps),
                ("M-32,20L32,20L31,30L-31,30Z", Clair),
                ("M-5,9A5,6,0,1,1,5,9A5,6,0,1,1,-5,9Z", VIF),
                ("M-21.5,11A3.5,3.5,0,1,1,-14.5,11A3.5,3.5,0,1,1,-21.5,11Z", BLANC),
                ("M14.5,11A3.5,3.5,0,1,1,21.5,11A3.5,3.5,0,1,1,14.5,11Z", BLANC),
            ])
        }
        Forme::Cloche => {
            // Elle sonne une seconde, puis se calme.
            let calme = (1.0 - (t % 2.0) / 1.2).max(0.0);
            let cloche = autour(11.0 * calme * onde(0.4), 0.0, -40.0);
            vec![
                (cloche * autour(-9.0 * calme * onde(0.4), 0.0, -20.0), "M-8,34A8,8,0,1,1,8,34A8,8,0,1,1,-8,34Z", ENCRE),
                (cloche, "M-6,-38A6,6,0,1,1,6,-38A6,6,0,1,1,-6,-38Z", Corps),
                (cloche, "M0,-37C20,-37,26,-20,27,-2C28,14,31,20,38,29L-38,29C-31,20,-28,14,-27,-2C-26,-20,-20,-37,0,-37Z", Corps),
                (cloche, "M-14,-20C-18,-14,-19,-6,-19,4L-13,4C-13,-6,-12,-13,-9,-18Z", Clair),
            ]
        }
        Forme::Coche => {
            // Le signe arrive juste après le rond, puis bat doucement.
            let arrive = ((t - 0.15) / 0.25).clamp(0.0, 1.0);
            let taille = arrive * (2.0 - arrive) * (1.0 + 0.06 * onde(1.2));
            vec![(Affine::IDENTITY, DISQUE, Corps), (Affine::scale(taille.max(0.01)), "M-26,1L-17,-8L-6,3L17,-20L26,-11L-6,21Z", BLANC)]
        }
        Forme::Croix => {
            // Un « non » de la tête, puis une pause.
            let force = (1.0 - (t % 1.6) / 0.6).max(0.0);
            let place = Affine::translate((4.0 * force * onde(0.2), 0.0));
            ensemble(place * Affine::scale(0.94), &[(DISQUE, Corps), ("M-22,-13L-13,-22L0,-9L13,-22L22,-13L9,0L22,13L13,22L0,9L-13,22L-22,13L-9,0Z", BLANC)])
        }
        Forme::Etincelles => {
            let brille = |decale: f64| 0.8 + 0.2 * ((t / 1.2 + decale) * std::f64::consts::TAU).sin();
            let (a, b) = (brille(0.0), brille(0.5));
            vec![
                (grandir(a, a, (-10.0, 9.0)), "M-10,-30Q-6,4,24,10Q-6,16,-10,45Q-14,16,-44,10Q-14,4,-10,-30Z", Corps),
                (grandir(b, b, (26.0, -27.0)), "M26,-45Q28,-29,44,-27Q28,-25,26,-9Q24,-25,8,-27Q24,-29,26,-45Z", Corps),
            ]
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vello_cpu::kurbo::{BezPath, Shape};

    #[test]
    fn chaque_autocollant_bouge_et_reste_dans_sa_boite() {
        for forme in Forme::AUTOCOLLANTS {
            let poses: Vec<Vec<Affine>> = (0..90).map(|i| {
                let v = morceaux(forme, f64::from(i) / 30.0).unwrap();
                for (place, d, _) in &v {
                    let b = (*place * BezPath::from_svg(d).unwrap()).bounding_box();
                    assert!(b.x0.min(b.y0) > -52.0 && b.x1.max(b.y1) < 52.0, "{forme:?} {i} {b:?}");
                }
                v.into_iter().map(|m| m.0).collect()
            }).collect();
            assert!(poses.iter().any(|p| *p != poses[0]), "{forme:?} ne bouge pas");
        }
        assert!(morceaux(Forme::Rond, 0.0).is_none());
    }
}
