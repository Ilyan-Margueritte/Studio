//! Le tracé de chaque forme, dans une boîte de `2a` sur `2b` centrée sur zéro.

use projet::Forme;
use vello_cpu::kurbo::{BezPath, Ellipse, Shape, Vec2};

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
/// `finesse` : écart permis avec un vrai rond. `coins` : rayon des coins en large et en haut ; sans
/// eux, les angles sont vifs.
pub fn trace(forme: Forme, a: f64, b: f64, bord: (f64, f64), finesse: f64, coins: (f64, f64)) -> Option<BezPath> {
    let polygone = |points: &[(f64, f64)]| arrondir(points, coins);
    let rond = |x: f64, y: f64| Ellipse::new((0.0, 0.0), (x, y), 0.0).to_path(finesse);
    // Tourné dans l'autre sens, le contour du dedans fait un trou.
    let percer = |mut dehors: BezPath, dedans: &dyn Fn(f64, f64) -> BezPath| {
        let (x, y) = (a - bord.0, b - bord.1);
        if x > 0.0 && y > 0.0 {
            dehors.extend(dedans(x, y).reverse_subpaths());
        }
        dehors
    };
    // Le dedans d'un cadre tourne plus court que le dehors : son bord garde son épaisseur.
    let rectangle = |x: f64, y: f64| {
        let coins = if x < a { ((coins.0 - bord.0).max(0.0), (coins.1 - bord.1).max(0.0)) } else { coins };
        arrondir(&[(-x, -y), (x, -y), (x, y), (-x, y)], coins)
    };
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
        Forme::Carre | Forme::Image if coins.1 > 0.0 => rectangle(a, b),
        // Un rectangle, ou un dessin fait ailleurs : photo, texte, autocollant.
        _ => return None,
    })
}

/// Un polygone dont chaque coin est un arc. Les coins d'une forme étirée restent ronds : le calcul
/// se fait à sa vraie proportion, donnée par les deux rayons.
fn arrondir(points: &[(f64, f64)], (rx, ry): (f64, f64)) -> BezPath {
    let mut p = BezPath::new();
    let n = points.len();
    if rx <= 0.0 || ry <= 0.0 {
        for (i, point) in points.iter().enumerate() {
            if i == 0 { p.move_to(*point) } else { p.line_to(*point) }
        }
        p.close_path();
        return p;
    }
    let vrai = |i: usize| Vec2::new(points[i % n].0 / rx * ry, points[i % n].1);
    let rendre = |v: Vec2| (v.x / ry * rx, v.y);
    for i in 0..n {
        let (avant, ici, apres) = (vrai(i + n - 1), vrai(i), vrai(i + 1));
        let ((u, lu), (v, lv)) = (((avant - ici).normalize(), (avant - ici).hypot()), ((apres - ici).normalize(), (apres - ici).hypot()));
        // La moitié de l'angle du coin, et de combien la droite y tourne.
        let demi = u.dot(v).clamp(-1.0, 1.0).acos() / 2.0;
        let long = (ry / demi.tan()).min(lu.min(lv) * 0.499);
        let tourne = std::f64::consts::PI - 2.0 * demi;
        let tire = 4.0 / 3.0 * (tourne / 4.0).tan() * long * demi.tan();
        let (debut, fin) = (ici + u * long, ici + v * long);
        if i == 0 { p.move_to(rendre(debut)) } else { p.line_to(rendre(debut)) }
        p.curve_to(rendre(debut - u * tire), rendre(fin - v * tire), rendre(fin));
    }
    p.close_path();
    p
}
