//! Le bas de la page Motion : la scène ouverte, ses calques, leurs losanges et la courbe.

use super::apercu::TUILE;
use super::panneaux::teinte;
use super::{cle_a, losange, nom, nom_calque};
use crate::etat::Etat;
use crate::frise::{BARRE, attrapable, barre, liste, roue, tirer_la_barre};
use crate::icones as ic;
use crate::theme::{appuyable, bouton, mot, temps};
use crate::timeline::{REGLE, bandeau, clip, guide};
use crate::vue::{grand_titre, part_du_bas, rgb};
use anim::Courbe;
use projet::{Action, Calque, Forme, Images, Propriete};
use rune::{Color, Cursor, Cx, Drag, El, Phase, Shape, Tx, WheelEvent, col, el, icon, row, spacer};

const NOMS: f32 = 190.0;
const RANGEE: f32 = 33.0;
const LIGNE: f32 = 28.0;

pub fn calques(s: &Etat, cx: &Cx<Etat>) -> El {
    let th = &s.theme;
    *s.ecran.borrow_mut() = format!("{:?} points", cx.window_size());
    let normal = (cx.window_size().1 * 0.34).clamp(200.0, 310.0);
    let haut = normal * part_du_bas(s, cx, 0.0, normal);

    let mut noms = col().w(NOMS).shrink_by(0.0);
    let mut fonds = col().absolute(0.0, 0.0).w_full();
    let mut dessus = vec![];
    let mut y = 0.0;
    for k in s.projet().calques.iter().rev().filter(|k| Some(k.scene) == s.scene) {
        let choisi = s.est_choisi(k.id);
        noms = noms.child(entete(s, k, choisi));
        fonds = fonds.child(el().w_full().h(RANGEE).pb(1.0).child(el().w_full().h(RANGEE - 1.0).fill(th.piste)));
        let (d, l) = s.place(k.id, k.debut, k.duree);
        let [r, v, b] = if k.forme == Forme::Image { [0.0; 3] } else { k.teinte(0).map(f32::from) };
        let encre = Color::srgb(if r * 0.3 + v * 0.59 + b * 0.11 > 110.0 { 0x17181c } else { 0xffffff });
        let barre = clip(s, k.id, d, l, (y, RANGEE), teinte(k, Color::srgb(0x505764)), encre, nom_calque(k), Some(zones(s, k, l)));
        dessus.push(if k.visible { barre } else { barre.opacity(0.4) });
        y += RANGEE;
        // Plusieurs calques choisis : aucun ne se déplie.
        if s.choix != Some(k.id) || !s.aussi.is_empty() {
            continue;
        }
        if !matches!(k.forme, Forme::Image | Forme::Camera) {
            noms = noms.child(row().w_full().h(LIGNE).pl(46.0).items_center().child(mot("Couleur", 14.0, 500.0, th.attenue)));
            fonds = fonds.child(el().w_full().h(LIGNE).child(el().absolute(0.0, LIGNE - 1.0).w_full().h(1.0).fill(th.ligne)));
            dessus.extend(teintes(s, k, d, y));
            y += LIGNE;
        }
        for p in k.reglages() {
            noms = noms.child(row().w_full().h(LIGNE).pl(46.0).items_center().child(mot(nom(p), 14.0, 500.0, th.attenue)));
            fonds = fonds.child(el().w_full().h(LIGNE).child(el().absolute(0.0, LIGNE - 1.0).w_full().h(1.0).fill(th.ligne)));
            dessus.extend(cles(s, k, p, d, y));
            y += LIGNE;
        }
    }
    if y == 0.0 {
        noms = noms.child(row().h(RANGEE).pl(12.0).items_center().child(mot("Aucun calque", 15.0, 500.0, th.attenue)));
    }

    // Sur les calques, la molette seule défile de haut en bas.
    let roue_liste = |s: &mut Etat, e: WheelEvent, tx: &mut Tx| (e.mods.cmd || e.dx.abs() > e.dy.abs()) && roue(s, e, tx);
    let regle = row().w_full().h(REGLE).shrink_by(0.0).child(el().w(NOMS).shrink_by(0.0)).child(
        bandeau(s, "motion/regle", REGLE),
    );
    let h = y.max(haut - 54.0 - REGLE - BARRE);
    let pistes = attrapable(el().key("motion/pistes").grow(1.0).min_w(0.0).h(h).clip_soft(0.0)).on_wheel(roue_liste)
        .child(fonds)
        .child(el().key("motion/fond").absolute(0.0, 0.0).w_full().h(h).cursor(Cursor::Pointer).on_drag(tirer_la_barre))
        .children(dessus)
        .children(guide(s, h))
        .child(el().absolute(0.0, 0.0).size(2.0, h).fill(th.tete).live_offset(&s.tete));
    let outils = row().w_full().h(54.0).shrink_by(0.0).gap(8.0).items_center()
        .child(scenes(s, cx.window_size().0 >= 1000.0))
        .children(crate::scenes::bouton_poser(s, cx.window_size().0 >= 1200.0))
        .child(spacer())
        .children((!s.scene.is_some_and(|x| s.projet().est_rangee(x))).then(|| bouton("motion/derriere", Some(if s.derriere { &ic::OEIL } else { &ic::OEIL_BARRE }), if cx.window_size().0 >= 1200.0 { "Film derrière" } else { "" })
            .aide("Montrer le film derrière la scène")
            .el(th, |s: &mut Etat| {
                s.derriere = !s.derriere;
                s.aller(s.position);
            })
            .checked(s.derriere)))
        .child(bouton("motion/aimant", Some(&ic::AIMANT), "").aide("Aimant : coller aux autres calques et aux losanges").fort_si(s.aimant)
            .el(th, |s: &mut Etat| s.aimant = !s.aimant).checked(s.aimant))
        .child(bouton("motion/large", Some(&ic::ZOOM_MOINS), "").aide("Voir plus large").el(th, |s: &mut Etat| s.zoomer(0.7)))
        .child(bouton("motion/pres", Some(&ic::ZOOM_PLUS), "").aide("Voir de plus près").el(th, |s: &mut Etat| s.zoomer(1.4)))
        .child(bouton("motion/tout", None, "Tout voir").el(th, |s: &mut Etat| s.voir_tout()));
    row().w_full().h(haut).shrink_by(0.0).gap(4.0).items_stretch()
        .child(col().grow(1.0).min_w(0.0).min_h(0.0).px(12.0).fill(th.timeline)
            .child(outils)
            .child(regle)
            .child(liste(s, "motion/liste", NOMS + s.largeur.get(), haut - 54.0 - REGLE - BARRE, h, row().w_full().child(noms).child(pistes)))
            .child(row().w_full().h(BARRE).shrink_by(0.0).child(el().w(NOMS).shrink_by(0.0)).child(barre(s, "motion/barre"))))
}

