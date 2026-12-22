//! La page Motion : une scène à la fois, faite de calques dont les réglages changent avec le temps.

mod calques;
mod panneaux;

pub use calques::calques;
pub use panneaux::{gauche, reglages};

use crate::etat::{Etat, Page};
use crate::theme::aimanter;
use projet::{Action, Calque, Effet, Format, Forme, Id, Images, Moment, Passage, Propriete};
use rendu::Moteur;
use rune::{Color, Cursor, Cx, Drag, El, Phase, Shape, el};
use std::cell::RefCell;

const POIGNEE: f32 = 12.0;
/// Distance entre le bord du calque et la poignée qui tourne.
const TIGE: f32 = 28.0;
/// À cette distance du milieu de l'image, en points, un calque s'y colle.
const COLLE: f32 = 8.0;
/// Images montrées avant et après un effet qu'on revoit.
const AUTOUR: Images = 12;

pub struct Motion {
    /// Image clé choisie : son réglage, et son moment depuis le début du calque.
    pub cle: Option<(Propriete, Images)>,
    /// Où la souris emmène cette image clé.
    vers: Option<Images>,
    geste: Option<Geste>,
    /// Le calque tenu est au milieu de l'image, en largeur et en hauteur.
    milieu: [bool; 2],
    pub moment: Moment,
    /// Poignée de la courbe tenue à la souris : la première ou la seconde.
    seconde: Option<bool>,
    /// Mesure les textes, pour le cadre de sélection. Créé au premier besoin.
    moteur: RefCell<Option<(Format, Moteur)>>,
}

impl Default for Motion {
    fn default() -> Self {
        Self { cle: None, vers: None, geste: None, milieu: [false; 2], moment: Moment::Entree, seconde: None, moteur: RefCell::default() }
    }
}

/// Ce que la souris tient sur l'image, avec les valeurs de départ.
#[derive(Clone, Copy)]
enum Quoi {
    Deplacer { x: f64, y: f64 },
    /// Taille, et distance au centre.
    Agrandir { taille: f64, distance: f32 },
    /// Largeur, et distance au centre le long du calque.
    Elargir { large: f64, distance: f32 },
    /// Taille, largeur, et distance au centre en travers du calque.
    Allonger { taille: f64, large: f64, distance: f32 },
    Tourner { rotation: f64, angle: f32 },
}

#[derive(Clone, Copy)]
struct Geste {
    quoi: Quoi,
    bouge: bool,
}

/// La souris sur l'image, dans une zone de `w` sur `h` points.
#[derive(Clone, Copy)]
struct Souris {
    phase: Phase,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    dx: f32,
    dy: f32,
    annule: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Poignee {
    Coin,
    Cote,
    Hauteur,
    Tourne,
}

fn nom(p: Propriete) -> &'static str {
    match p {
        Propriete::X => "Position X",
        Propriete::Y => "Position Y",
        Propriete::Taille => "Taille",
        Propriete::Largeur => "Étirement",
        Propriete::Rotation => "Rotation",
        Propriete::Opacite => "Opacité",
    }
}

pub fn nom_calque(c: &Calque) -> &str {
    match c.forme {
        Forme::Texte => c.texte.lines().next().filter(|t| !t.trim().is_empty()).unwrap_or("Texte"),
        Forme::Rond => "Rond",
        Forme::Carre => "Carré",
        Forme::Fond => "Fond",
        Forme::Triangle => "Triangle",
        Forme::Etoile => "Étoile",
        Forme::Fleche => "Flèche",
        Forme::Image => "Photo",
    }
}

/// Sans image clé, le réglage vaut pour tout le calque ; sinon, on en pose une à ce moment.
fn mettre(c: &mut Calque, p: Propriete, t: Images, v: f64) {
    let l = p.limites();
    let v = v.clamp(*l.start(), *l.end());
    if c.valeur(p).cles.is_empty() { c.valeur_mut(p).base = v } else { c.poser_cle(p, t, v) }
}

fn cle_a(c: &Calque, p: Propriete, t: Images) -> Option<usize> {
    c.valeur(p).cles.iter().position(|k| k.t == f64::from(t))
}

fn oter_cle(c: &mut Calque, p: Propriete, t: Images) {
    let Some(i) = cle_a(c, p, t) else { return };
    let v = c.valeur_mut(p);
    let ote = v.cles.remove(i);
    // La dernière partie laisse sa valeur : le calque ne saute pas.
    if v.cles.is_empty() {
        v.base = ote.valeur;
    }
}

