//! La profondeur et la lumière dans la fiche : la caméra d'une scène, les ombres, les dégradés, la vitesse.

use super::calques::editeur;
use crate::etat::Etat;
use crate::icones as ic;
use crate::theme::{Curseur, Unite, appuyable, bouton, mot};
use crate::vue::couleurs;
use projet::{Action, Calque, Cle, Courbe, Effet, Forme, Id, Propriete, Valeur};
use rune::{El, Icon, col, icon, row};

/// Ce que change la palette de la fiche.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Cible {
    #[default]
    Couleur,
    Degrade,
    Contour,
}

/// Un mouvement de caméra prêt : le réglage qui change, sa valeur au départ et à l'arrivée quand la
/// force est de 100 %.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Trajet {
    Avance,
    Recule,
    Droite,
    Gauche,
    Monte,
    Descend,
}

/// Part vite, puis n'arrête jamais tout à fait : l'image vit jusqu'au bout.
const ALLURE: Courbe = Courbe(0.3, 0.35, 0.45, 0.95);
const TRAJETS: [(Trajet, &str, &Icon); 6] = [
    (Trajet::Avance, "Avance", &ic::ZOOM_PLUS), (Trajet::Recule, "Recule", &ic::ZOOM_MOINS), (Trajet::Droite, "À droite", &ic::DROITE),
    (Trajet::Gauche, "À gauche", &ic::GAUCHE), (Trajet::Monte, "Monte", &ic::HAUT), (Trajet::Descend, "Descend", &ic::BAS),
];

impl Trajet {
    fn va(self, force: f64) -> (Propriete, f64, f64) {
        let (d, z) = (0.1 * force, 1.0 + 0.35 * force);
        match self {
            Self::Avance => (Propriete::Taille, 1.0, z),
            Self::Recule => (Propriete::Taille, z, 1.0),
            Self::Droite => (Propriete::X, 0.5 - d, 0.5 + d),
            Self::Gauche => (Propriete::X, 0.5 + d, 0.5 - d),
            Self::Monte => (Propriete::Y, 0.5 + d, 0.5 - d),
            Self::Descend => (Propriete::Y, 0.5 - d, 0.5 + d),
        }
    }
}

/// Remplace le trajet de la caméra. Sans trajet, elle reste au milieu.
fn conduire(c: &mut Calque, trajet: Option<(Trajet, f64)>) {
    for (p, repos) in [(Propriete::X, 0.5), (Propriete::Y, 0.5), (Propriete::Taille, 1.0)] {
        *c.valeur_mut(p) = Valeur { base: repos, cles: vec![] };
    }
    if let Some((t, force)) = trajet {
        let (p, de, vers) = t.va(force);
        let fin = f64::from(c.duree.saturating_sub(1));
        *c.valeur_mut(p) = Valeur { base: de, cles: [(0.0, de), (fin, vers)].map(|(t, valeur)| Cle { t, valeur, courbe: ALLURE }).to_vec() };
    }
}

/// Le trajet prêt que suit cette caméra, et sa force. `None` : immobile, ou réglée à la main.
fn trajet(c: &Calque) -> Option<(Trajet, f64)> {
    TRAJETS.into_iter().find_map(|(t, ..)| {
        let (p, de, vers) = t.va(1.0);
        let [a, b] = &c.valeur(p).cles[..] else { return None };
        let force = (b.valeur - a.valeur) / (vers - de);
        (force > 0.0 && (t.va(force).1 - a.valeur).abs() < 1e-3).then_some((t, force))
    })
}

