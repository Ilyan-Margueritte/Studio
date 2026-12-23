//! Les écrans de Studio : en-tête, fichiers, image, réglages et fenêtres.

use crate::etat::{Etat, Fenetre, Onglet, Page, nom};
use crate::icones as ic;
use crate::dossier::Gouts;
use crate::apporter::Quoi;
use crate::elements::Rayon;
use crate::theme::{Allure, Curseur, Theme, Unite, appuyable, bouton, mot, rvb_tvc, temps, tvc_rvb};
use crate::confort::VIF;
use crate::{accueil, apporter, confort, ecoute, fichiers, ia, maintenir, motion, parametres, timeline, versions};
use projet::{Action, Format, Genre, Images, Piste, StyleTitre, Titre};
use rune::{Color, Cursor, Cx, Drag, El, Phase, ScrollSpec, SurfaceFit, col, el, icon, row, spacer};
use rune_kit::{Dialog, ScrollBar, ScrollBarStyle, TextArea, TextInput, headless};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// Marges et barre de défilement d'un panneau de côté.
pub const MARGES: f32 = 26.0;
/// Place laissée à l'image du film, au moins.
pub const IMAGE: (f32, f32) = (340.0, 130.0);
const COULEURS: [([u8; 3], &str); 12] = [
    ([255, 255, 255], "Blanc"),
    ([23, 24, 28], "Noir"),
    ([249, 200, 14], "Jaune"),
    ([242, 84, 45], "Orange"),
    ([75, 123, 255], "Bleu"),
    ([24, 168, 119], "Vert"),
    ([239, 230, 208], "Crème"),
    ([80, 87, 100], "Gris"),
    ([244, 154, 193], "Rose"),
    ([214, 40, 57], "Rouge"),
    ([124, 77, 220], "Violet"),
    ([31, 175, 63], "Vert vif"),
];

pub fn vue(s: &Etat, cx: &mut Cx<Etat>) -> El {
    let th = &s.theme;
    confort::regler(s, cx);
    let ((gauche_n, droite_n), g, large) = ((Gouts::NORMAUX.gauche, Gouts::NORMAUX.droite), &s.gouts, cx.window_size().0);
    let l = g.gauche.min(large - droite_n - IMAGE.0).max(gauche_n);
    let d = g.droite.min(large - l - IMAGE.0).max(droite_n);
    // La page IA a ses propres colonnes ; celle de droite n'y est que pour ce qu'on a choisi.
    let (l, d) = if s.page == Page::Ia { (ia::largeur(large), if ia::a_droite(s) { gauche_n } else { 0.0 }) } else { (l, d) };
    s.cotes.set((l, d));
    s.motion.calme.set(cx.is_reduced_motion());
    let page = col().w_full().h_full().gap(4.0).fill(th.fond);
    let mut page = confort::d_un_coup(page, if s.accueil { "accueil" } else { "film" }.into());
    if !s.accueil {
        page = page.child(entete(s, cx));
    }
    // Une petite fenêtre n'a pas la place de le dire dans la barre de lecture.
    if s.sans_son && !s.accueil && large < 1000.0 {
        page = page.child(row().w_full().px(12.0).py(4.0).role("status").child(mot(fichiers::PAS_DE_SON, 14.0, 600.0, th.encre)));
    }
    if s.accueil {
        let mut dessus = vec![];
        fenetre(s, &mut dessus);
        let avis = confort::avis(s).map(|a| a.pin(Some((large + accueil::COLONNE - 560.0) / 2.0), None, None, Some(20.0)).w(560.0));
        return headless::root(accueil::vue(s, page).children(avis), dessus);
    }
    let page_ouverte = match s.page { Page::Motion => "motion", Page::Ia => "ia", Page::Montage => "montage" };
    let remplace = |e: El, zone: &str| confort::d_un_coup(e, format!("{zone}/{page_ouverte}"));
    // Le message se pose en haut de l'image : là, il ne cache aucun bouton.
    let zone = large - l - d - 8.0;
    let largeur = (zone - 24.0).min(560.0);
    let avis = confort::avis(s).map(|a| a.absolute(l + 4.0 + (zone - largeur) / 2.0, 70.0).w(largeur));
    let mut dessus = vec![];
    fenetre(s, &mut dessus);
    if s.page == Page::Ia {
        let page = page.child(remplace(ia::page(s, cx), "page")).children(avis)
            .on_drop_files(|s: &mut Etat, f: &[PathBuf], _| s.importer(f));
        return headless::root(page, dessus);
    }
    let motion = s.page == Page::Motion;
    let corps = row().w_full().grow(1.0).min_h(0.0).gap(4.0).items_stretch()
        .child(remplace(if motion { motion::gauche(s) } else { gauche(s) }, "gauche"))
        .child(ecran(s, cx))
        .child(remplace(if motion || s.calque_choisi().is_some() { motion::fiche(s) } else { reglages(s) }, &format!("reglages/{:?}", s.choix)))
        .child(separation(s, "zone/gauche", "Largeur de la colonne de gauche", Cote::Gauche).absolute(l - 3.0, 0.0).w(10.0).h_full())
        .child(separation(s, "zone/droite", "Largeur de la colonne de droite", Cote::Droite).absolute(large - d - 7.0, 0.0).w(10.0).h_full());
    let bas = if s.page == Page::Motion { motion::calques(s, cx) } else { timeline::vue(s, cx) };
    let bas = col().w_full().shrink_by(0.0).child(confort::d_un_coup(bas, format!("bas/{}", s.page == Page::Motion))).child(separation(s, "zone/bas", "Hauteur de la timeline", Cote::Bas).absolute(0.0, 0.0).w_full().h(8.0));
    let page = page.child(corps).child(bas).children(avis).children(apporter::fantome(s))
        .on_drop_files(|s: &mut Etat, f: &[PathBuf], _| s.importer(f));
    headless::root(page, dessus)
}