/// Passer d'une scène à l'autre, en ajouter une.
fn scenes(s: &Etat, large: bool) -> El {
    let th = &s.theme;
    let p = s.projet();
    // Des copies liées sont une seule scène.
    let groupes = p.scenes_de_medias();
    let toutes: Vec<_> = groupes.iter().map(|x| x.id).collect();
    let ici = s.scene.and_then(|id| toutes.iter().position(|x| p.copies(id).any(|c| c.id == *x)));
    let aller = |cle: &'static str, icone, aide: &'static str, vers: Option<projet::Id>| {
        bouton(cle, Some(icone), "").aide(aide).actif(vers.is_some()).el(th, move |s: &mut Etat| {
            if let Some(id) = vers {
                s.ouvrir_scene(id);
            }
        })
    };
    let avant = ici.and_then(|i| i.checked_sub(1)).map(|i| toutes[i]);
    let apres = ici.and_then(|i| toutes.get(i + 1).copied());
    let titre = match ici {
        None => "Aucune scène".into(),
        Some(i) => {
            let nom = &groupes[i].nom;
            if nom.is_empty() { format!("Scène {} sur {}", i + 1, toutes.len()) } else { format!("{nom} ({} sur {})", i + 1, toutes.len()) }
        }
    };
    let mut r = row().gap(8.0).items_center();
    if toutes.len() > 1 {
        r = r.child(aller("scene/avant", &ic::GAUCHE, "Scène précédente", avant));
    }
    // Un fond couvre toute l'image : ce bouton reste le moyen sûr de revenir à la scène.
    let nom = row().h(38.0).px(8.0).items_center().child(grand_titre(th, &titre));
    r = r.child(appuyable(nom, "scene/nom", "Régler cette scène", ici.is_some(), th, |s: &mut Etat| s.choisir(None)));
    if toutes.len() > 1 {
        r = r.child(aller("scene/apres", &ic::DROITE, "Scène suivante", apres));
    }
    r = r.child(bouton("scene/neuve", Some(&ic::PLUS), if large { "Nouvelle scène" } else { "" }).aide("Nouvelle scène").el(th, |s: &mut Etat| s.nouvelle_scene()));
    if ici.is_some() && large {
        r = r.child(bouton("scene/dupliquer", Some(&ic::COPIER), "").aide("Dupliquer cette scène").el(th, |s: &mut Etat| s.dupliquer_scene()));
    }
    if let Some(id) = s.scene.filter(|_| ici.is_some()) {
        r = r.child(bouton("scene/supprimer", Some(&ic::CORBEILLE), "").aide("Supprimer cette scène").el(th, move |s: &mut Etat| s.demander_supprimer_scene(id)));
    }
    r
}