/// Du plus loin au plus proche, dans l'ordre des calques. Un réglage animé à la main reste.
pub(super) fn etager(s: &Etat, scene: Id) -> Vec<Calque> {
    let siens: Vec<_> = s.projet().calques.iter().filter(|c| c.scene == scene && !matches!(c.forme, Forme::Fond | Forme::Camera)).collect();
    let dernier = siens.len().saturating_sub(1).max(1) as f64;
    let mut loins: Vec<f64> = vec![];
    for (i, c) in siens.iter().enumerate() {
        // Un texte posé sur une forme va avec elle : la caméra ne doit pas les séparer.
        let [g, h, d, b] = s.boite(c);
        let porte = siens[..i].iter().rposition(|f| {
            let [fg, fh, fd, fb] = s.boite(f);
            c.forme == Forme::Texte && !matches!(f.forme, Forme::Texte | Forme::Lueur) && fg <= g && fh <= h && fd >= d && fb >= b
        });
        // Seul, un calque reste sur l'image. Sinon : de 0,9 au fond à -0,2 devant.
        let loin = if siens.len() == 1 { 0.0 } else { 0.9 - 1.1 * i as f64 / dernier };
        loins.push(porte.map_or((loin * 100.0).round() / 100.0, |i| loins[i]));
    }
    siens.into_iter().zip(loins).filter(|(c, _)| c.profondeur.cles.is_empty()).map(|(c, loin)| Calque { profondeur: Valeur::fixe(loin), ..c.clone() }).collect()
}

/// Ce qu'un calque neuf a de plus dans l'app : un peu de relief, sans rien régler.
pub(super) fn habiller(c: &mut Calque) {
    match c.forme {
        Forme::Fond => (c.couleur, c.degrade, c.degrade_angle) = ([16, 20, 42], Some([58, 66, 138]), 60.0),
        Forme::Texte | Forme::Lueur => {}
        Forme::Camera => {
            conduire(c, Some((Trajet::Avance, 0.6)));
            (c.flou, c.flou_mouvement) = (0.25, 0.5);
        }
        _ => c.ombre = 0.4,
    }
    if matches!(c.forme, Forme::Carre | Forme::Cadre) {
        c.arrondi = 0.18;
    }
}

/// Un réglage de 0 à 100 %, sans losange.
fn part(s: &Etat, cle: &'static str, nom: &'static str, valeur: f64, max: f32, change: fn(&mut Calque, f64)) -> El {
    let curseur = Curseur { cle, nom, valeur: valeur as f32, min: 0.0, max, unite: Unite::Pourcent, repos: Some(0.0) };
    curseur.el(&s.theme, s.dedans(), move |s: &mut Etat, v: f32, fini| {
        // Un curseur tiré tout à gauche n'éteint pas toujours tout à fait : au pas près, c'est zéro.
        s.modifier_calque(cle, |c| change(c, (f64::from(v) * 1000.0).round() / 1000.0));
        if fini {
            s.film.finir();
        }
    })
}

/// Un choix qui s'allume et s'éteint.
fn bascule(s: &Etat, cle: &'static str, titre: &'static str, aide: &'static str, mis: bool, change: fn(&mut Calque, bool)) -> El {
    bouton(cle, None, titre).aide(aide).fort_si(mis).el(&s.theme, move |s: &mut Etat| {
        s.modifier_calque(cle, |c| change(c, !mis));
        s.film.finir();
    }).checked(mis).w(120.0)
}

/// Ce qu'on peut colorer sur ce calque.
fn cibles(k: &Calque) -> &'static [(Cible, &'static str)] {
    match k.forme {
        f if Forme::AUTOCOLLANTS.contains(&f) => &[(Cible::Couleur, "Couleur")],
        Forme::Fond | Forme::Lueur => &[(Cible::Couleur, "Couleur"), (Cible::Degrade, "Dégradé")],
        Forme::Image => &[(Cible::Contour, "Contour")],
        _ => &[(Cible::Couleur, "Couleur"), (Cible::Degrade, "Dégradé"), (Cible::Contour, "Contour")],
    }
}