/// Part de la taille normale à donner au bas de la fenêtre. `fixe` : ses points qui ne changent pas ; `souple` : les autres.
pub fn part_du_bas(s: &Etat, cx: &Cx<Etat>, fixe: f32, souple: f32) -> f32 {
    // L'en-tête, la barre de lecture et deux séparations.
    let reste = cx.window_size().1 - 54.0 * 2.0 - 8.0 - IMAGE.1 - fixe;
    let part = s.gouts.bas.min((reste / souple).max(1.0)).max(0.7);
    s.bas.set((souple, part));
    part
}

#[derive(Clone, Copy, PartialEq)]
enum Cote {
    Gauche,
    Droite,
    Bas,
}

/// Bord à tirer entre deux zones. Un double-clic remet la taille normale.
fn separation(s: &Etat, cle: &'static str, nom: &'static str, cote: Cote) -> El {
    let th = &s.theme;
    let bas = cote == Cote::Bas;
    let prise = if bas { el().size(36.0, 3.0) } else { el().size(3.0, 36.0) };
    el().key(cle).role("separator").label(nom).center().hover(th.choix.alpha(0.45))
        .cursor(if bas { Cursor::ResizeNs } else { Cursor::ResizeEw })
        .child(prise.fill(th.attenue))
        .on_drag(move |s: &mut Etat, d: &mut Drag, _| {
            let (l, r) = s.cotes.get();
            let (souple, part) = s.bas.get();
            match d.phase {
                Phase::Down if d.clicks == 2 => {
                    let n = Gouts::NORMAUX;
                    match cote {
                        Cote::Gauche => (s.gouts.gauche, s.tenu) = (n.gauche, n.gauche),
                        Cote::Droite => (s.gouts.droite, s.tenu) = (n.droite, n.droite),
                        Cote::Bas => (s.gouts.bas, s.tenu) = (n.bas, n.bas),
                    }
                }
                Phase::Down => s.tenu = match cote { Cote::Gauche => l, Cote::Droite => r, Cote::Bas => part },
                Phase::Move => match cote {
                    Cote::Gauche => s.gouts.gauche = (s.tenu + d.dx).clamp(Gouts::NORMAUX.gauche, 640.0),
                    Cote::Droite => s.gouts.droite = (s.tenu - d.dx).clamp(Gouts::NORMAUX.droite, 640.0),
                    Cote::Bas => s.gouts.bas = (s.tenu - d.dy / souple).clamp(0.7, 3.0),
                },
                Phase::Up => s.gouts.garder(),
            }
        })
}

fn entete(s: &Etat, cx: &Cx<Etat>) -> El {
    let th = &s.theme;
    let large = cx.window_size().0 >= 1170.0;
    // Le fond du choix glisse sous les noms : tous les onglets ont la même largeur.
    const ONGLET: f32 = 110.0;
    let pages = [(Page::Montage, "Montage", &ic::FILM), (Page::Motion, "Motion", &ic::ANIMATION), (Page::Ia, "IA", &ic::ETINCELLES)];
    let rang = pages.iter().position(|p| p.0 == s.page).unwrap_or(0);
    let onglets = row().h(38.0).shrink_by(0.0).fill(th.bouton)
        .child(el().key("entete/choix").absolute(ONGLET * rang as f32, 0.0).size(ONGLET, 38.0).fill(th.choix).motion(VIF))
        .children(pages.into_iter().map(|(page, titre, icone)| {
            let encre = if s.page == page { th.sur_choix } else { th.encre };
            let e = row().size(ONGLET, 38.0).gap(8.0).items_center().justify_center()
                .child(icon(icone, 18.0).color(encre)).child(mot(titre, 15.0, 600.0, encre));
            appuyable(e, titre, titre, true, th, move |s: &mut Etat| s.ouvrir_page(page)).role("tab").checked(s.page == page)
        }));
    let versions = cx.window_size().0 >= 1320.0;
    let vide = s.projet().duree() == 0;
    row()
        .w_full()
        .h(54.0)
        .shrink_by(0.0)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .fill(th.panneau)
        .child(bouton("entete/accueil", Some(&ic::ACCUEIL), if large { "Accueil" } else { "" }).aide("Revenir à la liste des films").el(th, |s: &mut Etat| s.aller_a_l_accueil()))
        .child(bouton("entete/nom", None, &s.nom).aide("Changer le nom du film").el(th, |s: &mut Etat| {
            s.texte = rune::TextEdit::new(s.nom.clone());
            s.texte.focused = true;
            s.choix = None;
            s.ouvrir_fenetre(Fenetre::Renommer);
        }).max_w(if large { 200.0 } else { 150.0 }).clip_soft(0.0))
        .children(large.then(|| mot(if s.enregistre() { "Enregistré" } else { "Enregistrement…" }, 14.0, 500.0, th.attenue)))
        .children(versions.then(|| bouton("entete/versions", Some(&ic::VERSIONS), "Versions").aide("Garder ou retrouver une version du film").el(th, |s: &mut Etat| s.voir_versions())))
        .child(spacer())
        .child(onglets)
        .child(spacer())
        .child(bouton("entete/annuler", Some(&ic::ANNULER), if large { "Annuler" } else { "" }).aide("Annuler").touches(&["Ctrl", "Z"]).actif(s.film.peut_annuler()).el(th, |s: &mut Etat| s.annuler()))
        .child(bouton("entete/retablir", Some(&ic::REFAIRE), if large { "Refaire" } else { "" }).aide("Refaire").touches(&["Ctrl", "Y"]).actif(s.film.peut_retablir()).el(th, |s: &mut Etat| s.retablir()))
        .child(parametres::bouton_parametres(s))
        .child(bouton("entete/aide", None, "Aide").el(th, |s: &mut Etat| s.ouvrir_fenetre(Fenetre::Aide)))
        .child(
            bouton("entete/exporter", Some(&ic::EXPORTER), "Exporter").allure(Allure::Exporter).actif(!vide)
                .el(th, |s: &mut Etat| s.ouvrir_fenetre(Fenetre::Exporter)),
        )
}

// ---- colonne de gauche

