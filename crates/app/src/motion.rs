//! La page Motion : des calques dont les réglages changent avec le temps.

use crate::etat::{Etat, Page, Prise};
use crate::icones as ic;
use crate::theme::{Allure, Curseur, Theme, appuyable, bouton, mot, temps};
use crate::timeline::{REGLE, clip, regle};
use crate::vue::{DEDANS, DROITE, GAUCHE, bloc, champ_texte, couleurs, grand_titre, rgb};
use anim::Courbe;
use projet::{Action, Calque, Format, Forme, Id, Images, Modele, Propriete};
use rendu::Moteur;
use rune::{Color, Cursor, Cx, Drag, El, Phase, ScrollSpec, Shape, WheelEvent, col, el, icon, row, spacer};
use std::cell::RefCell;

const NOMS: f32 = 190.0;
const RANGEE: f32 = 33.0;
const LIGNE: f32 = 28.0;
const POIGNEE: f32 = 10.0;

#[derive(Default)]
pub struct Motion {
    /// Image clé choisie : son réglage, et son moment depuis le début du calque.
    pub cle: Option<(Propriete, Images)>,
    /// Où la souris emmène cette image clé.
    vers: Option<Images>,
    geste: Option<Geste>,
    /// Mesure les textes, pour le cadre de sélection. Créé au premier besoin.
    moteur: RefCell<Option<(Format, Moteur)>>,
}

/// Un calque tenu à la souris, sur l'image.
#[derive(Clone, Copy)]
struct Geste {
    x: f64,
    y: f64,
    /// Taille de départ et distance au centre, quand on tire un coin.
    coin: Option<(f64, f32)>,
    bouge: bool,
}

fn nom(p: Propriete) -> &'static str {
    match p {
        Propriete::X => "Position X",
        Propriete::Y => "Position Y",
        Propriete::Taille => "Taille",
        Propriete::Rotation => "Rotation",
        Propriete::Opacite => "Opacité",
    }
}