impl Etat {
    pub fn ouvrir_page(&mut self, p: Page) {
        if p != self.page {
            self.jouer(false);
            // Rien ne reste choisi sur la page qu'on ne voit plus.
            self.choisir(None);
            self.page = p;
            if p == Page::Motion {
                // La scène sous la tête de lecture, sinon la dernière ouverte.
                self.scene = self.projet().scene_a(self.position).or(self.scene).or(self.projet().scenes.first().map(|s| s.id));
            }
            self.voir_tout();
            self.aller(self.position);
        }
    }

    pub fn ouvrir_scene(&mut self, id: Id) {
        self.jouer(false);
        self.choisir(None);
        (self.page, self.scene) = (Page::Motion, Some(id));
        self.voir_tout();
        self.aller(self.position);
    }

    pub fn nouvelle_scene(&mut self) {
        // À la suite de la scène ouverte, sinon à la tête de lecture.
        let debut = self.scene.map_or(self.position, |_| self.limites().1);
        if let Some(id) = self.agir(Action::AjouterScene { debut }) {
            self.ouvrir_scene(id);
        }
    }

    /// Ouvre la scène du calque choisi.
    pub fn suivre_la_scene(&mut self) {
        let avant = self.scene;
        self.scene = self.calque_choisi().map(|c| c.scene).or(avant);
        if avant != self.scene {
            self.voir_tout();
            self.aller(self.position);
        }
    }

    pub fn calque_choisi(&self) -> Option<&Calque> {
        self.projet().calques.iter().find(|c| Some(c.id) == self.choix)
    }

    pub fn modifier_calque(&mut self, quoi: &'static str, f: impl FnOnce(&mut Calque)) {
        let Some(mut calque) = self.calque_choisi().cloned() else { return };
        f(&mut calque);
        self.ajuster(calque.id, quoi, Action::ModifierCalque { calque });
    }

    fn ajouter_calque(&mut self, forme: Forme) {
        let id = self.agir(Action::AjouterCalque { debut: self.position, forme, scene: self.scene, media: None });
        self.choisir(id);
        self.texte.focused = forme == Forme::Texte;
        self.suivre_la_scene();
    }

    /// Met ou enlève un effet, puis le montre.
    fn animer(&mut self, effet: Option<Effet>) {
        let moment = self.motion.moment;
        let Some(id) = self.calque_choisi().map(|c| c.id) else { return };
        self.agir(Action::AnimerCalque { id, moment, effet, duree: None });
        if effet.is_some() {
            self.revoir_effet();
        }
    }

    fn revoir_effet(&mut self) {
        let moment = self.motion.moment;
        let Some(c) = self.calque_choisi() else { return };
        let long = |p: Option<Passage>| p.map_or(0, |p| p.duree.min(c.duree / 2));
        let (entree, sortie, fin) = (long(c.entree), long(c.sortie), c.debut + c.duree);
        // On revient là où le calque est bien en place.
        let pose = self.position.clamp(c.debut + entree, (fin - sortie).saturating_sub(1).max(c.debut + entree));
        let (debut, duree) = match moment {
            Moment::Entree => (c.debut, entree + AUTOUR),
            Moment::Sortie => ((fin - sortie).saturating_sub(AUTOUR).max(c.debut), sortie + AUTOUR),
            Moment::Continu => (c.debut + entree, 75),
        };
        self.revoir(debut, duree.min(fin - 1 - debut), pose);
    }

    /// Le passage réglé dans l'onglet ouvert.
    fn passage(&self) -> Option<Passage> {
        let c = self.calque_choisi()?;
        match self.motion.moment {
            Moment::Entree => c.entree,
            Moment::Sortie => c.sortie,
            Moment::Continu => None,
        }
    }

    pub fn enlever_cle(&mut self) {
        if let Some((p, t)) = self.motion.cle.take() {
            self.modifier_calque("losange", |c| oter_cle(c, p, t));
            self.film.finir();
        }
    }

    /// Moment du calque sous la tête de lecture, ou le plus proche.
    fn moment(&self, c: &Calque) -> Images {
        self.position.clamp(c.debut, c.debut + c.duree - 1) - c.debut
    }