fn gauche(s: &Etat) -> El {
    let th = &s.theme;
    let noms = [(Onglet::Medias, "Médias"), (Onglet::Titres, "Titres"), (Onglet::Elements, "Éléments"), (Onglet::Sons, "Sons"), (Onglet::Plugins, "Plugins")];
    let rang = noms.iter().position(|n| n.0 == s.onglet).unwrap_or(0);
    // Chacun a la place de son nom : les cinq tiennent dans la colonne.
    let lettres = |n: &str| n.chars().count() as f32 + 2.0;
    let part = s.cotes.get().0 / noms.iter().map(|n| lettres(n.1)).sum::<f32>();
    let choix = (noms[..rang].iter().map(|n| lettres(n.1)).sum::<f32>() * part, lettres(noms[rang].1) * part);
    let taille = (part * 1.95).clamp(14.0, 18.0);
    let onglets = row().w_full().h(42.0).shrink_by(0.0)
        .children(noms.into_iter().map(|(o, titre)| {
            let e = col().w(lettres(titre) * part).h(42.0).center().child(mot(titre, taille, 700.0, if s.onglet == o { th.encre } else { th.attenue }));
            appuyable(e, &format!("onglet/{titre}"), titre, true, th, move |s: &mut Etat| s.onglet = o).role("tab").checked(s.onglet == o)
        }))
        .child(el().key("onglet/choix").absolute(choix.0, 38.0).size(choix.1, 4.0).fill(th.choix).motion(VIF));
    let contenu = match s.onglet {
        Onglet::Medias => medias(s),
        Onglet::Titres => titres(s),
        Onglet::Elements => crate::elements::panneau(s),
        Onglet::Sons => crate::sons::panneau(s, sons(s)),
        Onglet::Plugins => crate::plugins::onglet(s),
    };
    col().w(s.cotes.get().0).shrink_by(0.0).min_h(0.0).fill(th.panneau)
        .child(onglets)
        .child(
            confort::d_un_coup(col(), format!("gauche/liste/{rang}")).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default())
                .child(contenu.w_full().padding(12.0).gap(12.0))
                // Toujours montrée quand ça dépasse : sinon rien ne dit qu'il y a autre chose plus bas.
                .scroll_bar_styled(ScrollBarStyle::from_kit(&th.kit).thumb(th.attenue).thumb_hover(th.encre).thumb_press(th.encre).always_visible()),
        )
}

fn medias(s: &Etat) -> El {
    let th = &s.theme;
    let liste: Vec<_> = s.projet().medias.iter().filter(|m| m.genre != Genre::Son).collect();
    let mut c = col().child(
        bouton("medias/importer", Some(&ic::PLUS), "Importer").allure(Allure::Fort)
            .el(th, |s: &mut Etat, tx: &mut rune::Tx| s.demander_fichiers(Piste::Video, tx)).w_full(),
    ).children(fichiers::nouvelles(s));
    if liste.is_empty() {
        c = c.child(mot("Ajoutez vos vidéos et vos photos. Vous pouvez aussi les glisser ici depuis un dossier.", 15.0, 500.0, th.attenue).wrap());
        return c.child(crate::scenes::dans_medias(s));
    }
    const L: f32 = 118.0;
    let mut grille = row().w_full().flex_wrap().gap(10.0);
    for m in liste {
        let id = m.id;
        let f = s.fichiers.get(&m.chemin);
        let mut image = el().size(L, 66.0).fill(th.ecran);
        if s.absent(m) {
            image = image.center().fill(th.choix).child(mot("Introuvable", 15.0, 700.0, th.sur_choix));
        } else if let Some(v) = f.and_then(|f| f.vignettes.first()) {
            image = image.pixels_fit(v, SurfaceFit::Fill);
        }
        let duree = f.and_then(|f| f.mot_de_la_copie()).unwrap_or_else(|| if m.genre == Genre::Image { "Photo".into() } else { temps(m.duree, false) });
        let e = col().w(L).gap(3.0).pb(4.0)
            .child(image)
            .child(mot(nom(&m.chemin), 14.0, 600.0, th.encre).max_w(L).truncate())
            .child(mot(duree, 13.0, 500.0, th.attenue));
        let aide = format!("Remettre {} à la fin du film", nom(&m.chemin));
        let tuile = appuyable(e, &format!("media/{id}"), &aide, true, th, move |s: &mut Etat| s.poser(id, Piste::Video));
        let ici = (!s.absent(m)).then(|| apporter::bouton_ici(s, id, L));
        grille = grille.child(col().w(L).gap(4.0).child(apporter::attrapable(tuile, Quoi::Media(id))).children(ici).children(fichiers::boutons(s, m, L)));
    }
    c = c.child(grille);
    c.child(mot("« Poser ici » le met à la barre de lecture. Vous pouvez aussi le glisser dans la timeline. Un clic sur l'image le met à la fin.", 14.0, 500.0, th.attenue).wrap())
        .child(crate::scenes::dans_medias(s))
}

fn titres(s: &Etat) -> El {
    let th = &s.theme;
    let modele = |style: StyleTitre, titre: &'static str, taille: f32, dessin: fn(El) -> El| {
        let apercu = dessin(row().px(10.0).py(4.0).child(mot(titre, taille, 700.0, Color::srgb(0xffffff))));
        let e = col().w(s.cotes.get().0 - MARGES).h(76.0).center().fill(Color::srgb(0x17181c)).child(apercu);
        let e = if style == StyleTitre::SousTitre { e.justify_end().pb(6.0) } else { e };
        let e = appuyable(e, &format!("titre/{titre}"), &format!("Ajouter un titre {titre}"), s.projet().duree() > 0, th, move |s: &mut Etat| s.ajouter_titre(style));
        apporter::attrapable(e, Quoi::Titre(style))
    };
    col()
        .child(ecoute::bouton_sous_titres(s))
        .child(mot("Cliquez sur un modèle, ou glissez-le dans la timeline.", 15.0, 500.0, th.attenue).wrap())
        .child(modele(StyleTitre::Simple, "Simple", 24.0, |e| e))
        .child(modele(StyleTitre::Bandeau, "Bandeau", 20.0, |e| e.fill(Color::srgb(0xf2542d))))
        .child(modele(StyleTitre::Grand, "Grand", 40.0, |e| e))
        .child(modele(StyleTitre::SousTitre, "Sous-titre", 16.0, |e| e))
}