fn nom_calque(c: &Calque) -> &str {
    match c.forme {
        Forme::Texte => c.texte.lines().next().filter(|t| !t.trim().is_empty()).unwrap_or("Texte"),
        Forme::Rond => "Rond",
        Forme::Carre => "Carré",
        Forme::Fond => "Fond",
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
            // Rien ne reste choisi sur la page qu'on ne voit plus.
            self.choisir(None);
            self.page = p;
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
        let vide = self.projet().duree() == 0;
        let id = self.agir(Action::AjouterCalque { debut: self.position, forme });
        self.choisir(id);
        self.texte.focused = forme == Forme::Texte;
        if vide {
            self.voir_tout();
        }
    }

    fn animer(&mut self, modele: Modele) {
        let Some((id, debut, duree)) = self.calque_choisi().map(|c| (c.id, c.debut, c.duree)) else { return };
        self.agir(Action::AnimerCalque { id, modele });
        self.motion.cle = None;
        self.revoir(debut, if modele == Modele::Grossit { duree } else { duree.min(crate::vue::REVOIR) });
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
        m.as_mut().expect("créé juste au-dessus").1.cadre(c, self.moment(c))
    }

    /// Place de l'image du film dans une zone : (gauche, haut, largeur, hauteur).
    fn cadre_image(&self, l: f32, h: f32) -> (f32, f32, f32, f32) {
        let (fl, fh) = self.projet().format.taille_apercu();
        let e = (l / fl as f32).min(h / fh as f32);
        let (il, ih) = (fl as f32 * e, fh as f32 * e);
        ((l - il) / 2.0, (h - ih) / 2.0, il, ih)
    }

    fn tirer(&mut self, d: &Drag) {
        let (ix, iy, il, ih) = self.cadre_image(d.w, d.h);
        let points = |c: [(f64, f64); 4]| c.map(|(x, y)| [ix + x as f32 * il, iy + y as f32 * ih]);
        let centre = |s: &Self, c: &Calque| {
            let t = s.moment(c);
            [ix + c.x.a(t) as f32 * il, iy + c.y.a(t) as f32 * ih]
        };
        match d.phase {
            Phase::Down => {
                self.jouer(false);
                let coin = self.calque_choisi().and_then(|c| {
                    let [cx, cy] = centre(self, c);
                    points(self.cadre(c)).iter().any(|[x, y]| (x - d.x).hypot(y - d.y) < POIGNEE)
                        .then(|| (c.taille.a(self.moment(c)), (d.x - cx).hypot(d.y - cy).max(1.0)))
                });
                if coin.is_none() {
                    let dessus = self.projet().calques_a(self.position)
                        .filter(|c| dans(&points(self.cadre(c)), d.x, d.y)).last().map(|c| c.id);
                    if dessus != self.choix {
                        self.choisir(dessus);
                    }
                }
                let depart = self.calque_choisi().map(|c| (c.x.a(self.moment(c)), c.y.a(self.moment(c))));
                self.motion.geste = depart.map(|(x, y)| Geste { x, y, coin, bouge: false });
            }
            Phase::Move => {
                let Some(mut g) = self.motion.geste.filter(|g| g.bouge || d.dx.hypot(d.dy) > 4.0) else { return };
                let Some(c) = self.calque_choisi() else { return };
                let (t, [cx, cy]) = (self.moment(c), centre(self, c));
                g.bouge = true;
                self.motion.geste = Some(g);
                match g.coin {
                    Some((taille, distance)) => {
                        let fois = f64::from((d.x - cx).hypot(d.y - cy) / distance);
                        self.modifier_calque("coin", |c| mettre(c, Propriete::Taille, t, (taille * fois).max(0.02)));
                    }
                    None => self.modifier_calque("souris", |c| {
                        mettre(c, Propriete::X, t, g.x + f64::from(d.dx / il));
                        mettre(c, Propriete::Y, t, g.y + f64::from(d.dy / ih));
                    }),
                }
            }
            Phase::Up => {
                let bouge = self.motion.geste.take().is_some_and(|g| g.bouge);
                self.film.finir();
                if bouge && d.cancelled() {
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

/// Le point est-il dans ce quadrilatère ? Même côté des quatre bords.
fn dans(q: &[[f32; 2]; 4], x: f32, y: f32) -> bool {
    (0..4).all(|i| {
        let ([ax, ay], [bx, by]) = (q[i], q[(i + 1) % 4]);
        (bx - ax) * (y - ay) - (by - ay) * (x - ax) >= 0.0
    })
}

// ---- sur l'image

/// Cadre du calque choisi, et tout ce que la souris peut attraper.
pub fn prises(s: &Etat, cx: &Cx<Etat>) -> El {
    let th = &s.theme;
    let mut forme = Shape::new();
    if let (Some(c), Some([l, h])) = (s.calque_choisi().filter(|_| !s.joue), cx.layout_size("ecran/zone")) {
        let (ix, iy, il, ih) = s.cadre_image(l, h);
        let q = s.cadre(c).map(|(x, y)| [ix + x as f32 * il, iy + y as f32 * ih]);
        forme = forme.stroke([q[0], q[1], q[2], q[3], q[0]], 2.0, th.focus);
        for [x, y] in q {
            let p = POIGNEE / 2.0;
            forme = forme.rect([x - p - 1.0, y - p - 1.0, POIGNEE + 2.0, POIGNEE + 2.0], th.focus)
                .rect([x - p + 1.0, y - p + 1.0, POIGNEE - 2.0, POIGNEE - 2.0], Color::srgb(0xffffff));
        }
    }
    el().key("motion/prises").absolute(0.0, 0.0).w_full().h_full().clip_soft(0.0).cursor(Cursor::Grab)
        .on_drag(|s: &mut Etat, d: &mut Drag, _| s.tirer(d))
        .child(el().absolute(0.0, 0.0).w_full().h_full().shape(forme))
}

// ---- colonne de gauche

pub fn gauche(s: &Etat) -> El {
    let th = &s.theme;
    let ajouter = |forme: Forme, titre: &'static str, icone| {
        bouton(titre, Some(icone), titre).el(th, move |s: &mut Etat| s.ajouter_calque(forme)).w(120.0)
    };
    let choisi = s.calque_choisi().is_some();
    let c = |v| Color::srgb(v);
    let (blanc, noir) = (c(0xffffff), c(0x17181c));
    // Fond, encre et dessin de chaque tuile, dans 120 x 58.
    let tuiles = [
        (Modele::Apparait, "Apparaît", c(0xf9c80e), noir, Shape::new().rect([84.0, 8.0, 8.0, 24.0], blanc.alpha(0.35)).rect([94.0, 8.0, 8.0, 24.0], blanc.alpha(0.65)).rect([104.0, 8.0, 8.0, 24.0], blanc)),
        (Modele::Glisse, "Glisse", c(0x1e50d8), blanc, Shape::new().rect([40.0, 10.0, 30.0, 6.0], blanc.alpha(0.4)).rect([56.0, 18.0, 30.0, 6.0], blanc.alpha(0.7)).rect([80.0, 26.0, 32.0, 6.0], blanc)),
        (Modele::Rebondit, "Rebondit", c(0xf2542d), noir, Shape::new().stroke(bonds(), 3.0, noir)),
        (Modele::Tourne, "Tourne", c(0x18a877), noir, Shape::new().fill(losange(98.0, 20.0, 15.0), blanc)),
        (Modele::Grossit, "Grossit", c(0xf49ac1), noir, Shape::new().rect([82.0, 6.0, 30.0, 30.0], blanc).rect([91.0, 15.0, 12.0, 12.0], noir)),
    ];
    let animations = row().w_full().flex_wrap().gap(6.0).children(tuiles.into_iter().map(|(m, titre, fond, encre, dessin)| {
        let e = col().size(120.0, 58.0).fill(fond).justify_end().px(8.0).pb(4.0)
            .child(el().absolute(0.0, 0.0).size(120.0, 58.0).shape(dessin))
            .child(mot(titre, 15.0, 700.0, encre));
        appuyable(e, &format!("animer/{titre}"), &format!("Animation {titre}"), choisi, th, move |s: &mut Etat| s.animer(m))
    }));
    let aide = if choisi { "Un clic anime le début du calque." } else { "Choisissez d'abord un calque." };
    let animations = animations.child(mot(aide, 14.0, 500.0, th.attenue).wrap().w(120.0));
    let contenu = col().w_full().padding(12.0).gap(12.0)
        .child(grand_titre(th, "Ajouter"))
        .child(row().w_full().flex_wrap().gap(6.0)
            .child(ajouter(Forme::Texte, "Texte", &ic::TEXTE)).child(ajouter(Forme::Fond, "Fond", &ic::FOND))
            .child(ajouter(Forme::Rond, "Rond", &ic::ROND)).child(ajouter(Forme::Carre, "Carré", &ic::CARRE)))
        .child(grand_titre(th, "Animations"))
        .child(animations);
    col().key("motion/gauche").w(GAUCHE).shrink_by(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default()).child(contenu)
}

/// Trois bonds de plus en plus petits.
fn bonds() -> Vec<[f32; 2]> {
    (0..=60).map(|i| {
        let t = i as f32 / 60.0 * 3.0;
        [52.0 + t * 20.0, 28.0 - 21.0 / (1.0 + t.floor()) * (t.fract() * std::f32::consts::PI).sin()]
    }).collect()
}

fn losange(x: f32, y: f32, r: f32) -> Vec<[f32; 2]> {
    vec![[x, y - r], [x + r, y], [x, y + r], [x - r, y]]
}

// ---- réglages

pub fn reglages(s: &Etat) -> El {
    let th = &s.theme;
    let c = col().w_full().padding(12.0).gap(14.0);
    let c = match s.calque_choisi() {
        Some(k) => reglages_calque(s, k, c),
        None => c.child(grand_titre(th, "Réglages"))
            .child(mot("Cliquez sur un calque, dans l'image ou dans la liste du bas, pour le régler ici.", 15.0, 500.0, th.attenue).wrap()),
    };
    col().key("motion/reglages").w(DROITE).shrink_by(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default()).child(c)
}

fn reglages_calque(s: &Etat, k: &Calque, mut c: El) -> El {
    let th = &s.theme;
    let (id, t) = (k.id, s.moment(k));
    c = c.child(grand_titre(th, nom_calque(k)));
    if k.forme == Forme::Texte {
        c = c.child(champ_texte(s, "Texte du calque", |s, texte| s.modifier_calque("texte", |c| c.texte = texte)));
    }
    for p in Propriete::TOUTES {
        let (min, max) = match p {
            Propriete::X | Propriete::Y => (-0.5, 1.5),
            Propriete::Taille => (0.0, 2.0),
            Propriete::Rotation => (-360.0, 360.0),
            Propriete::Opacite => (0.0, 1.0),
        };
        let curseur = Curseur { cle: nom(p), nom: nom(p), valeur: k.valeur(p).a(t) as f32, min, max, degres: p == Propriete::Rotation }
            .el(th, DEDANS - 46.0, move |s: &mut Etat, v, fini| {
                s.modifier_calque(nom(p), |c| mettre(c, p, t, f64::from(v)));
                if fini {
                    s.film.finir();
                }
            });
        let posee = cle_a(k, p, t).is_some();
        let dessin = if posee { Shape::new().fill(losange(19.0, 19.0, 8.0), th.sur_choix) } else {
            let l = losange(19.0, 19.0, 7.0);
            Shape::new().stroke([l[0], l[1], l[2], l[3], l[0], l[1]], 2.0, th.encre)
        };
        let bouton = el().size(38.0, 38.0).fill(if posee { th.choix } else { th.bouton }).shape(dessin);
        let aide = format!("{} une image clé pour {}", if posee { "Enlever" } else { "Poser" }, nom(p));
        let bouton = appuyable(bouton, &format!("losange/{}", nom(p)), &aide, true, th, move |s: &mut Etat| {
            s.modifier_calque("losange", |c| {
                if posee { oter_cle(c, p, t) } else { c.poser_cle(p, t, c.valeur(p).a(t)) }
            });
            s.film.finir();
            s.motion.cle = (!posee).then_some((p, t));
        }).checked(posee);
        c = c.child(row().w_full().gap(8.0).items_end().child(curseur).child(bouton));
    }
    let rang = s.projet().calques.iter().position(|x| x.id == id).unwrap_or(0);
    let dernier = rang + 1 == s.projet().calques.len();
    c.child(bloc(th, "Couleur", couleurs(th, k.couleur, |s, rvb| s.modifier_calque("couleur", |c| c.couleur = rvb))))
        .child(row().gap(6.0)
            .child(bouton("calque/devant", None, "Vers l'avant").actif(!dernier).el(th, move |s: &mut Etat| _ = s.agir(Action::OrdonnerCalque { id, rang: rang + 1 })))
            .child(bouton("calque/derriere", None, "Vers l'arrière").actif(rang > 0).el(th, move |s: &mut Etat| _ = s.agir(Action::OrdonnerCalque { id, rang: rang - 1 }))))
        .child(row().child(bouton("calque/supprimer", Some(&ic::CORBEILLE), "Supprimer").el(th, |s: &mut Etat| s.supprimer())))
}

// ---- calques et images clés

pub fn calques(s: &Etat, cx: &Cx<Etat>) -> El {
    let th = &s.theme;
    if let Some([l, _]) = cx.layout_size("motion/pistes") {
        s.largeur.set(l.max(100.0));
    }
    *s.ecran.borrow_mut() = format!("{:?} points", cx.window_size());
    let haut = (cx.window_size().1 * 0.4).clamp(200.0, 310.0);

    let mut noms = col().w(NOMS).shrink_by(0.0);
    let mut fonds = col().absolute(0.0, 0.0).w_full();
    let mut dessus = vec![];
    let mut y = 0.0;
    for k in s.projet().calques.iter().rev() {
        let choisi = s.choix == Some(k.id);
        noms = noms.child(entete(s, k, choisi));
        fonds = fonds.child(el().w_full().h(RANGEE).pb(1.0).child(el().w_full().h(RANGEE - 1.0).fill(th.piste)));
        let (d, l) = s.place(k.id, k.debut, k.duree);
        let [r, v, b] = k.couleur.map(f32::from);
        let encre = Color::srgb(if r * 0.3 + v * 0.59 + b * 0.11 > 110.0 { 0x17181c } else { 0xffffff });
        let barre = clip(s, k.id, d, l, (y, RANGEE), rgb(k.couleur), encre, nom_calque(k), None);
        dessus.push(if k.visible { barre } else { barre.opacity(0.4) });
        y += RANGEE;
        if !choisi {
            continue;
        }
        for p in Propriete::TOUTES {
            noms = noms.child(row().w_full().h(LIGNE).pl(46.0).items_center().child(mot(nom(p), 14.0, 500.0, th.attenue)));
            fonds = fonds.child(el().w_full().h(LIGNE).child(el().absolute(0.0, LIGNE - 1.0).w_full().h(1.0).fill(th.ligne)));
            dessus.extend(cles(s, k, p, d, y));
            y += LIGNE;
        }
    }
    let vide = s.projet().calques.is_empty();
    if vide {
        noms = noms.child(row().h(RANGEE).pl(12.0).items_center().child(mot("Aucun calque", 15.0, 500.0, th.attenue)));
    }

    let roue = |s: &mut Etat, e: WheelEvent, _: &mut rune::Tx| {
        if e.mods.cmd {
            s.zoomer(if e.dy > 0.0 { 1.25 } else { 0.8 });
        } else if e.dx.abs() > e.dy.abs() {
            s.faire_defiler(-e.dx);
        } else {
            // La liste défile de haut en bas.
            return false;
        }
        true
    };
    let aller = |s: &mut Etat, d: &mut Drag, _: &mut rune::Tx| {
        if d.phase == Phase::Down {
            s.jouer(false);
        }
        s.aller(s.image_a(d.x));
    };
    let regle = row().w_full().h(REGLE).shrink_by(0.0).child(el().w(NOMS).shrink_by(0.0)).child(
        el().key("motion/regle").grow(1.0).min_w(0.0).h(REGLE).clip_soft(0.0).cursor(Cursor::Pointer).on_wheel(roue).on_drag(aller)
            .child(regle(s))
            .child(el().absolute(0.0, 0.0).size(2.0, REGLE).fill(th.tete).live_offset(&s.tete)
                .child(row().absolute(2.0, 0.0).h(20.0).px(6.0).items_center().fill(th.tete)
                    .child(mot(temps(0, false), 13.0, 700.0, th.sur_tete).live_text(&s.temps_court)))),
    );
    let h = y.max(haut - 54.0 - REGLE - 12.0);
    let pistes = el().key("motion/pistes").grow(1.0).min_w(0.0).h(h).clip_soft(0.0).on_wheel(roue)
        .child(fonds)
        .child(el().key("motion/fond").absolute(0.0, 0.0).w_full().h(h).cursor(Cursor::Pointer).on_drag(aller))
        .children(dessus)
        .child(el().absolute(0.0, 0.0).size(2.0, h).fill(th.tete).live_offset(&s.tete));
    let outils = row().w_full().h(54.0).shrink_by(0.0).gap(8.0).items_center()
        .child(grand_titre(th, "Calques"))
        .child(spacer())
        .child(bouton("motion/large", Some(&ic::ZOOM_MOINS), "").aide("Voir plus large").el(th, |s: &mut Etat| s.zoomer(0.7)))
        .child(bouton("motion/pres", Some(&ic::ZOOM_PLUS), "").aide("Voir de plus près").el(th, |s: &mut Etat| s.zoomer(1.4)))
        .child(bouton("motion/tout", None, "Tout voir").el(th, |s: &mut Etat| s.voir_tout()));
    row().w_full().h(haut).shrink_by(0.0).gap(4.0).items_stretch()
        .child(col().grow(1.0).min_w(0.0).min_h(0.0).px(12.0).pb(12.0).fill(th.timeline)
            .child(outils)
            .child(regle)
            .child(col().key("motion/liste").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default())
                .child(row().w_full().child(noms).child(pistes))))
        .child(courbe(s))
}

fn entete(s: &Etat, k: &Calque, choisi: bool) -> El {
    let th = &s.theme;
    let id = k.id;
    let encre = if choisi { th.sur_choix } else { th.encre };
    let oeil = el().size(30.0, RANGEE - 1.0).center().child(icon(if k.visible { &ic::OEIL } else { &ic::OEIL_BARRE }, 18.0).color(encre));
    let aide = format!("{} {}", if k.visible { "Cacher" } else { "Montrer" }, nom_calque(k));
    let oeil = appuyable(oeil, &format!("calque/{id}/oeil"), &aide, true, th, move |s: &mut Etat| {
        if let Some(mut calque) = s.projet().calques.iter().find(|c| c.id == id).cloned() {
            calque.visible = !calque.visible;
            s.agir(Action::ModifierCalque { calque });
        }
    });
    let nom = row().h(RANGEE - 1.0).grow(1.0).min_w(0.0).gap(8.0).items_center()
        .child(el().size(13.0, 13.0).fill(rgb(k.couleur)).border(1.0, encre))
        .child(mot(nom_calque(k), 15.0, 600.0, encre).single_line().grow(1.0).min_w(0.0));
    let nom = appuyable(nom, &format!("calque/{id}/nom"), &format!("Choisir {}", nom_calque(k)), true, th, move |s: &mut Etat| s.choisir(Some(id)));
    row().w_full().h(RANGEE).pb(1.0).child(row().w_full().h(RANGEE - 1.0).fill(if choisi { th.choix } else { th.piste }).child(oeil).child(nom))
}

/// Les losanges d'un réglage, reliés par un trait.
fn cles(s: &Etat, k: &Calque, p: Propriete, debut: Images, y: f32) -> Vec<El> {
    const L: f32 = 22.0;
    let th = &s.theme;
    let id = k.id;
    let place = |t: f64| {
        let t = t as Images;
        let vise = s.motion.vers.filter(|_| s.motion.cle == Some((p, t))).unwrap_or(t);
        s.x(debut + vise)
    };
    let v = &k.valeur(p).cles;
    let mut r = vec![];
    if let [a, .., b] = v.as_slice() {
        let (a, b) = (place(a.t), place(b.t));
        r.push(el().absolute(a, y + LIGNE / 2.0 - 1.0).size((b - a).max(0.0), 2.0).fill(th.attenue));
    }
    r.extend(v.iter().map(|c| {
        let t = c.t as Images;
        let choisie = s.motion.cle == Some((p, t));
        let m = [L / 2.0, LIGNE / 2.0];
        let mut dessin = Shape::new();
        if choisie {
            dessin = dessin.fill(losange(m[0], m[1], 10.0), th.encre);
        }
        dessin = dessin.fill(losange(m[0], m[1], 7.0), if choisie { th.exporter } else { th.encre });
        // Au tout début du calque, le losange reste entier au bord de la liste.
        let x = place(c.t);
        let gauche = if x > -1.0 { (x - L / 2.0).max(-3.0) } else { x - L / 2.0 };
        el().key(format!("losange/{id}/{}/{t}", nom(p))).role("button").label(format!("{} à {}", nom(p), temps(k.debut + t, true)))
            .absolute(gauche, y).size(L, LIGNE).cursor(Cursor::Grab).shape(dessin)
            .on_drag(move |s: &mut Etat, d: &mut Drag, _| s.tirer_cle(d, id, p, t))
    }));
    r
}

/// Le mouvement entre le losange choisi et le suivant.
fn courbe(s: &Etat) -> El {
    const H: f32 = 84.0;
    let th = &s.theme;
    let phrase = |t: &'static str| mot(t, 15.0, 500.0, th.attenue).wrap();
    let c = col().w_full().padding(12.0).gap(10.0);
    let choisie = s.calque_choisi().zip(s.motion.cle).and_then(|(k, (p, t))| Some((k, p, cle_a(k, p, t)?)));
    let c = match choisie {
        None => c.child(grand_titre(th, "Mouvement"))
            .child(phrase("Le losange d'un réglage garde sa valeur à ce moment. Posez-en deux : entre les deux, ça bouge.")),
        Some((k, p, i)) => {
            let cles = &k.valeur(p).cles;
            // Le dernier losange montre le mouvement qui y mène.
            let i = i.min(cles.len().saturating_sub(2));
            let c = c.child(grand_titre(th, &format!("Mouvement : {}", nom(p))));
            let c = if cles.len() < 2 {
                c.child(phrase("Avancez la barre blanche, puis changez ce réglage : un deuxième losange se pose et le calque bouge."))
            } else {
                let actuelle = cles[i].courbe;
                let points: Vec<_> = (0..=48).map(|n| {
                    let x = f64::from(n) / 48.0;
                    [10.0 + x as f32 * (DEDANS - 20.0), H - 14.0 - actuelle.valeur(x) as f32 * (H - 34.0)]
                }).collect();
                let dessin = Shape::new()
                    .rect([10.0, H - 14.0, DEDANS - 20.0, 1.0], th.ligne).rect([10.0, 20.0, DEDANS - 20.0, 1.0], th.ligne)
                    .stroke(points, 4.0, th.exporter);
                let choix = [("Régulier", Courbe::DROITE), ("Doux", Courbe::DOUCE), ("Rebond", Courbe::REBOND), ("Sec", Courbe::SORTIE)];
                c.child(el().size(DEDANS, H).fill(th.champ).shape(dessin)).child(
                    row().w_full().flex_wrap().gap(6.0).children(choix.into_iter().map(|(n, v)| {
                        bouton(n, None, n).allure(if v == actuelle { Allure::Fort } else { Allure::Normal }).el(th, move |s: &mut Etat| {
                            s.modifier_calque("courbe", |c| c.valeur_mut(p).cles[i].courbe = v);
                            s.film.finir();
                        }).w(120.0)
                    })),
                )
            };
            c.child(bouton("losange/enlever", Some(&ic::CORBEILLE), "Enlever ce losange").el(th, |s: &mut Etat| s.enlever_cle()))
        }
    };
    col().key("motion/courbe").w(DROITE).shrink_by(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default()).child(c)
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
        assert!(dans(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], 5.0, 5.0));
        assert!(!dans(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], 11.0, 5.0));
    }
}