/// En bas de la barre : la place de l'entrée et de la sortie, une vague pour l'effet continu, et ses losanges quand il n'est pas déplié.
fn zones(s: &Etat, k: &Calque, duree: Images) -> El {
    let large = |d: Images| d.min(duree / 2) as f32 * s.echelle;
    let mut forme = Shape::new();
    if let Some(p) = k.entree {
        forme = forme.rect([0.0, RANGEE - 9.0, large(p.duree), 5.0], s.theme.motion);
    }
    if let Some(p) = k.sortie {
        forme = forme.rect([duree as f32 * s.echelle - 1.0 - large(p.duree), RANGEE - 9.0, large(p.duree), 5.0], s.theme.motion);
    }
    if k.continu.is_some() {
        let long = |p: Option<projet::Passage>| p.map_or(0.0, |p| large(p.duree));
        let (a, b) = (long(k.entree) + 2.0, duree as f32 * s.echelle - 3.0 - long(k.sortie));
        // De près, une barre fait des milliers de points : les bosses s'espacent.
        let n = ((b - a) / 5.0).clamp(0.0, 600.0) as usize;
        if n > 1 {
            let vague: Vec<_> = (0..=n).map(|i| [a + (b - a) * i as f32 / n as f32, RANGEE - if i % 2 == 0 { 5.0 } else { 9.0 }]).collect();
            forme = forme.stroke(vague.clone(), 4.0, s.theme.noir).stroke(vague, 2.0, s.theme.motion);
        }
    }
    if s.choix != Some(k.id) {
        let mut moments: Vec<_> = k.moments().filter(|t| *t < duree).collect();
        moments.sort_unstable();
        moments.dedup();
        for t in moments {
            let x = t as f32 * s.echelle;
            forme = forme.fill(losange(x, RANGEE - 9.0, 6.0), s.theme.noir).fill(losange(x, RANGEE - 9.0, 4.5), Color::srgb(0xffffff));
        }
    }
    el().absolute(0.0, 0.0).w_full().h_full().shape(forme)
}