    fn cadre(&self, c: &Calque) -> [(f64, f64); 4] {
        let f = self.projet().format;
        let mut m = self.motion.moteur.borrow_mut();
        if m.as_ref().is_none_or(|(g, _)| *g != f) {
            let (l, h) = f.taille_apercu();
            *m = Some((f, Moteur::nouveau(l as u16, h as u16)));
        }
        m.as_mut().expect("créé juste au-dessus").1.cadre(self.projet(), c, self.moment(c))
    }

    /// Place de l'image du film dans une zone : (gauche, haut, largeur, hauteur).
    fn cadre_image(&self, l: f32, h: f32) -> (f32, f32, f32, f32) {
        let (fl, fh) = self.projet().format.taille_apercu();
        let e = (l / fl as f32).min(h / fh as f32);
        let (il, ih) = (fl as f32 * e, fh as f32 * e);
        ((l - il) / 2.0, (h - ih) / 2.0, il, ih)
    }

    /// Coins et centre d'un calque, dans une zone de `l` sur `h` points.
    fn coins(&self, c: &Calque, l: f32, h: f32) -> ([[f32; 2]; 4], [f32; 2]) {
        let (ix, iy, il, ih) = self.cadre_image(l, h);
        let t = self.moment(c);
        let coins = self.cadre(c).map(|(x, y)| [ix + x as f32 * il, iy + y as f32 * ih]);
        (coins, [ix + c.x.a(t) as f32 * il, iy + c.y.a(t) as f32 * ih])
    }

