//! Le tracé de chaque forme, dans une boîte de `2a` sur `2b` centrée sur zéro.

use projet::Forme;
use vello_cpu::kurbo::{BezPath, Ellipse, Shape};

/// Largeur d'une forme pour une hauteur de 1.
pub fn proportion(forme: Forme) -> f64 {
    match forme {
        Forme::Fleche => 1.6,
        Forme::Coeur => 1.1,
        Forme::Bulle => 1.5,
        // Un hexagone régulier, la pointe en haut.
        Forme::Hexagone => 0.866,
        _ => 1.0,
    }
}

/// `None` : la boîte entière. `bord` : épaisseur en large et en haut, pour un anneau ou un cadre.
/// `finesse` : écart permis avec un vrai rond.
pub fn trace(forme: Forme, a: f64, b: f64, bord: (f64, f64), finesse: f64) -> Option<BezPath> {
    let rond = |x: f64, y: f64| Ellipse::new((0.0, 0.0), (x, y), 0.0).to_path(finesse);
    // Tourné dans l'autre sens, le contour du dedans fait un trou.
    let percer = |mut dehors: BezPath, dedans: &dyn Fn(f64, f64) -> BezPath| {
        let (x, y) = (a - bord.0, b - bord.1);
        if x > 0.0 && y > 0.0 {
            dehors.extend(dedans(x, y).reverse_subpaths());
        }
        dehors
    };
    let rectangle = |x: f64, y: f64| polygone(&[(-x, -y), (x, -y), (x, y), (-x, y)]);
    Some(match forme {
        Forme::Rond => rond(a, b),
        Forme::Anneau => percer(rond(a, b), &rond),
        Forme::Cadre => percer(rectangle(a, b), &rectangle),
        Forme::Triangle => polygone(&[(0.0, -b), (a, b), (-a, b)]),
        Forme::Hexagone => polygone(&[(0.0, -b), (a, -b / 2.0), (a, b / 2.0), (0.0, b), (-a, b / 2.0), (-a, -b / 2.0)]),
        Forme::Etoile => {
            let branches: Vec<_> = (0..10).map(|i| {
                let (sin, cos) = (f64::from(i) * std::f64::consts::PI / 5.0).sin_cos();
                let r = if i % 2 == 0 { 1.0 } else { 0.42 };
                (a * r * sin, -b * r * cos)
            }).collect();
            polygone(&branches)
        }
        Forme::Fleche => {
            let (corps, tete) = (b * 0.36, a * 0.2);
            polygone(&[(-a, -corps), (tete, -corps), (tete, -b), (a, 0.0), (tete, b), (tete, corps), (-a, corps)])
        }
        Forme::Coeur => {
            let mut p = BezPath::new();
            p.move_to((0.0, b));
            p.curve_to((-0.5 * a, 0.52 * b), (-a, 0.12 * b), (-a, -0.38 * b));
            p.curve_to((-a, -0.75 * b), (-0.78 * a, -b), (-0.5 * a, -b));
            p.curve_to((-0.27 * a, -b), (-0.08 * a, -0.85 * b), (0.0, -0.6 * b));
            p.curve_to((0.08 * a, -0.85 * b), (0.27 * a, -b), (0.5 * a, -b));
            p.curve_to((0.78 * a, -b), (a, -0.75 * b), (a, -0.38 * b));
            p.curve_to((a, 0.12 * b), (0.5 * a, 0.52 * b), (0.0, b));
            p.close_path();
            p
        }
        Forme::Bulle => {
            // Un corps aux coins doux, et la pointe dessous.
            let (r, bas) = (0.3 * b, 0.58 * b);
            let mut p = BezPath::new();
            p.move_to((r - a, -b));
            p.line_to((a - r, -b));
            p.quad_to((a, -b), (a, r - b));
            p.line_to((a, bas - r));
            p.quad_to((a, bas), (a - r, bas));
            p.line_to((-0.12 * a, bas));
            p.line_to((-0.58 * a, b));
            p.line_to((-0.5 * a, bas));
            p.line_to((r - a, bas));
            p.quad_to((-a, bas), (-a, bas - r));
            p.line_to((-a, r - b));
            p.quad_to((-a, -b), (r - a, -b));
            p.close_path();
            p
        }
        // Un rectangle, ou un dessin fait ailleurs : photo, texte, autocollant.
        _ => return None,
    })
}

fn polygone(points: &[(f64, f64)]) -> BezPath {
    let mut p = BezPath::new();
    for (i, point) in points.iter().enumerate() {
        if i == 0 { p.move_to(*point) } else { p.line_to(*point) }
    }
    p.close_path();
    p
}
