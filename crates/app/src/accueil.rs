//! L'écran d'accueil : commencer un film, partir d'un modèle, ou reprendre un des siens.

use crate::etat::{Etat, Fenetre, Page};
use crate::icones as ic;
use crate::confort::{POSE, arrivee};
use crate::modeles::MODELES;
use crate::parametres;
use crate::scenes::{self, Sujet};
use crate::theme::{appuyable, bouton, mot, temps};
use crate::versions::age;
use plugins::Plugin;
use projet::Format;
use rune::{El, ScrollSpec, SurfaceFit, col, el, icon, row, spacer};
use std::sync::LazyLock;

pub const COLONNE: f32 = 320.0;
/// Une colonne de droite : trois tiennent à 1366 de large.
const TUILE: f32 = 320.0;
/// Quatre tuiles de plugin tiennent à 1366 de large.
const PLUGIN: f32 = 238.0;

/// Les plugins du site, livrés dans le programme : les essayer ne télécharge rien.
static A_ESSAYER: LazyLock<Vec<(Plugin, &'static str)>> = LazyLock::new(|| {
    [
        include_str!("../../../site/plugins/anniversaire.studioplugin"),
        include_str!("../../../site/plugins/voyage.studioplugin"),
        include_str!("../../../site/plugins/recette.studioplugin"),
        include_str!("../../../site/plugins/fin-de-video.studioplugin"),
    ]
    .into_iter()
    .filter_map(|t| Some((Plugin::lire(t.as_bytes()).ok()?, t)))
    .collect()
});

pub fn vue(s: &Etat, page: El) -> El {
    page.child(row().w_full().grow(1.0).min_h(0.0).gap(4.0).items_stretch().child(neuf(s)).child(droite(s)))
        .on_drop_files(|s: &mut Etat, f: &[std::path::PathBuf], _| s.importer(f))
}

fn neuf(s: &Etat) -> El {
    let th = &s.theme;
    let format = |f: Format, titre: &'static str| {
        bouton(titre, None, titre).fort_si(s.format_neuf == f).el(th, move |s: &mut Etat| s.format_neuf = f).w(137.0)
    };
    let grand = |page: Page, titre: &'static str, phrase: &'static str, icone, fond, encre| {
        let e = col().w_full().h(96.0).padding(14.0).gap(4.0).justify_center().fill(fond)
            .child(row().gap(10.0).items_center().child(icon(icone, 24.0).color(encre)).child(mot(titre, 24.0, 800.0, encre)))
            .child(mot(phrase, 15.0, 600.0, encre));
        appuyable(e, &format!("neuf/{titre}"), titre, true, th, move |s: &mut Etat| {
            // La page IA s'ouvre comme par son onglet : elle cherche alors l'assistant.
            s.nouveau_film(s.format_neuf, page);
            // Le film n'a pas pu être créé : on reste sur l'accueil.
            if page == Page::Ia && !s.accueil {
                s.ouvrir_page(page);
            }
        })
    };
    let contenu = col().w_full().padding(20.0).gap(14.0)
        .child(row().w_full().items_center().child(mot("Studio", 40.0, 800.0, th.encre)).child(spacer()).child(parametres::bouton_parametres(s)))
        .child(mot("Nouveau film", 19.0, 800.0, th.encre))
        .child(row().w_full().gap(6.0).child(format(Format::Paysage, "Large")).child(format(Format::Portrait, "Vertical")))
        .child(grand(Page::Montage, "Montage", "À partir de vos vidéos", &ic::FILM, th.son, th.noir))
        .child(grand(Page::Motion, "Motion", "Textes, formes et photos animés", &ic::ANIMATION, th.motion, th.noir))
        .child(grand(Page::Ia, "IA", "Décrivez, elle crée", &ic::ETINCELLES, th.titre, th.sur_titre))
        .child(bouton("accueil/plugins", Some(&ic::PLUGIN), "Plugins").aide("Ajouter des outils à Studio")
            .el(th, |s: &mut Etat| s.voir_les_plugins()).w_full().h(48.0));
    col().key("accueil/neuf").w(COLONNE).shrink_by(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default()).child(contenu)
}

fn droite(s: &Etat) -> El {
    let c = col().w_full().padding(20.0).gap(24.0)
        .child(films(s))
        .child(a_essayer(s))
        .child(modeles(s))
        // Seulement tant qu'il n'y a encore aucun film.
        .children(s.films.is_empty().then(|| debuter(s)));
    col().key("accueil/films").grow(1.0).min_w(0.0).min_h(0.0).fill(s.theme.timeline).scroll(ScrollSpec::default()).child(c)
}

fn titre(s: &Etat, texte: &str) -> El {
    mot(texte, 19.0, 800.0, s.theme.encre)
}