    fn poignee_sous(&self, d: Souris) -> Option<(Poignee, [f32; 2])> {
        let c = self.calque_choisi()?;
        let (q, centre) = self.coins(c, d.w, d.h);
        // Dans le calque, la zone est plus petite : on peut encore l'attraper pour le déplacer.
        let portee = if dans(&q, d.x, d.y) { 9.0 } else { 16.0 };
        poignees(&q, centre, d.w, d.h).into_iter()
            .map(|(p, [x, y])| (p, (x - d.x).hypot(y - d.y)))
            .filter(|(_, loin)| *loin < portee)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(p, _)| (p, centre))
    }

    fn tirer(&mut self, d: Souris) {
        match d.phase {
            Phase::Down => {
                self.jouer(false);
                let tenue = self.poignee_sous(d);
                if tenue.is_none() {
                    let scene = self.scene;
                    let dessus = self.projet().calques.iter()
                        .filter(|c| c.visible && Some(c.scene) == scene && (c.debut..c.debut + c.duree).contains(&self.position))
                        .filter(|c| dans(&self.coins(c, d.w, d.h).0, d.x, d.y)).last().map(|c| c.id);
                    if dessus != self.choix {
                        self.choisir(dessus);
                    }
                }
                self.motion.geste = self.calque_choisi().map(|c| {
                    let t = self.moment(c);
                    let (taille, large, rotation) = (c.taille.a(t), c.largeur.a(t), c.rotation.a(t));
                    let quoi = match tenue {
                        None => Quoi::Deplacer { x: c.x.a(t), y: c.y.a(t) },
                        Some((p, centre)) => {
                            let ([u, v], loin) = (local(d, centre, rotation), (d.x - centre[0]).hypot(d.y - centre[1]));
                            match p {
                                Poignee::Coin => Quoi::Agrandir { taille, distance: loin.max(1.0) },
                                Poignee::Cote => Quoi::Elargir { large, distance: u.abs().max(1.0) },
                                Poignee::Hauteur => Quoi::Allonger { taille, large, distance: v.abs().max(1.0) },
                                Poignee::Tourne => Quoi::Tourner { rotation, angle: (d.y - centre[1]).atan2(d.x - centre[0]) },
                            }
                        }
                    };
                    Geste { quoi, bouge: false }
                });
            }
            Phase::Move => {
                let Some(mut g) = self.motion.geste.filter(|g| g.bouge || d.dx.hypot(d.dy) > 4.0) else { return };
                let Some(c) = self.calque_choisi() else { return };
                let (t, centre) = (self.moment(c), self.coins(c, d.w, d.h).1);
                let [u, v] = local(d, centre, c.rotation.a(t));
                let (_, _, il, ih) = self.cadre_image(d.w, d.h);
                g.bouge = true;
                self.motion.geste = Some(g);
                match g.quoi {
                    Quoi::Deplacer { x, y } => {
                        let vise = [(x, d.dx, il), (y, d.dy, ih)].map(|(depart, tire, cote)| {
                            let v = depart + f64::from(tire / cote);
                            let colle = (v - 0.5).abs() * f64::from(cote) < f64::from(COLLE);
                            (if colle { 0.5 } else { v }, colle)
                        });
                        self.motion.milieu = vise.map(|v| v.1);
                        self.modifier_calque("souris", |c| {
                            mettre(c, Propriete::X, t, vise[0].0);
                            mettre(c, Propriete::Y, t, vise[1].0);
                        });
                    }
                    Quoi::Agrandir { taille, distance } => {
                        let fois = f64::from((d.x - centre[0]).hypot(d.y - centre[1]) / distance);
                        self.modifier_calque("coin", |c| mettre(c, Propriete::Taille, t, (taille * fois).max(0.02)));
                    }
                    Quoi::Elargir { large, distance } => {
                        self.modifier_calque("largeur", |c| mettre(c, Propriete::Largeur, t, large * f64::from(u.abs() / distance)));
                    }
                    Quoi::Allonger { taille, large, distance } => {
                        // La taille est une hauteur : l'étirement compense pour garder la largeur.
                        let fois = f64::from(v.abs() / distance).clamp(0.02 / taille.max(0.02), 5.0 / taille.max(0.02));
                        self.modifier_calque("hauteur", |c| {
                            mettre(c, Propriete::Taille, t, taille * fois);
                            mettre(c, Propriete::Largeur, t, large / fois);
                        });
                    }
                    Quoi::Tourner { rotation, angle } => {
                        let tourne = ((d.y - centre[1]).atan2(d.x - centre[0]) - angle).to_degrees();
                        let tourne = (tourne + 540.0).rem_euclid(360.0) - 180.0;
                        self.modifier_calque("tourner", |c| mettre(c, Propriete::Rotation, t, aimanter(rotation + f64::from(tourne)).round()));
                    }
                }
            }
            Phase::Up => {
                self.motion.milieu = [false; 2];
                let bouge = self.motion.geste.take().is_some_and(|g| g.bouge);
                self.film.finir();
                if bouge && d.annule {
                    self.annuler();
                }
            }
        }
    }

    fn tirer_cle(&mut self, d: &Drag, id: Id, p: Propriete, t: Images) {
        match d.phase {
            Phase::Down => {
                let Some(debut) = self.calque_choisi().filter(|c| c.id == id).map(|c| c.debut) else { return };
                self.motion.cle = Some((p, t));
                self.motion.vers = Some(t);
                self.jouer(false);
                self.aller(debut + t);
            }
            Phase::Move if d.dx.abs() > 4.0 || self.motion.vers != Some(t) => {
                let Some(c) = self.calque_choisi() else { return };
                let Some(i) = cle_a(c, p, t) else { return };
                let cles = &c.valeur(p).cles;
                // Elle reste entre ses voisines.
                let bas = i.checked_sub(1).map_or(0, |i| cles[i].t as Images + 1);
                let haut = cles.get(i + 1).map_or(c.duree - 1, |k| k.t as Images - 1).max(bas);
                let vise = (t as f32 + d.dx / self.echelle).round().max(0.0) as Images;
                self.motion.vers = Some(vise.clamp(bas, haut));
            }
            Phase::Move => {}
            Phase::Up => {
                let Some(vers) = self.motion.vers.take().filter(|v| *v != t && !d.cancelled()) else { return };
                self.modifier_calque("losange", |c| {
                    if let Some(i) = cle_a(c, p, t) {
                        c.valeur_mut(p).cles[i].t = f64::from(vers);
                    }
                });
                self.film.finir();
                self.motion.cle = Some((p, vers));
                if let Some(debut) = self.calque_choisi().map(|c| c.debut) {
                    self.aller(debut + vers);
                }
            }
        }
    }
}

/// La souris vue du calque : le long de lui, puis en travers, depuis son centre.
fn local(d: Souris, centre: [f32; 2], rotation: f64) -> [f32; 2] {
    let (sin, cos) = (rotation.to_radians() as f32).sin_cos();
    let (x, y) = (d.x - centre[0], d.y - centre[1]);
    [x * cos + y * sin, y * cos - x * sin]
}