/// Les losanges de couleur, chacun rempli de sa couleur.
fn teintes(s: &Etat, k: &Calque, debut: Images, y: f32) -> Vec<El> {
    let th = &s.theme;
    let mut r = vec![];
    if let [a, .., b] = k.couleurs.as_slice() {
        let (a, b) = (s.x(debut + a.t), s.x(debut + b.t));
        r.push(el().absolute(a, y + LIGNE / 2.0 - 1.0).size((b - a).max(0.0), 2.0).fill(th.attenue));
    }
    let xs: Vec<_> = k.couleurs.iter().map(|c| s.x(debut + c.t)).collect();
    r.extend(k.couleurs.iter().enumerate().map(|(i, c)| {
        let (gauche, m) = prise(&xs, i);
        let choisie = s.motion.teinte == Some(i);
        let dessin = Shape::new()
            .fill(losange(m, LIGNE / 2.0, if choisie { 11.0 } else { 9.0 }), if choisie { th.exporter } else { th.encre })
            .fill(losange(m, LIGNE / 2.0, 6.5), rgb(c.couleur));
        el().key(format!("losange/{}/couleur/{i}", k.id)).role("button").label(format!("Couleur à {}", temps(c.t, true)))
            .absolute(gauche, y).size(2.0 * m, LIGNE).cursor(Cursor::Grab).shape(dessin)
            .on_drag(move |s: &mut Etat, d: &mut Drag, tx| s.tirer_teinte(d, tx, i))
    }));
    r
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
    }).help(&*aide);
    let nom = row().h(RANGEE - 1.0).grow(1.0).min_w(0.0).gap(8.0).items_center()
        .child(el().size(13.0, 13.0).fill(teinte(k, th.attenue)).border(1.0, encre))
        .child(mot(nom_calque(k), 15.0, 600.0, encre).truncate().grow(1.0).min_w(0.0));
    let nom = appuyable(nom, &format!("calque/{id}/nom"), &format!("Choisir {}", nom_calque(k)), true, th, move |s: &mut Etat, tx: &mut Tx| {
        let m = tx.mods();
        let ajoute = m.cmd || m.shift;
        s.prendre(id, ajoute);
        if !ajoute {
            s.aussi.clear();
        }
    });
    row().w_full().h(RANGEE).pb(1.0).child(row().w_full().h(RANGEE - 1.0).fill(if choisi { th.choix } else { th.piste }).child(oeil).child(nom))
}

/// Zone à attraper autour du losange `i` : son bord gauche et sa moitié. Plus large que le dessin,
/// sauf si un voisin est tout près.
fn prise(xs: &[f32], i: usize) -> (f32, f32) {
    let voisins = [i.checked_sub(1).map(|j| xs[i] - xs[j]), xs.get(i + 1).map(|x| x - xs[i])];
    let m = voisins.into_iter().flatten().fold(16.0f32, |m, ecart| m.min(ecart / 2.0)).max(11.0);
    // Au tout début du calque, le losange reste entier au bord de la liste.
    (if xs[i] > -1.0 { (xs[i] - m).max(8.0 - m) } else { xs[i] - m }, m)
}

/// Les losanges d'un réglage, reliés par un trait.
fn cles(s: &Etat, k: &Calque, p: Propriete, debut: Images, y: f32) -> Vec<El> {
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
    let xs: Vec<_> = v.iter().map(|c| place(c.t)).collect();
    r.extend(v.iter().enumerate().map(|(i, c)| {
        let (gauche, milieu) = prise(&xs, i);
        let t = c.t as Images;
        let choisie = s.motion.cle == Some((p, t));
        let m = [milieu, LIGNE / 2.0];
        let mut dessin = Shape::new();
        if choisie {
            dessin = dessin.fill(losange(m[0], m[1], 10.0), th.encre);
        }
        dessin = dessin.fill(losange(m[0], m[1], 7.0), if choisie { th.exporter } else { th.encre });
        el().key(format!("losange/{id}/{}/{t}", nom(p))).role("button").label(format!("{} à {}", nom(p), temps(t, true)))
            .absolute(gauche, y).size(2.0 * milieu, LIGNE).cursor(Cursor::Grab).shape(dessin)
            .on_drag(move |s: &mut Etat, d: &mut Drag, tx| s.tirer_cle(d, tx, id, p, t))
    }));
    r
}