fn sons(s: &Etat) -> El {
    let th = &s.theme;
    let mut c = col()
        .child(bouton("sons/musique", Some(&ic::MUSIQUE), "Importer une musique").allure(Allure::Fort)
            .el(th, |s: &mut Etat, tx: &mut rune::Tx| s.demander_fichiers(Piste::Musique, tx)).w_full())
        .child(bouton("sons/bruitage", Some(&ic::SON), "Importer un bruitage")
            .el(th, |s: &mut Etat, tx: &mut rune::Tx| s.demander_fichiers(Piste::Sons, tx)).w_full())
        .child(mot("Une musique part du début du film. Un bruitage se pose à la tête de lecture.", 14.0, 500.0, th.attenue).wrap())
        .children(fichiers::nouvelles(s));
    for m in s.projet().medias.iter().filter(|m| m.genre == Genre::Son) {
        let id = m.id;
        let large = s.cotes.get().0 - MARGES - 42.0;
        let e = row().w(large).h(44.0).px(10.0).gap(8.0).items_center().fill(th.champ).shape(crate::sons::fond(s, m, large, 44.0))
            .child(mot(nom(&m.chemin), 15.0, 600.0, th.encre).truncate().grow(1.0).min_w(0.0))
            .child(mot(if s.absent(m) { "Introuvable".into() } else { temps(m.duree, false) }, 13.0, 500.0, th.attenue));
        let aide = format!("Poser {} à la tête de lecture", nom(&m.chemin));
        let poser = appuyable(e, &format!("son/{id}"), &aide, true, th, move |s: &mut Etat| s.poser(id, s.projet().piste_du_son(id)));
        c = c.child(row().gap(4.0).child(crate::sons::bouton_ecouter(s, m)).child(apporter::attrapable(poser, Quoi::Media(id))))
            .children(fichiers::boutons(s, m, 118.0));
    }
    c
}

// ---- image du film

pub fn ecran(s: &Etat, cx: &Cx<Etat>) -> El {
    let th = &s.theme;
    let rangee = s.scene.filter(|x| s.page == Page::Motion && s.projet().est_rangee(*x));
    let vide = rangee.map_or(s.vu().duree(), |x| s.projet().bornes(x).1) == 0;
    let zone = col().key("ecran/zone").w_full().grow(1.0).min_h(0.0).center().fill(th.ecran);
    let scene_vide = s.page == Page::Motion && !s.projet().calques.iter().any(|c| Some(c.scene) == s.scene);
    let elements = s.page == Page::Montage && s.attrapables().next().is_some();
    // Sans le film derrière, une scène vide ne montrerait que du noir.
    let zone = if scene_vide && (vide || !s.derriere) {
        zone.gap(14.0)
            .child(mot("Créez une scène animée", 24.0, 800.0, th.encre))
            .child(mot("Ajoutez un fond, un texte, une forme ou une photo avec les boutons de gauche.", 16.0, 500.0, th.attenue))
    } else if vide && crate::scenes::attendent(s) {
        zone.gap(14.0)
            .child(mot("Vos scènes attendent dans Médias", 24.0, 800.0, th.encre))
            .child(mot("Cliquez sur une scène, à gauche, pour la poser dans le montage.", 16.0, 500.0, th.attenue))
    } else if vide {
        zone.gap(14.0)
            .child(mot("Commencez par ajouter une vidéo", 24.0, 800.0, th.encre))
            .child(mot("Glissez-la dans cette fenêtre, ou choisissez-la.", 16.0, 500.0, th.attenue))
            .child(bouton("ecran/importer", Some(&ic::PLUS), "Importer").allure(Allure::Fort)
                .el(th, |s: &mut Etat, tx: &mut rune::Tx| s.demander_fichiers(Piste::Video, tx)))
    } else {
        zone.child(el().key("ecran").w_full().h_full().role("img").label("Image du film").pixels_fit(&s.image, SurfaceFit::Fit))
            .children((s.page == Page::Motion || elements).then(|| motion::prises(s, cx)))
            .children((!elements).then(|| crate::cadrer::prise(s)).flatten())
    };
    let format = |f: Format, titre: &'static str, aide: &'static str| {
        bouton(titre, None, titre).aide(aide).fort_si(s.projet().format == f)
            .el(th, move |s: &mut Etat| _ = s.agir(Action::ChangerFormat { format: f }))
    };
    let large = cx.window_size().0 >= 1000.0;
    let (icone, nom) = if s.en_lecture() { (&ic::PAUSE, "Pause") } else { (&ic::LIRE, "Lire") };
    let lire = bouton("lire", Some(icone), if large { nom } else { "" }).aide(nom).touches(&["Espace"]);
    col().grow(1.0).min_w(0.0).min_h(0.0).fill(th.panneau).child(zone).child(
        row().w_full().h(54.0).shrink_by(0.0).px(12.0).gap(8.0).items_center()
            .child(bouton("debut", Some(&ic::DEBUT), "").aide("Revenir au début").touches(&["Début"]).actif(!vide).el(th, |s: &mut Etat| s.aller(0)))
            .child(lire.allure(Allure::Fort).actif(!vide).el(th, |s: &mut Etat| s.jouer(!s.en_lecture())))
            .child(mot(temps(0, true), 18.0, 700.0, th.encre).w(84.0).live_text(&s.temps))
            .children(large.then(|| mot(format!("sur {}", temps(s.limites().1 - s.limites().0, true)), 15.0, 500.0, th.attenue)))
            .child(fichiers::etat_de_lecture(s, large))
            .child(format(Format::Paysage, "16:9", "Format large, pour YouTube"))
            .child(format(Format::Portrait, "9:16", "Format vertical, pour téléphone")),
    )
}

// ---- réglages