fn films(s: &Etat) -> El {
    let th = &s.theme;
    let montres = if s.tous_les_films { s.films.len() } else { 3 };
    let mut grille = row().w_full().flex_wrap().gap(16.0);
    for (i, n) in s.films.iter().take(montres).enumerate() {
        let m = s.miniatures.get(n);
        let mut image = el().size(TUILE, 180.0).fill(th.ecran);
        if let Some(m) = m {
            image = image.pixels_fit(&m.image, SurfaceFit::Fit);
        }
        let duree = m.map(|m| temps(m.duree, false));
        let date = s.dates.get(n).map(|d| age(*d));
        let dessous = duree.into_iter().chain(date).collect::<Vec<_>>().join(", ");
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
            .child(row().w_full().h(36.0).pl(10.0).items_center().child(mot(dessous, 14.0, 500.0, th.attenue)).child(spacer()).child(copie).child(corbeille))
            .transition(arrivee(8.0)).motion(POSE).enter_delay(i.min(6) as f32 * 0.03));
    }
    let tous = (s.films.len() > 3).then(|| {
        let nom = if s.tous_les_films { "Voir les derniers".to_owned() } else { format!("Voir tous mes films ({})", s.films.len()) };
        bouton("accueil/tous", None, &nom).el(th, |s: &mut Etat| s.tous_les_films = !s.tous_les_films)
    });
    let mut c = col().w_full().gap(12.0)
        .child(row().w_full().h(38.0).items_center().child(titre(s, "Mes films")).child(spacer()).children(tous));
    if let Some((_, nom)) = &s.jete {
        c = c.child(row().w_full().px(12.0).py(8.0).gap(12.0).items_center().fill(th.champ).role("status")
            .child(mot(format!("« {nom} » est supprimé."), 15.0, 600.0, th.encre).truncate().grow(1.0).min_w(0.0))
            .child(bouton("accueil/reprendre", Some(&ic::ANNULER), "Le remettre").el(th, |s: &mut Etat| s.reprendre())));
    }
    if s.films.is_empty() {
        c.child(mot("Vos films apparaîtront ici. Studio les enregistre tout seul.", 16.0, 500.0, th.attenue).wrap())
    } else {
        c.child(grille)
    }
}

fn modeles(s: &Etat) -> El {
    let th = &s.theme;
    let mut grille = row().w_full().flex_wrap().gap(16.0);
    for (i, m) in MODELES.iter().enumerate() {
        let e = row().w(TUILE).h(80.0).gap(10.0).items_center().fill(th.panneau)
            .child(scenes::image(s, Sujet::Modele(i), 142.0, 80.0))
            .child(col().grow(1.0).min_w(0.0).pr(8.0).gap(2.0)
                .child(mot(m.nom, 16.0, 700.0, th.encre))
                .child(mot(m.phrase, 13.0, 500.0, th.attenue).wrap()));
        grille = grille.child(appuyable(e, &format!("modele/{i}"), &format!("Partir du modèle {}", m.nom), true, th, move |s: &mut Etat| s.partir_du_modele(&MODELES[i]))
            .transition(arrivee(8.0)).motion(POSE).enter_delay((i + 3) as f32 * 0.03));
    }
    col().w_full().gap(12.0).child(titre(s, "Partir d'un modèle")).child(grille)
}

fn debuter(s: &Etat) -> El {
    let th = &s.theme;
    let pas = |numero: &str, quoi: &str| {
        row().gap(10.0).items_center()
            .child(el().size(28.0, 28.0).center().fill(th.champ).child(mot(numero, 15.0, 800.0, th.encre)))
            .child(mot(quoi, 15.0, 700.0, th.encre))
    };
    col().w_full().gap(12.0).child(titre(s, "Pour débuter"))
        .child(row().w_full().flex_wrap().gap(24.0).child(pas("1", "Importer")).child(pas("2", "Couper")).child(pas("3", "Exporter")))
}

/// Les plugins, juste sous les films. « Voir » dit ce qu'il fait ; rien ne s'installe sans accord.
fn a_essayer(s: &Etat) -> El {
    let th = &s.theme;
    let deja = s.plugins.magasin.liste();
    let restants = A_ESSAYER.iter().filter(|(p, _)| deja.iter().all(|i| i.id != p.id));
    let gerer = if deja.is_empty() { "Tous les plugins".to_owned() } else { format!("Mes plugins ({})", deja.len()) };
    let tuiles = restants.map(|(p, texte)| {
        col().w(PLUGIN).h(170.0).padding(12.0).gap(6.0).fill(th.champ)
            .child(row().w_full().gap(8.0).items_center()
                .child(icon(&ic::PLUGIN, 20.0).color(th.encre))
                .child(mot(&p.nom, 16.0, 700.0, th.encre).truncate().grow(1.0).min_w(0.0)))
            .child(col().w_full().grow(1.0).min_h(0.0).clip_soft(0.0).child(mot(&p.description, 14.0, 500.0, th.attenue).wrap()))
            .child(bouton(&format!("essayer/{}", p.id), None, "Voir").aide("Voir ce qu'il fait avant de l'installer").el(th, move |s: &mut Etat| {
                s.plugins.examine = Some((p.clone(), texte.as_bytes().to_vec()));
                s.ouvrir_fenetre(Fenetre::Plugin);
            }).w_full())
    });
    col().w_full().gap(12.0)
        .child(row().w_full().h(38.0).items_center().child(titre(s, "Plugins")).child(spacer())
            .child(row().gap(8.0)
                .child(bouton("accueil/plugins/catalogue", None, "Catalogue en ligne").el(th, |s: &mut Etat| s.voir_le_catalogue()))
                .child(bouton("accueil/plugins/tous", None, &gerer).el(th, |s: &mut Etat| s.voir_les_plugins()))))
        .child(row().w_full().flex_wrap().gap(16.0).children(tuiles))
}