/// Quatre coins, quatre côtés, et la poignée qui tourne.
fn poignees(q: &[[f32; 2]; 4], [cx, cy]: [f32; 2], l: f32, h: f32) -> Vec<(Poignee, [f32; 2])> {
    let entre = |a: usize, b: usize| [(q[a][0] + q[b][0]) / 2.0, (q[a][1] + q[b][1]) / 2.0];
    let haut = entre(0, 1);
    let (dx, dy) = (haut[0] - cx, haut[1] - cy);
    let loin = dx.hypot(dy);
    let (dx, dy) = if loin < 1.0 { (0.0, -1.0) } else { (dx / loin, dy / loin) };
    let a = |d: f32| [haut[0] + dx * d, haut[1] + dy * d];
    let dehors = a(TIGE);
    // Un fond va jusqu'au bord : sa poignée passe à l'intérieur.
    let visible = (8.0..l - 8.0).contains(&dehors[0]) && (8.0..h - 8.0).contains(&dehors[1]);
    let mut v: Vec<_> = q.iter().map(|p| (Poignee::Coin, *p)).collect();
    v.extend([(Poignee::Cote, entre(1, 2)), (Poignee::Cote, entre(3, 0)), (Poignee::Hauteur, haut), (Poignee::Hauteur, entre(2, 3))]);
    v.push((Poignee::Tourne, if visible { dehors } else { a(-TIGE) }));
    v
}

/// Le point est-il dans ce quadrilatère ? Même côté des quatre bords.
fn dans(q: &[[f32; 2]; 4], x: f32, y: f32) -> bool {
    (0..4).all(|i| {
        let ([ax, ay], [bx, by]) = (q[i], q[(i + 1) % 4]);
        (bx - ax) * (y - ay) - (by - ay) * (x - ax) >= 0.0
    })
}

// ---- sur l'image

/// Cadre du calque choisi, son chemin, et tout ce que la souris peut attraper.
pub fn prises(s: &Etat, cx: &Cx<Etat>) -> El {
    let th = &s.theme;
    let mut forme = Shape::new();
    let mut curseurs = vec![];
    if let (Some(c), Some([l, h])) = (s.calque_choisi().filter(|_| !s.joue), cx.layout_size("ecran/zone")) {
        let blanc = Color::srgb(0xffffff);
        let (ix, iy, il, ih) = s.cadre_image(l, h);
        if s.motion.milieu[0] {
            forme = forme.rect([ix + il / 2.0 - 0.5, iy, 1.0, ih], th.motion);
        }
        if s.motion.milieu[1] {
            forme = forme.rect([ix, iy + ih / 2.0 - 0.5, il, 1.0], th.motion);
        }
        forme = chemin(c, forme, th.motion, |x, y| [ix + x as f32 * il, iy + y as f32 * ih]);
        let (q, centre) = s.coins(c, l, h);
        forme = forme.stroke([q[0], q[1], q[2], q[3], q[0]], 2.0, th.focus);
        for (p, [x, y]) in poignees(&q, centre, l, h) {
            let m = POIGNEE / 2.0;
            forme = if p == Poignee::Tourne {
                let haut = [(q[0][0] + q[1][0]) / 2.0, (q[0][1] + q[1][1]) / 2.0];
                forme.stroke([haut, [x, y]], 2.0, th.focus).fill(rond(x, y, m + 2.0), th.focus).fill(rond(x, y, m), blanc)
            } else {
                forme.rect([x - m - 1.0, y - m - 1.0, POIGNEE + 2.0, POIGNEE + 2.0], th.focus).rect([x - m + 1.0, y - m + 1.0, POIGNEE - 2.0, POIGNEE - 2.0], blanc)
            };
            let fleche = match p {
                Poignee::Tourne => Cursor::Grab,
                Poignee::Cote => Cursor::ResizeEw,
                Poignee::Hauteur => Cursor::ResizeNs,
                Poignee::Coin if (x > centre[0]) == (y > centre[1]) => Cursor::ResizeNwse,
                Poignee::Coin => Cursor::ResizeNesw,
            };
            curseurs.push(el().absolute(x - 12.0, y - 12.0).size(24.0, 24.0).cursor(fleche));
        }
    }
    el().key("motion/prises").absolute(0.0, 0.0).w_full().h_full().clip_soft(0.0).cursor(Cursor::Move)
        .on_drag(|s: &mut Etat, d: &mut Drag, _| s.tirer(Souris { phase: d.phase, x: d.x, y: d.y, w: d.w, h: d.h, dx: d.dx, dy: d.dy, annule: d.cancelled() }))
        .child(el().absolute(0.0, 0.0).w_full().h_full().shape(forme))
        .children(curseurs)
}