/// Une seule palette, pour la couleur, la fin du dégradé ou le contour. `couleur` dessine la première.
pub fn teintes(s: &Etat, k: &Calque, couleur: impl FnOnce() -> El) -> El {
    let th = &s.theme;
    let cibles = cibles(k);
    let ouverte = cibles.iter().find(|c| c.0 == s.motion.cible).unwrap_or(&cibles[0]).0;
    let c = col().w_full().gap(10.0).children((cibles.len() > 1).then(|| row().w_full().children(cibles.iter().map(|&(cible, titre)| {
        let choisi = cible == ouverte;
        let mis = match cible {
            Cible::Couleur => false,
            Cible::Degrade => k.degrade.is_some(),
            Cible::Contour => k.contour > 0.0 || k.vide,
        };
        let e = row().grow(1.0).h(36.0).gap(5.0).items_center().justify_center()
            .border_sides([0.0, 0.0, 4.0, 0.0], if choisi { th.choix } else { th.ligne })
            .child(mot(titre, 15.0, 700.0, if choisi { th.encre } else { th.attenue }))
            .children(mis.then(|| super::apercu::pastille(s)));
        appuyable(e, &format!("cible/{titre}"), titre, true, th, move |s: &mut Etat| s.motion.cible = cible).role("tab")
    }))));
    match ouverte {
        Cible::Couleur => c.child(couleur()),
        Cible::Degrade => {
            let ote = k.degrade.map(|_| bouton("degrade/enlever", None, "Enlever").aide("Enlever le dégradé").el(th, |s: &mut Etat| {
                s.modifier_calque("dégradé", |c| c.degrade = None);
                s.film.finir();
            }));
            let c = c.child(couleurs(s, k.degrade.unwrap_or(k.couleur), ote, |s, rvb| s.modifier_calque("dégradé", |c| c.degrade = Some(rvb))));
            if k.degrade.is_none() {
                return c.child(mot("Choisissez la couleur d'arrivée.", 14.0, 500.0, th.attenue).wrap());
            }
            if k.forme == Forme::Lueur {
                return c;
            }
            let angle = Curseur { cle: "dégradé/angle", nom: "Direction", valeur: k.degrade_angle as f32, min: -180.0, max: 180.0, unite: Unite::Degres, repos: Some(90.0) }
                .el(th, s.dedans(), |s: &mut Etat, v: f32, fini| {
                    s.modifier_calque("direction", |c| c.degrade_angle = f64::from(v));
                    if fini {
                        s.film.finir();
                    }
                });
            c.child(bascule(s, "dégradé/rond", "Du milieu", "Le dégradé part du milieu", k.degrade_rond, |c, v| c.degrade_rond = v))
                .children((!k.degrade_rond).then_some(angle))
        }
        Cible::Contour => {
            let c = c.child(couleurs(s, k.contour_couleur, None, |s, rvb| s.modifier_calque("contour", |c| {
                c.contour_couleur = rvb;
                // Choisir sa couleur le montre.
                if c.contour == 0.0 {
                    c.contour = 0.03;
                }
            }))).child(part(s, "contour/épaisseur", "Épaisseur du contour", k.contour, 0.2, |c, v| c.contour = v));
            if k.forme == Forme::Image { c } else { c.child(bascule(s, "contour/vide", "Vide", "Garder seulement le contour", k.vide, |c, v| c.vide = v)) }
        }
    }
}

/// Ombre, halo, coins et flou, puis le reste derrière « Avancé ».
pub fn lumiere(s: &Etat, k: &Calque, c: El) -> El {
    let coins = matches!(k.forme, Forme::Carre | Forme::Cadre | Forme::Image | Forme::Triangle | Forme::Etoile | Forme::Hexagone | Forme::Fleche | Forme::Trait);
    let ambiance = matches!(k.forme, Forme::Fond | Forme::Lueur);
    let c = c.children(coins.then(|| part(s, "coins", "Coins ronds", k.arrondi, 1.0, |c, v| c.arrondi = v)));
    let c = if ambiance { c } else {
        c.child(part(s, "ombre", "Ombre", k.ombre, 1.0, |c, v| c.ombre = v))
            .child(part(s, "halo", "Halo", k.halo, 1.0, |c, v| c.halo = v))
            .child(part(s, "flou", "Flou", k.flou, 1.0, |c, v| c.flou = v))
    };
    c.children((k.forme == Forme::Fond).then(|| part(s, "grain", "Grain de film", k.grain, 1.0, |c, v| c.grain = v)))
}

/// Derrière « Avancé ».
pub fn trainee(s: &Etat, k: &Calque) -> Option<El> {
    (!matches!(k.forme, Forme::Fond | Forme::Lueur)).then(|| part(s, "traînée", "Flou de mouvement", k.flou_mouvement, 1.0, |c, v| c.flou_mouvement = v))
}