/// Dessin de la courbe : hauteur, et ce qu'elle montre sous 0 et au-dessus de 1.
const HAUTEUR: f32 = 120.0;
/// « Dépasse » a une poignée à 1,56 : elle doit rester dans le cadre.
const DEPASSE: f32 = 0.65;

fn point(l: f32, x: f64, y: f64) -> [f32; 2] {
    [10.0 + x as f32 * (l - 20.0), HAUTEUR * (1.0 + DEPASSE - y as f32) / (1.0 + 2.0 * DEPASSE)]
}

fn valeur(l: f32, [x, y]: [f32; 2]) -> (f64, f64) {
    let v = 1.0 + DEPASSE - y / HAUTEUR * (1.0 + 2.0 * DEPASSE);
    (f64::from((x - 10.0) / (l - 20.0)).clamp(0.0, 1.0), f64::from(v.clamp(-DEPASSE, 1.0 + DEPASSE)))
}

/// Tire une des deux poignées d'une courbe.
fn tirer_courbe(s: &mut Etat, d: &Drag, c: Courbe, change: &impl Fn(&mut Etat, Courbe, bool)) {
    if d.phase == Phase::Down {
        let loin = |x, y| { let q = point(d.w, x, y); (q[0] - d.x).hypot(q[1] - d.y) };
        s.motion.seconde = Some(loin(c.2, c.3) < loin(c.0, c.1));
        return;
    }
    if d.phase == Phase::Move && let Some(seconde) = s.motion.seconde {
        let (x, y) = valeur(d.w, [d.x, d.y]);
        change(s, if seconde { Courbe(c.0, c.1, x, y) } else { Courbe(x, y, c.2, c.3) }, false);
        return;
    }
    s.motion.seconde = None;
    s.film.finir();
    if d.cancelled() {
        s.annuler();
    }
}

/// Une courbe à tirer par ses deux carrés, puis six allures prêtes. Sans courbe, seulement les six.
/// `change` reçoit la courbe voulue, et vrai si elle vient d'un clic sur une allure.
pub fn editeur(s: &Etat, cle: &'static str, actuelle: Option<Courbe>, change: impl Fn(&mut Etat, Courbe, bool) + Clone + 'static) -> Vec<El> {
    let th = &s.theme;
    let large = s.dedans();
    let dessin = actuelle.map(|c| {
        let point = |x, y| point(large, x, y);
        let points: Vec<_> = (0..=48).map(|n| {
            let x = f64::from(n) / 48.0;
            point(x, c.valeur(x))
        }).collect();
        let (bas, haut) = (point(0.0, 0.0), point(1.0, 1.0));
        let (a, b) = (point(c.0, c.1), point(c.2, c.3));
        let carre = |[x, y]: [f32; 2]| [x - 6.0, y - 6.0, 12.0, 12.0];
        let dessin = Shape::new()
            .rect([10.0, bas[1], large - 20.0, 1.0], th.ligne).rect([10.0, haut[1], large - 20.0, 1.0], th.ligne)
            .stroke([bas, a], 2.0, th.attenue).stroke([haut, b], 2.0, th.attenue)
            .stroke(points, 4.0, th.exporter)
            .rect(carre(a), th.encre).rect(carre(b), th.encre);
        let change = change.clone();
        el().key(format!("{cle}/dessin")).role("img").label("Courbe du mouvement, à tirer par ses deux carrés")
            .size(large, HAUTEUR).fill(th.champ).shape(dessin).cursor(Cursor::Grab).clip_soft(0.0)
            .on_drag(move |s: &mut Etat, d: &mut Drag, _| tirer_courbe(s, d, c, &change))
    });
    let choix = [
        ("Régulier", Courbe::DROITE), ("Doux", Courbe::DOUCE), ("Accélère", Courbe::ENTREE),
        ("Ralentit", Courbe::SORTIE), ("Dépasse", Courbe::REBOND), ("Prend l'élan", Courbe::ELAN),
    ];
    let allures = row().w_full().flex_wrap().gap(6.0).children(choix.into_iter().map(|(n, v)| {
        let choisi = Some(v) == actuelle;
        let e = row().size(TUILE, 38.0).center().fill(if choisi { th.choix } else { th.bouton })
            .child(mot(n, 13.0, 600.0, if choisi { th.sur_choix } else { th.encre }));
        let change = change.clone();
        appuyable(e, &format!("{cle}/{n}"), n, true, th, move |s: &mut Etat| change(s, v, true)).checked(choisi)
    }));
    // Les allures d'abord : tirer la courbe est pour qui veut plus.
    [Some(allures), dessin].into_iter().flatten().collect()
}