pub fn reglages(s: &Etat) -> El {
    let th = &s.theme;
    let p = s.projet();
    let c = col().w_full().padding(12.0).gap(16.0);
    let c = if let Some(t) = s.titre_choisi() {
        reglages_titre(s, t, c)
    } else if let Some(lieu) = s.choix.and_then(|id| p.place_du_clip(id)) {
        let x = lieu.clip;
        let (id, zoom, lumiere) = (x.id, x.zoom, x.lumiere);
        let m = p.media(x.media);
        // Ce qu'on règle dans l'onglet Éléments passe en premier, sinon il faudrait faire défiler pour le trouver.
        let ouvert = Some(s.elements).filter(|_| s.onglet == Onglet::Elements && s.page == Page::Montage);
        let (mut filtre, mut transition) = (Some(crate::elements::reglage_du_filtre(s, x)), crate::enchainer::reglage(s, &lieu));
        let c = c.child(grand_titre(th, &m.map_or_else(String::new, |m| nom(&m.chemin)))).children(manque(s, x.media))
            .children(filtre.take_if(|_| ouvert == Some(Rayon::Filtres)))
            .children(transition.take_if(|_| ouvert == Some(Rayon::Transitions)));
        let c = if m.is_some_and(|m| m.a_du_son) { c.child(volume(s, id, x.volume)) } else { c };
        let c = c.children(m.filter(|m| m.genre != Genre::Image).map(|_| crate::vitesse::reglage(s, x)));
        c.child(Curseur { cle: "reglage/zoom", nom: "Taille de l'image", valeur: zoom, min: 0.3, max: 3.0, unite: Unite::Pourcent, repos: Some(1.0) }
            .el(th, s.dedans(), move |s: &mut Etat, zoom, fini| s.regler(id, "taille", Action::ReglerClip { id, zoom, lumiere }, fini)))
            .child(crate::cadrer::reglage(s, x))
            .child(Curseur { cle: "reglage/lumiere", nom: "Lumière", valeur: lumiere, min: 0.4, max: 1.7, unite: Unite::Pourcent, repos: Some(1.0) }
                .el(th, s.dedans(), move |s: &mut Etat, lumiere, fini| s.regler(id, "lumière", Action::ReglerClip { id, zoom, lumiere }, fini)))
            .children(filtre)
            .children(transition)
            // Du côté d'un fondu enchaîné, pas de noir.
            .child(fondus(s, id, x.fondu, ["Vient du noir", "Finit au noir"], [lieu.entree == 0, lieu.sortie == 0]))
            .child(crate::cadrer::avance(s, x))
    } else if let Some(m) = p.musiques.iter().find(|m| Some(m.id) == s.choix) {
        c.child(grand_titre(th, &p.media(m.media).map_or_else(String::new, |m| nom(&m.chemin)))).children(manque(s, m.media)).child(volume(s, m.id, m.volume))
            .child(fondus(s, m.id, m.fondu, ["Monte doucement", "Baisse doucement"], [true; 2]))
    } else if let Some(x) = p.scenes.iter().find(|x| Some(x.id) == s.choix) {
        let id = x.id;
        let nombre = p.calques.iter().filter(|c| c.scene == id).count();
        c.child(grand_titre(th, &timeline::nom_scene(s, id)))
            .child(mot(format!("{nombre} calque{}, {}", if nombre > 1 { "s" } else { "" }, temps(p.bornes(id).1, true)), 15.0, 500.0, th.attenue))
            .child(bouton("scene/ouvrir", Some(&ic::ANIMATION), "Modifier dans Motion").allure(Allure::Fort).el(th, move |s: &mut Etat| s.ouvrir_scene(id)))
            .child(bouton("scene/renommer", None, "Renommer").el(th, move |s: &mut Etat| s.demander_nom(id)))
            .child(mot("Un double-clic sur la scène l'ouvre aussi.", 14.0, 500.0, th.attenue).wrap())
            .children(crate::scenes::liens(s, id))
    } else {
        c.child(grand_titre(th, "Réglages"))
            .child(mot("Cliquez sur un clip, un titre, un élément ou un son pour le régler ici.", 15.0, 500.0, th.attenue).wrap())
    };
    col().key("reglages").w(s.cotes.get().1).shrink_by(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default()).child(c)
}

/// Le fichier de ce morceau est introuvable : le dire là où on le règle.
fn manque(s: &Etat, media: projet::Id) -> Option<El> {
    let th = &s.theme;
    s.projet().media(media).filter(|m| s.absent(m)).map(|m| {
        col().w_full().gap(6.0)
            .child(mot("Le fichier de ce morceau a été déplacé ou effacé.", 15.0, 600.0, th.encre).wrap())
            .children(fichiers::boutons(s, m, s.dedans()))
    })
}

pub fn grand_titre(th: &Theme, texte: &str) -> El {
    mot(texte, 19.0, 800.0, th.encre).max_w(246.0).truncate()
}

fn volume(s: &Etat, id: projet::Id, valeur: f32) -> El {
    let th = &s.theme;
    Curseur { cle: "reglage/volume", nom: "Volume", valeur, min: 0.0, max: 2.0, unite: Unite::Pourcent, repos: Some(1.0) }
        .el(th, s.dedans(), move |s: &mut Etat, volume, fini| s.regler(id, "volume", Action::Volume { id, volume }, fini))
}