/// La fiche de la caméra : un mouvement à choisir, sa force, et ce qui est net.
pub fn camera(s: &Etat, k: &Calque) -> El {
    let th = &s.theme;
    let actuel = trajet(k);
    let bouge = [Propriete::X, Propriete::Y, Propriete::Taille].iter().any(|p| !k.valeur(*p).cles.is_empty());
    let tuiles = row().w_full().flex_wrap().gap(6.0).children(TRAJETS.map(|(t, titre, icone)| {
        let choisi = actuel.is_some_and(|a| a.0 == t);
        let encre = if choisi { th.sur_choix } else { th.encre };
        let e = col().size(super::apercu::TUILE, super::apercu::HAUT).fill(if choisi { th.choix } else { th.bouton }).center().gap(3.0)
            .child(icon(icone, 20.0).color(encre)).child(mot(titre, 13.0, 600.0, encre));
        let aide = if choisi { format!("{titre}, en place : un clic l'enlève") } else { titre.into() };
        appuyable(e, &format!("camera/{titre}"), &aide, true, th, move |s: &mut Etat| {
            let force = actuel.map_or(0.6, |a| a.1);
            s.modifier_calque("trajet", |c| conduire(c, (!choisi).then_some((t, force))));
            s.film.finir();
            s.motion.cle = None;
            s.revoir_la_scene();
        }).checked(choisi)
    }));
    let force = actuel.map(|(t, f)| {
        Curseur { cle: "camera/force", nom: "Force", valeur: f as f32, min: 0.1, max: 2.0, unite: Unite::Pourcent, repos: Some(0.6) }
            .el(th, s.dedans(), move |s: &mut Etat, v: f32, fini| {
                s.modifier_calque("force", |c| conduire(c, Some((t, f64::from(v)))));
                if fini {
                    s.film.finir();
                    s.revoir_la_scene();
                }
            })
    });
    let t = s.moment(k);
    let nettete = (k.flou > 0.0).then(|| {
        Curseur { cle: "camera/net", nom: "Distance nette", valeur: k.profondeur.a(t) as f32, min: -0.7, max: 3.0, unite: Unite::Pourcent, repos: Some(0.0) }
            .el(th, s.dedans(), move |s: &mut Etat, v: f32, fini| {
                s.modifier_calque("distance nette", |c| super::mettre(c, Propriete::Profondeur, t, f64::from(v)));
                if fini {
                    s.film.finir();
                }
            })
    });
    let scene = k.scene;
    col()
        .child(mot("Mouvement", 15.0, 600.0, th.encre)).child(tuiles)
        .children(force)
        .children((bouge && actuel.is_none()).then(|| mot("Réglée à la main, avec des losanges. Un mouvement prêt les remplace.", 14.0, 500.0, th.attenue).wrap()))
        .child(bouton("camera/etager", Some(&ic::CALQUES), "Étager les calques").aide("Placer les calques du plus loin au plus proche").el(th, move |s: &mut Etat| {
            let etages = etager(s, scene);
            s.agir_tous(etages.into_iter().map(|calque| Action::ModifierCalque { calque }).collect());
            s.revoir_la_scene();
        }).w_full())
        .child(mot("Chaque calque a une distance : les plus proches bougent plus que les autres.", 14.0, 500.0, th.attenue).wrap())
        .child(part(s, "camera/flou", "Flou des lointains", k.flou, 1.0, |c, v| c.flou = v))
        .children(nettete)
        .child(part(s, "camera/traînée", "Flou de mouvement", k.flou_mouvement, 1.0, |c, v| c.flou_mouvement = v))
        .child(part(s, "camera/grain", "Grain de film", k.grain, 1.0, |c, v| c.grain = v))
}

/// La vitesse de l'entrée ou de la sortie : six allures, et leur courbe à tirer. Un second clic rend
/// à l'effet la sienne.
pub fn vitesse(s: &Etat) -> Option<El> {
    let th = &s.theme;
    let p = s.passage().filter(|p| !matches!(p.effet, Effet::Machine | Effet::Curseur))?;
    let change = move |s: &mut Etat, voulue: Courbe, choix: bool| {
        let sortie = s.motion.moment == projet::Moment::Sortie;
        s.modifier_calque("vitesse", |c| if let Some(p) = if sortie { &mut c.sortie } else { &mut c.entree } {
            p.courbe = Some(voulue).filter(|v| !choix || p.courbe != Some(*v));
        });
        if choix {
            s.film.finir();
            s.revoir_effet();
        }
    };
    Some(col().w_full().gap(10.0).child(mot("Vitesse", 15.0, 600.0, th.encre)).children(editeur(s, "vitesse", p.courbe, change)))
}