/// Le mouvement entre le losange choisi et le suivant.
pub fn courbe(s: &Etat) -> El {
    let th = &s.theme;
    let phrase = |t: &'static str| mot(t, 15.0, 500.0, th.attenue).wrap();
    let c = col().w_full().gap(10.0);
    let choisie = s.calque_choisi().zip(s.motion.cle).and_then(|(k, (p, t))| Some((k, p, cle_a(k, p, t)?)));
    match choisie {
        None => c.child(grand_titre(th, "Mouvement à la main"))
            .child(phrase("Dans « Réglages », cliquez sur le losange d'un réglage. Avancez la barre blanche, puis changez ce réglage : le calque va de l'un à l'autre."))
            .child(phrase("Cliquez ensuite sur un losange, dans la timeline, pour choisir comment ça bouge.")),
        Some((k, p, i)) => {
            let cles = &k.valeur(p).cles;
            // Le dernier losange montre le mouvement qui y mène.
            let i = i.min(cles.len().saturating_sub(2));
            let c = c.child(row().w_full().gap(8.0).items_center()
                .child(mot(nom(p), 19.0, 800.0, th.encre).truncate().grow(1.0).min_w(0.0))
                .child(bouton("losange/enlever", None, "Enlever").aide("Enlever ce losange").el(th, |s: &mut Etat| s.enlever_cle())));
            if cles.len() < 2 {
                c.child(phrase("Avancez la barre blanche, puis changez ce réglage : un deuxième losange se pose et le calque bouge."))
            } else {
                c.children(editeur(s, "courbe", Some(cles[i].courbe), move |s: &mut Etat, voulue, choix| {
                    s.modifier_calque("courbe", |k| if let Some(cle) = k.valeur_mut(p).cles.get_mut(i) {
                        cle.courbe = voulue;
                    });
                    if choix {
                        s.film.finir();
                    }
                }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{point, prise, valeur};

    #[test]
    fn les_losanges_se_prennent_de_loin_sans_voler_le_clic_du_voisin() {
        assert_eq!(prise(&[100.0], 0), (84.0, 16.0));
        assert_eq!(prise(&[100.0, 126.0], 1), (113.0, 13.0));
        assert_eq!(prise(&[0.0], 0), (-8.0, 16.0), "entier au bord");
    }

    #[test]
    fn la_souris_retrouve_le_point_de_la_courbe() {
        for (x, y) in [(0.0, 0.0), (0.3, 1.2), (1.0, 1.0)] {
            let (a, b) = valeur(246.0, point(246.0, x, y));
            assert!((a - x).abs() < 1e-3 && (b - y).abs() < 1e-3, "{a} {b}");
        }
        assert_eq!(valeur(246.0, [-50.0, 99999.0]).0, 0.0);
    }
}