/// Trait suivi par le calque d'un losange de position à l'autre.
fn chemin(c: &Calque, mut forme: Shape, couleur: Color, place: impl Fn(f64, f64) -> [f32; 2]) -> Shape {
    let mut temps: Vec<Images> = c.x.cles.iter().chain(&c.y.cles).map(|k| k.t as Images).collect();
    temps.sort_unstable();
    temps.dedup();
    let [debut, .., fin] = temps[..] else { return forme };
    let points: Vec<_> = (0..=60).map(|i| {
        let t = debut + (fin - debut) * i / 60;
        place(c.x.a(t), c.y.a(t))
    }).collect();
    forme = forme.stroke(points, 2.0, couleur);
    for t in temps {
        let [x, y] = place(c.x.a(t), c.y.a(t));
        forme = forme.fill(losange(x, y, 6.0), couleur);
    }
    forme
}

fn losange(x: f32, y: f32, r: f32) -> Vec<[f32; 2]> {
    vec![[x, y - r], [x + r, y], [x, y + r], [x - r, y]]
}

fn rond(x: f32, y: f32, r: f32) -> Vec<[f32; 2]> {
    (0..16).map(|i| {
        let (sin, cos) = (i as f32 * std::f32::consts::TAU / 16.0).sin_cos();
        [x + r * cos, y + r * sin]
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn etat() -> Etat {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.ouvrir_page(Page::Motion);
        s.ajouter_calque(Forme::Carre);
        s
    }

    #[test]
    fn un_reglage_vaut_partout_puis_pose_des_losanges() {
        let mut s = etat();
        s.modifier_calque("x", |c| mettre(c, Propriete::X, 0, 0.2));
        assert!(s.calque_choisi().unwrap().x.cles.is_empty());
        s.modifier_calque("x", |c| c.poser_cle(Propriete::X, 0, 0.2));
        s.modifier_calque("x", |c| mettre(c, Propriete::X, 30, 9.0));
        assert_eq!(s.calque_choisi().unwrap().x.a(30), 4.0, "ramené dans les limites");
        s.motion.cle = Some((Propriete::X, 30));
        s.enlever_cle();
        s.motion.cle = Some((Propriete::X, 0));
        s.enlever_cle();
        let x = &s.calque_choisi().unwrap().x;
        assert!(x.cles.is_empty() && x.base == 0.2);
    }

    #[test]
    fn changer_de_page_ne_laisse_rien_de_choisi() {
        let mut s = etat();
        assert!(s.choix.is_some());
        s.ouvrir_page(Page::Montage);
        s.supprimer();
        assert_eq!(s.projet().calques.len(), 1);
        s.ouvrir_page(Page::Motion);
        assert_eq!(s.scene, s.projet().scenes.first().map(|x| x.id));
        assert!(dans(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], 5.0, 5.0));
        assert!(!dans(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], 11.0, 5.0));
    }

    fn souris(phase: Phase, (x, y): (f32, f32), (dx, dy): (f32, f32)) -> Souris {
        Souris { phase, x, y, w: 960.0, h: 540.0, dx, dy, annule: false }
    }

    #[test]
    fn la_souris_tourne_etire_et_recentre() {
        let mut s = etat();
        // Le carré fait 216 points, au milieu de 960 x 540.
        let mut tirer = |de: (f32, f32), a: (f32, f32)| {
            s.tirer(souris(Phase::Down, de, (0.0, 0.0)));
            s.tirer(souris(Phase::Move, a, (a.0 - de.0, a.1 - de.1)));
            s.tirer(souris(Phase::Up, a, (a.0 - de.0, a.1 - de.1)));
            s.calque_choisi().unwrap().clone()
        };
        let c = tirer((588.0, 270.0), (696.0, 270.0));
        assert!((c.largeur.base - 2.0).abs() < 0.01 && c.taille.base == 0.4, "deux fois plus large");
        let c = tirer((480.0, 378.0), (480.0, 324.0));
        assert!((c.taille.base - 0.2).abs() < 0.01 && (c.largeur.base - 4.0).abs() < 0.05, "moitié moins haut, aussi large");
        // La poignée du haut va presque à droite : 88° colle à 90°.
        let c = tirer((480.0, 270.0 - 54.0 - TIGE), (562.0, 267.0));
        assert_eq!(c.rotation.base, 90.0);
        let c = tirer((480.0, 270.0), (600.0, 274.0));
        assert!(c.x.base > 0.6 && c.y.base == 0.5, "la hauteur reste au milieu");
    }
}