impl Etat {
    /// Joue la scène ouverte depuis son début, puis revient.
    fn revoir_la_scene(&mut self) {
        let Some(scene) = self.scene else { return };
        let (debut, duree) = self.projet().bornes(scene);
        let ici = self.position.clamp(debut, (debut + duree).saturating_sub(1).max(debut));
        self.revoir(debut, duree.saturating_sub(1), ici);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::Page;
    use std::sync::Arc;

    fn page() -> Etat {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.ouvrir_page(Page::Motion);
        s
    }

    #[test]
    fn un_trajet_se_reconnait_et_s_enleve() {
        let neuve = Calque::lire_court(serde_json::json!({"forme": "camera"})).unwrap();
        let mut c = neuve.clone();
        for (t, ..) in TRAJETS {
            conduire(&mut c, Some((t, 1.5)));
            let (lu, force) = trajet(&c).unwrap();
            assert!(lu == t && (force - 1.5).abs() < 1e-6, "{t:?} {lu:?} {force}");
        }
        conduire(&mut c, None);
        assert_eq!((trajet(&c), c), (None, neuve));
    }

    #[test]
    fn ajouter_une_camera_etage_les_calques_en_une_seule_annulation() {
        let mut s = page();
        for f in [Forme::Fond, Forme::Rond, Forme::Texte] {
            s.ajouter_calque(f);
        }
        let avant = s.projet().clone();
        s.ajouter_calque(Forme::Camera);
        let p = s.projet();
        let camera = p.camera(s.scene.unwrap()).unwrap().clone();
        assert_eq!((camera.debut, camera.duree), p.bornes(camera.scene));
        assert_eq!(p.calques.iter().map(|c| c.profondeur.base).collect::<Vec<_>>(), [0.0, 0.9, -0.2, 0.0]);
        assert!(trajet(&camera).is_some() && s.attrapables().count() == 3, "la souris ne prend pas la caméra");
        // Une seule caméra par scène : la tuile choisit celle qui y est.
        s.choisir(None);
        s.ajouter_calque(Forme::Camera);
        assert!(s.projet().calques.len() == 4 && s.choix == Some(camera.id));
        s.annuler();
        assert_eq!(*s.projet(), avant);
    }

    #[test]
    fn un_texte_reste_a_la_distance_de_sa_carte() {
        let mut s = page();
        s.ajouter_calque(Forme::Rond);
        for f in [Forme::Carre, Forme::Texte] {
            s.ajouter_calque(f);
            s.modifier_calque("essai", |c| {
                (c.x.base, c.largeur.base, c.texte) = (0.3, if f == Forme::Carre { 2.0 } else { 1.0 }, "Oui".into());
                c.taille.base = if f == Forme::Carre { 0.4 } else { 0.1 };
            });
            s.film.finir();
        }
        s.ajouter_calque(Forme::Camera);
        let loins: Vec<_> = s.projet().calques.iter().map(|c| c.profondeur.base).collect();
        assert_eq!(loins, [0.9, 0.35, 0.35, 0.0]);
    }

    #[test]
    fn la_vitesse_se_choisit_se_tire_et_s_enleve() {
        let mut s = page();
        s.ajouter_calque(Forme::Rond);
        s.basculer_effet(Effet::Gauche);
        s.motion.animation = true;
        let mut rt = rune::Runtime::new(s, crate::vue::vue, (1366.0, 1700.0), rune::Env::new(true, 1.0));
        let mut cliquer = |rt: &mut rune::Runtime<Etat>, cle: &str| {
            for _ in 0..30 {
                rt.frame(1.0 / 30.0);
            }
            let (x, y) = rt.find(cle).expect(cle);
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.frame(0.02);
            rt.pointer_up(x, y);
            rt.frame(0.02);
            rt.state.calque_choisi().unwrap().entree.unwrap().courbe
        };
        assert_eq!(cliquer(&mut rt, "vitesse/Dépasse"), Some(Courbe::REBOND));
        assert_eq!(cliquer(&mut rt, "vitesse/Régulier"), Some(Courbe::DROITE));
        assert_eq!(cliquer(&mut rt, "vitesse/Régulier"), None);
    }
}