fn fondus(s: &Etat, id: projet::Id, (debut, fin): (projet::Images, projet::Images), noms: [&'static str; 2], montres: [bool; 2]) -> El {
    let th = &s.theme;
    let un = |cle, nom, valeur: projet::Images, au_debut: bool| {
        Curseur { cle, nom, valeur: valeur as f32 / 30.0, min: 0.0, max: 5.0, unite: Unite::Secondes, repos: Some(0.0) }
            .el(th, s.dedans(), move |s: &mut Etat, v: f32, fini| {
                let v = (v * 30.0).round() as projet::Images;
                let (debut, fin) = if au_debut { (v, fin) } else { (debut, v) };
                s.regler(id, nom, Action::Fondre { id, debut, fin }, fini);
            })
    };
    col().w_full().gap(16.0)
        .children(montres[0].then(|| un("reglage/fondu-debut", noms[0], debut, true)))
        .children(montres[1].then(|| un("reglage/fondu-fin", noms[1], fin, false)))
}

pub fn bloc(th: &Theme, nom: &'static str, contenu: El) -> El {
    col().w_full().gap(6.0).child(mot(nom, 15.0, 600.0, th.encre)).child(contenu)
}

/// Couleurs prêtes, et trois curseurs pour toutes les autres. `en_tete` se met à droite du titre.
pub fn couleurs(s: &Etat, actuelle: [u8; 3], en_tete: Option<El>, change: fn(&mut Etat, [u8; 3])) -> El {
    let th = &s.theme;
    let pretes = row().w_full().flex_wrap().gap(6.0).children(COULEURS.into_iter().map(|(rvb, n)| {
        let choisie = actuelle == rvb;
        let e = el().size(36.0, 36.0).fill(rgb(rvb)).border(if choisie { 4.0 } else { 1.0 }, if choisie { th.focus } else { th.attenue });
        appuyable(e, &format!("couleur/{n}"), n, true, th, move |s: &mut Etat| {
            change(s, rvb);
            s.film.finir();
        }).checked(choisie).help(n)
    }));
    let titre = row().w_full().h(38.0).gap(8.0).items_center()
        .child(mot("Couleur", 15.0, 600.0, th.encre)).child(spacer())
        .child(bouton("couleur/autre", None, "Autre…").aide("Choisir une autre couleur").fort_si(s.palette).el(th, |s: &mut Etat| s.palette = !s.palette))
        .children(en_tete);
    let c = col().w_full().gap(6.0).child(titre).child(pretes).children(crate::plugins::palettes(s, actuelle, change));
    if !s.palette {
        return c;
    }
    // Un gris n'a pas de teinte : on garde celle des curseurs tant qu'ils donnent cette couleur.
    let tvc = if tvc_rvb(s.tvc) == actuelle { s.tvc } else { rvb_tvc(actuelle) };
    c.children(["Teinte", "Vivacité", "Clarté"].into_iter().enumerate().map(|(i, nom)| {
        // Sous chaque curseur, les couleurs qu'il donne d'un bout à l'autre.
        const PAS: usize = 24;
        let nuances = row().w(s.dedans()).h(10.0).children((0..PAS).map(|k| {
            let mut ici = if i == 0 { [0.0, 1.0, 1.0] } else { tvc };
            ici[i] = k as f32 / (PAS - 1) as f32;
            el().grow(1.0).h_full().fill(rgb(tvc_rvb(ici)))
        }));
        let curseur = Curseur { cle: nom, nom, valeur: tvc[i], min: 0.0, max: 1.0, unite: Unite::Pourcent, repos: None }
            .el(th, s.dedans(), move |s: &mut Etat, v: f32, fini| {
                let mut neuve = tvc;
                neuve[i] = v;
                if i == 0 && tvc[1] < 0.05 {
                    // Sur du blanc ou du noir, changer la teinte doit se voir.
                    (neuve[1], neuve[2]) = (1.0, tvc[2].max(0.8));
                }
                s.tvc = neuve;
                change(s, tvc_rvb(neuve));
                if fini {
                    s.film.finir();
                }
            });
        col().gap(2.0).child(curseur).child(nuances)
    }))
}

pub fn champ_texte(s: &Etat, nom: &'static str, change: fn(&mut Etat, String)) -> El {
    TextArea::new(&s.texte).label(nom).width(Some(s.dedans())).auto_grow(2, 4)
        .on_edit(|s: &mut Etat| &mut s.texte)
        .on_change(move |s: &mut Etat, _| change(s, s.texte.text.clone()))
        .build(&s.theme.kit)
}

fn reglages_titre(s: &Etat, t: &Titre, c: El) -> El {
    let th = &s.theme;
    let bloc = |nom, contenu| bloc(th, nom, contenu);
    let couleurs = couleurs(s, t.couleur, None, |s, rvb| s.modifier_titre("couleur", |t| t.couleur = rvb));
    let texte = champ_texte(s, "Texte du titre", |s, texte| s.modifier_titre("texte", |t| t.texte = texte));
    let c = c.child(grand_titre(th, "Titre"))
        .child(bloc("Texte", texte))
        .child(bloc("Animation", crate::titres::animations(s, t)))
        .child(couleurs)
        .child(bouton("titre/avance", Some(if s.avance { &ic::BAS } else { &ic::DROITE }), "Avancé").el(th, |s: &mut Etat| s.avance = !s.avance));
    if !s.avance {
        return c;
    }
    let polices = row().w_full().flex_wrap().gap(6.0).children(rendu::POLICES.into_iter().map(|(famille, n)| {
        bouton(famille, None, n).fort_si(t.police == famille).el(th, move |s: &mut Etat| {
            s.modifier_titre("police", |t| t.police = famille.into());
            s.film.finir();
        })
    }));
    let reglage = |cle: &'static str, nom: &'static str, valeur: f32, min: f32, max: f32, f: fn(&mut Titre, f32)| {
        Curseur { cle, nom, valeur, min, max, unite: Unite::Pourcent, repos: None }.el(th, s.dedans(), move |s: &mut Etat, v, fini| {
            s.modifier_titre(cle, |t| f(t, v));
            if fini {
                s.film.finir();
            }
        })
    };
    c.child(bloc("Police", polices))
        .child(reglage("titre/taille", "Taille du texte", t.taille, 0.03, 0.4, |t, v| t.taille = v))
        .child(reglage("titre/x", "Position de gauche à droite", t.position.0, 0.0, 1.0, |t, v| t.position.0 = v))
        .child(reglage("titre/y", "Position de haut en bas", t.position.1, 0.0, 1.0, |t, v| t.position.1 = v))
}

impl Etat {
    /// Largeur utile de la colonne de droite.
    pub fn dedans(&self) -> f32 {
        self.cotes.get().1 - MARGES
    }
}

pub fn rgb([r, v, b]: [u8; 3]) -> Color {
    Color::srgb(u32::from(r) << 16 | u32::from(v) << 8 | u32::from(b))
}

// ---- fenêtres

fn fenetre(s: &Etat, dessus: &mut Vec<El>) {
    let Some(f) = &s.fenetre else { return };
    let th = &s.theme;
    let phrase = |t: String| mot(t, 16.0, 500.0, th.encre).wrap();
    let (titre, contenu) = match f {
        Fenetre::Exporter => ("Exporter la vidéo", exporter(s)),
        Fenetre::EnCours => {
            let (faites, total) = (s.suivi.faites.load(Ordering::Relaxed), s.projet().duree().max(1));
            // Le son se prépare avant la première image : la barre le montre à part.
            let son = faites == 0;
            let part = (if son { s.suivi.sons.load(Ordering::Relaxed) } else { faites } as f32 / total as f32).min(1.0);
            let ou_en_est = if s.export_prevenu {
                "La vidéo n'est pas finie. Fermez encore une fois pour l'arrêter et quitter.".into()
            } else if son {
                format!("Préparation du son… {:.0} %. Laissez Studio ouvert.", part * 100.0)
            } else {
                format!("{:.0} % terminé. Laissez Studio ouvert.", part * 100.0)
            };
            ("Création de la vidéo…", col().gap(14.0)
                .child(el().w(480.0).h(14.0).fill(th.ligne).role("progressbar").label(format!("{:.0} %", part * 100.0))
                    .child(el().absolute(0.0, 0.0).size(480.0 * part, 14.0).fill(if son { th.son } else { th.exporter })))
                .child(phrase(ou_en_est))
                .child(row().child(bouton("export/arreter", None, "Arrêter").el(th, |s: &mut Etat| s.arreter_export()))))
        }
        Fenetre::Fini(f) => {
            let (voir, dossier) = (f.clone(), f.clone());
            ("Votre vidéo est prête", col().gap(14.0)
                .child(phrase(format!("Elle s'appelle « {} ».", nom(f))))
                .children(illisibles(s))
                .child(row().gap(8.0)
                    .child(bouton("fini/voir", Some(&ic::LIRE), "Regarder").allure(Allure::Fort).el(th, move |_: &mut Etat, tx: &mut rune::Tx| _ = tx.open_path(&voir)))
                    .child(bouton("fini/dossier", None, "Voir dans le dossier").el(th, move |_: &mut Etat, tx: &mut rune::Tx| _ = tx.reveal_path(&dossier)))
                    .child(bouton("fini/fermer", None, "Fermer").el(th, |s: &mut Etat| s.fenetre = None))))
        }
        Fenetre::Renommer => ("Nom du film", col().gap(14.0)
            .child(TextInput::new(&s.texte).label("Nom du film").width(Some(480.0)).invalid(s.confort.erreur.is_some())
                .on_edit(|s: &mut Etat| &mut s.texte).on_submit(|s: &mut Etat, _| s.renommer()).build(&th.kit).key("renommer/nom"))
            .children(confort::erreur(s))
            .child(row().gap(8.0)
                .child(bouton("renommer/garder", None, "Garder ce nom").allure(Allure::Fort).el(th, |s: &mut Etat| s.renommer()))
                .child(bouton("renommer/versions", Some(&ic::VERSIONS), "Versions du film").el(th, |s: &mut Etat| s.voir_versions())))),
        Fenetre::Parametres => ("Paramètres", parametres::fenetre(s)),
        Fenetre::Versions => ("Versions du film", versions::fenetre(s)),
        Fenetre::Nommer(id) => {
            let scene = s.projet().scenes.iter().any(|x| x.id == *id);
            (if scene { "Nom de la scène" } else { "Nom du calque" }, col().gap(14.0)
                .child(TextArea::new(&s.motion.nom).label("Nom").width(Some(480.0)).auto_grow(1, 1)
                    .on_edit(|s: &mut Etat| &mut s.motion.nom).on_submit(|s: &mut Etat, _: &mut rune::Tx| s.nommer()).build(&th.kit))
                .children(confort::erreur(s))
                .child(mot("Laissez vide pour revenir au nom automatique.", 14.0, 500.0, th.attenue))
                .child(row().child(bouton("nommer/garder", None, "Garder ce nom").allure(Allure::Fort).el(th, |s: &mut Etat| s.nommer()))))
        }
        Fenetre::Jeter(nom) => ("Supprimer ce film ?", col().gap(14.0)
            .child(phrase(format!("« {nom} » disparaîtra de la liste. Vos vidéos et vos photos d'origine restent sur le PC.")))
            .child(phrase("Restez appuyé trois secondes pour confirmer.".into()))
            .child(maintenir::boutons(s))),
        Fenetre::JeterScene(id) => {
            let n = s.projet().calques.iter().filter(|c| c.scene == *id).count();
            let siens = match n { 0 => "disparaîtra".into(), 1 => "et son calque disparaîtront".into(), n => format!("et ses {n} calques disparaîtront") };
            ("Supprimer cette scène ?", col().gap(14.0)
                .child(phrase(format!("«\u{a0}{}\u{a0}» {siens} du film. «\u{a0}Annuler\u{a0}» remet tout.", timeline::nom_scene(s, *id))))
                .children(match s.projet().copies(*id).filter(|x| !x.rangee).count() {
                    0 => None,
                    1 => Some(phrase("Elle sera aussi enlevée du montage.".into())),
                    n => Some(phrase(format!("Elle sera aussi enlevée du montage, où elle est posée {n} fois."))),
                })
                .child(phrase("Restez appuyé trois secondes pour confirmer.".into()))
                .child(maintenir::boutons(s)))
        }
        Fenetre::Plugins => ("Plugins", crate::plugins::fenetre(s)),
        Fenetre::Catalogue => ("Catalogue des plugins", crate::plugins::catalogue::catalogue(s)),
        Fenetre::Plugin => ("Installer ce plugin ?", crate::plugins::accepter(s)),
        Fenetre::RetirerPlugin(id) => ("Retirer ce plugin ?", crate::plugins::retirer(s, id)),
        Fenetre::Pretes => ("Scènes toutes prêtes", crate::scenes::galerie(s)),
        Fenetre::Parole => ("Écouter les vidéos", ecoute::fenetre(s)),
        Fenetre::Ia => (ia::titre(s), ia::fenetre(s)),
        Fenetre::Aide => ("Aide", col().gap(12.0)
            .child(phrase("1. Importez vos vidéos et vos photos : elles se suivent toutes seules.".into()))
            .child(phrase("2. Placez la barre blanche où vous voulez, puis « Couper ici ». Cliquez sur un morceau et « Supprimer » pour l'enlever.".into()))
            .child(phrase("3. La page « Motion » crée des scènes animées : textes, formes, photos. Choisissez un calque, puis une entrée et une sortie. Elle va dans Médias : cliquez dessus pour la poser dans le montage, autant de fois que vous voulez.".into()))
            .child(phrase("4. « Exporter » crée votre vidéo.".into()))
            .child(gestes(th))
            .child(phrase("Un souci ? Le diagnostic crée un fichier à joindre à votre message. Studio ne l'envoie pas tout seul. Il contient le nom de vos fichiers.".into()))
            .child(row().gap(8.0)
                .child(bouton("aide/diagnostic", None, "Créer un diagnostic").el(th, |s: &mut Etat, tx: &mut rune::Tx| s.diagnostic(tx)))
                .child(bouton("aide/fermer", None, "Fermer").allure(Allure::Fort).el(th, |s: &mut Etat| s.fenetre = None)))
            .child(mot(format!("Studio {}", env!("CARGO_PKG_VERSION")), 13.0, 500.0, th.attenue))),
    };
    let large = matches!(f, Fenetre::Parametres | Fenetre::Versions | Fenetre::Aide);
    Dialog::new("fenetre", titre)
        .open(true)
        .width(if large { 640.0 } else { 520.0 })
        .fit()
        .body_scrollable(true)
        .close_label("Fermer")
        .close_disabled(*f == Fenetre::EnCours)
        .on_close(|s: &mut Etat| s.fermer_fenetre())
        .child(contenu.w_full().px(20.0).pt(4.0).pb(20.0))
        .build(&th.kit, dessus);
    // La dernière couche porte la fenêtre, celle d'avant le voile : seule la fenêtre se déplace.
    if let Some(couche) = dessus.pop() {
        dessus.push(couche.transition(confort::arrivee(12.0)).motion(confort::POSE));
    }
}

/// Les gestes et les touches, en deux colonnes.
fn gestes(th: &Theme) -> El {
    const GESTES: [(&str, &str); 12] = [
        ("Espace", "Lire, mettre en pause"),
        ("C", "Couper à la barre blanche"),
        ("Suppr", "Enlever l'élément choisi"),
        ("Ctrl D", "Dupliquer"),
        ("Ctrl C, X, V", "Copier, couper, coller"),
        ("Ctrl Z, Y", "Annuler, refaire"),
        ("← →", "Une image. Avec Maj : une seconde"),
        ("Molette", "Avancer dans le temps"),
        ("Ctrl molette", "Zoomer"),
        ("Ctrl clic", "Choisir plusieurs morceaux"),
        ("Double-clic", "Ouvrir une scène rose"),
        ("Tirer un bord", "Agrandir une zone"),
    ];
    row().w_full().flex_wrap().gap(8.0).children(GESTES.into_iter().map(|(touche, effet)| {
        row().w(296.0).gap(8.0).items_center()
            .child(row().w(96.0).shrink_by(0.0).h(28.0).items_center().justify_center().fill(th.champ).child(mot(touche, 14.0, 700.0, th.encre)))
            .child(mot(effet, 14.0, 500.0, th.encre).wrap().grow(1.0).min_w(0.0))
    }))
}

/// Fichiers abîmés rencontrés pendant l'export : la vidéo est faite, mais il lui manque quelque chose.
fn illisibles(s: &Etat) -> Option<El> {
    let th = &s.theme;
    let noms = s.suivi.illisibles.lock().expect("jamais empoisonné").join(", ");
    (!noms.is_empty()).then(|| col().w_full().padding(10.0).gap(3.0).fill(th.choix).role("alert")
        .child(mot(format!("Pas entièrement lu : {noms}"), 15.0, 700.0, th.sur_choix).wrap())
        .child(mot("L'image ou le son peut y manquer. Regardez la vidéo avant de l'envoyer.", 15.0, 500.0, th.sur_choix).wrap()))
}

fn exporter(s: &Etat) -> El {
    let th = &s.theme;
    let choix = |cle: &'static str, titre: &'static str, choisi: bool| bouton(cle, None, titre).fort_si(choisi);
    let format = s.projet().format;
    let ligne = |nom: &'static str, a: El, b: El| {
        col().gap(6.0).child(mot(nom, 15.0, 600.0, th.encre)).child(row().gap(8.0).child(a).child(b))
    };
    col().gap(16.0)
        .child(ligne("Format",
            choix("export/large", "Large, YouTube", format == Format::Paysage).el(th, |s: &mut Etat| _ = s.agir(Action::ChangerFormat { format: Format::Paysage })),
            choix("export/vertical", "Vertical, téléphone", format == Format::Portrait).el(th, |s: &mut Etat| _ = s.agir(Action::ChangerFormat { format: Format::Portrait }))))
        .child(ligne("Qualité",
            choix("export/belle", "Belle (1080p)", !s.leger).el(th, |s: &mut Etat| s.leger = false),
            choix("export/rapide", "Plus rapide (720p)", s.leger).el(th, |s: &mut Etat| s.leger = true)))
        .children(confort::erreur(s))
        .child(bouton("export/creer", Some(&ic::EXPORTER), "Créer le fichier MP4").allure(Allure::Exporter)
            .el(th, |s: &mut Etat, tx: &mut rune::Tx| s.choisir_sortie(tx)))
}

/// Durée montrée après le début d'un titre pour revoir son animation.
pub const REVOIR: Images = 75;
