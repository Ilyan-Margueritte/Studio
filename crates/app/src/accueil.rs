//! L'écran d'accueil : commencer un film, ou reprendre un des siens.

use crate::etat::{Etat, Fenetre, Page};
use crate::icones as ic;
use crate::confort::{POSE, arrivee};
use crate::parametres;
use crate::theme::{appuyable, bouton, mot, temps};
use projet::Format;
use rune::{El, ScrollSpec, SurfaceFit, col, el, icon, row, spacer};

pub const COLONNE: f32 = 320.0;
const TUILE: f32 = 232.0;

pub fn vue(s: &Etat, page: El) -> El {
    page.child(row().w_full().grow(1.0).min_h(0.0).gap(4.0).items_stretch().child(neuf(s)).child(films(s)))
        .on_drop_files(|s: &mut Etat, f: &[std::path::PathBuf], _| s.importer(f))
}

fn neuf(s: &Etat) -> El {
    let th = &s.theme;
    let format = |f: Format, titre: &'static str| {
        bouton(titre, None, titre).fort_si(s.format_neuf == f).el(th, move |s: &mut Etat| s.format_neuf = f).w(137.0)
    };
    let grand = |page: Page, titre: &'static str, phrase: &'static str, icone, fond| {
        let e = col().w_full().h(116.0).padding(14.0).gap(4.0).justify_end().fill(fond)
            .child(el().absolute(14.0, 14.0).child(icon(icone, 28.0).color(th.noir)))
            .child(mot(titre, 24.0, 800.0, th.noir))
            .child(mot(phrase, 15.0, 600.0, th.noir));
        appuyable(e, &format!("neuf/{titre}"), titre, true, th, move |s: &mut Etat| s.nouveau_film(s.format_neuf, page))
    };
    let contenu = col().w_full().padding(20.0).gap(14.0)
        .child(row().w_full().items_center().child(mot("Studio", 40.0, 800.0, th.encre)).child(spacer()).child(parametres::bouton_parametres(s)))
        .child(mot("Nouveau film", 19.0, 800.0, th.encre))
        .child(row().w_full().gap(6.0).child(format(Format::Paysage, "Large")).child(format(Format::Portrait, "Vertical")))
        .child(grand(Page::Montage, "Montage", "À partir de vos vidéos", &ic::FILM, th.son))
        .child(grand(Page::Motion, "Motion", "Textes, formes et photos animés", &ic::ANIMATION, th.motion))
        .child(mot("Le montage et le motion vont dans le même film : vous passez de l'un à l'autre quand vous voulez.", 14.0, 500.0, th.attenue).wrap());
    col().key("accueil/neuf").w(COLONNE).shrink_by(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default()).child(contenu)
}

fn films(s: &Etat) -> El {
    let th = &s.theme;
    let mut grille = row().w_full().flex_wrap().gap(16.0);
    for (i, n) in s.films.iter().enumerate() {
        let m = s.miniatures.get(n);
        let mut image = el().size(TUILE, 130.0).fill(th.ecran);
        if let Some(m) = m {
            image = image.pixels_fit(&m.image, SurfaceFit::Fit);
        }
        let duree = m.map_or(String::new(), |m| temps(m.duree, false));
        let (ouvrir, aussi, copier, jeter) = (n.clone(), n.clone(), n.clone(), n.clone());
        let image = appuyable(image, &format!("accueil/film/{n}"), &format!("Ouvrir {n}"), true, th, move |s: &mut Etat| s.ouvrir(&ouvrir)).help("Ouvrir ce film");
        let nom = row().w_full().h(34.0).px(10.0).items_center().child(mot(n.as_str(), 16.0, 700.0, th.encre).max_w(TUILE - 20.0).truncate().help_when_truncated(n.as_str()));
        let nom = appuyable(nom, &format!("accueil/nom/{n}"), &format!("Ouvrir {n}"), true, th, move |s: &mut Etat| s.ouvrir(&aussi)).focusable(false);
        let dessin = |i| el().size(40.0, 36.0).center().child(icon(i, 18.0).color(th.attenue));
        let copie = appuyable(dessin(&ic::COPIER), &format!("accueil/copier/{n}"), &format!("Dupliquer {n}"), true, th, move |s: &mut Etat| s.dupliquer_film(&copier))
            .help("Dupliquer ce film");
        let corbeille = appuyable(dessin(&ic::CORBEILLE), &format!("accueil/jeter/{n}"), &format!("Supprimer {n}"), true, th, move |s: &mut Etat| s.ouvrir_fenetre(Fenetre::Jeter(jeter.clone())))
            .help("Supprimer ce film");
        grille = grille.child(col().key(format!("accueil/tuile/{n}")).w(TUILE).fill(th.panneau).child(image).child(nom)
            .child(row().w_full().h(36.0).pl(10.0).items_center().child(mot(duree, 14.0, 500.0, th.attenue)).child(spacer()).child(copie).child(corbeille))
            .transition(arrivee(8.0)).motion(POSE).enter_delay(i.min(6) as f32 * 0.03));
    }
    let mut c = col().w_full().padding(20.0).gap(16.0).child(mot("Vos films", 19.0, 800.0, th.encre));
    if let Some((_, nom)) = &s.jete {
        c = c.child(row().w_full().px(12.0).py(8.0).gap(12.0).items_center().fill(th.champ).role("status")
            .child(mot(format!("« {nom} » est supprimé."), 15.0, 600.0, th.encre).truncate().grow(1.0).min_w(0.0))
            .child(bouton("accueil/reprendre", Some(&ic::ANNULER), "Le remettre").el(th, |s: &mut Etat| s.reprendre())));
    }
    c = if s.films.is_empty() {
        c.child(mot("Vos films apparaîtront ici. Studio les enregistre tout seul.", 16.0, 500.0, th.attenue).wrap())
    } else {
        c.child(grille)
    };
    col().key("accueil/films").grow(1.0).min_w(0.0).min_h(0.0).fill(th.timeline).scroll(ScrollSpec::default()).child(c)
}
