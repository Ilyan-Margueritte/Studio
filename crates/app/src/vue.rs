//! Les écrans de Studio : en-tête, fichiers, image, réglages et fenêtres.

use crate::etat::{Etat, Fenetre, Onglet, Page, nom};
use crate::icones as ic;
use crate::theme::{Allure, Curseur, Theme, Unite, appuyable, bouton, mot, temps};
use crate::{accueil, ecoute, motion, timeline};
use anim::Animation;
use projet::{Action, Format, Genre, Images, Piste, StyleTitre, Titre};
use rune::{Color, Cx, El, ScrollSpec, SurfaceFit, col, el, icon, row, spacer};
use rune_kit::{Dialog, TextArea, headless};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

pub const GAUCHE: f32 = 270.0;
pub const DROITE: f32 = 272.0;
/// Largeur utile d'un panneau de côté.
pub const DEDANS: f32 = 246.0;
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
    let mut page = col().w_full().h_full().gap(4.0).fill(th.fond);
    if !s.accueil {
        page = page.child(entete(s, cx));
    }
    if let Some(m) = &s.message {
        page = page.child(
            row().w_full().px(12.0).py(8.0).gap(12.0).items_center().fill(th.choix).role("alert")
                .child(mot(m.as_str(), 15.0, 600.0, th.sur_choix).wrap().grow(1.0).min_w(0.0))
                .child(bouton("message/fermer", None, "D'accord").el(th, |s: &mut Etat| s.message = None)),
        );
    }
    if s.accueil {
        return headless::root(accueil::vue(s, page), vec![]);
    }
    let corps = row().w_full().grow(1.0).min_h(0.0).gap(4.0).items_stretch()
        .child(if s.page == Page::Motion { motion::gauche(s) } else { gauche(s) })
        .child(ecran(s, cx))
        .child(if s.page == Page::Motion { motion::reglages(s) } else { reglages(s) });
    let bas = if s.page == Page::Motion { motion::calques(s, cx) } else { timeline::vue(s, cx) };
    let page = page.child(corps).child(bas)
        .on_drop_files(|s: &mut Etat, f: &[PathBuf], _| s.importer(f));
    let mut dessus = vec![];
    fenetre(s, &mut dessus);
    headless::root(page, dessus)
}

fn entete(s: &Etat, cx: &Cx<Etat>) -> El {
    let th = &s.theme;
    let large = cx.window_size().0 >= 1000.0;
    let onglet = |page: Page, titre: &'static str, icone| {
        bouton(titre, Some(icone), titre).fort_si(s.page == page)
            .el(th, move |s: &mut Etat| s.ouvrir_page(page)).role("tab").px(18.0)
    };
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
            (s.choix, s.fenetre) = (None, Some(Fenetre::Renommer));
        }).max_w(200.0).clip_soft(0.0))
        .children(large.then(|| mot(if s.enregistre() { "Enregistré" } else { "Enregistrement…" }, 14.0, 500.0, th.attenue)))
        .child(spacer())
        .child(row().child(onglet(Page::Montage, "Montage", &ic::FILM)).child(onglet(Page::Motion, "Motion", &ic::ANIMATION)))
        .child(spacer())
        .child(bouton("entete/annuler", Some(&ic::ANNULER), if large { "Annuler" } else { "" }).aide("Annuler").actif(s.film.peut_annuler()).el(th, |s: &mut Etat| s.annuler()))
        .child(bouton("entete/retablir", Some(&ic::REFAIRE), if large { "Refaire" } else { "" }).aide("Refaire").actif(s.film.peut_retablir()).el(th, |s: &mut Etat| s.retablir()))
        .child(if th.sombre {
            bouton("entete/theme", Some(&ic::SOLEIL), "Clair").el(th, |s: &mut Etat| s.theme = Theme::nouveau(false))
        } else {
            bouton("entete/theme", Some(&ic::LUNE), "Sombre").el(th, |s: &mut Etat| s.theme = Theme::nouveau(true))
        })
        .child(bouton("entete/aide", None, "Aide").el(th, |s: &mut Etat| s.fenetre = Some(Fenetre::Aide)))
        .child(
            bouton("entete/exporter", Some(&ic::EXPORTER), "Exporter").allure(Allure::Exporter).actif(!vide)
                .el(th, |s: &mut Etat| s.fenetre = Some(Fenetre::Exporter)),
        )
}

// ---- colonne de gauche

fn gauche(s: &Etat) -> El {
    let th = &s.theme;
    let onglet = |o: Onglet, titre: &'static str| {
        let choisi = s.onglet == o;
        let e = col().grow(1.0).h(42.0).center()
            .border_sides([0.0, 0.0, 4.0, 0.0], if choisi { th.choix } else { th.panneau })
            .child(mot(titre, 18.0, 700.0, if choisi { th.encre } else { th.attenue }));
        appuyable(e, &format!("onglet/{titre}"), titre, true, th, move |s: &mut Etat| s.onglet = o).role("tab")
    };
    let contenu = match s.onglet {
        Onglet::Medias => medias(s),
        Onglet::Titres => titres(s),
        Onglet::Sons => sons(s),
    };
    col().w(GAUCHE).shrink_by(0.0).min_h(0.0).fill(th.panneau)
        .child(row().w_full().shrink_by(0.0).child(onglet(Onglet::Medias, "Médias")).child(onglet(Onglet::Titres, "Titres")).child(onglet(Onglet::Sons, "Sons")))
        .child(
            col().key("gauche/liste").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default())
                .child(contenu.w_full().padding(12.0).gap(12.0)),
        )
}

fn attente(s: &Etat) -> Option<El> {
    let th = &s.theme;
    (s.imports > 0).then(|| mot("Import en cours…", 15.0, 600.0, th.encre))
}

fn medias(s: &Etat) -> El {
    let th = &s.theme;
    let liste: Vec<_> = s.projet().medias.iter().filter(|m| m.genre != Genre::Son).collect();
    let mut c = col().child(
        bouton("medias/importer", Some(&ic::PLUS), "Importer").allure(Allure::Fort)
            .el(th, |s: &mut Etat, tx: &mut rune::Tx| s.demander_fichiers(Piste::Video, tx)).w_full(),
    ).children(attente(s));
    if liste.is_empty() {
        return c.child(mot("Ajoutez vos vidéos et vos photos. Vous pouvez aussi les glisser ici depuis un dossier.", 15.0, 500.0, th.attenue).wrap());
    }
    const L: f32 = 118.0;
    let mut grille = row().w_full().flex_wrap().gap(10.0);
    for m in liste {
        let id = m.id;
        let f = s.fichiers.get(&m.chemin);
        let mut image = el().size(L, 66.0).fill(th.ecran);
        if let Some(v) = f.and_then(|f| f.vignettes.first()) {
            image = image.pixels_fit(v, SurfaceFit::Fill);
        }
        let duree = if m.genre == Genre::Image { "Photo".into() } else { temps(m.duree, false) };
        let e = col().w(L).gap(3.0).pb(4.0)
            .child(image)
            .child(mot(nom(&m.chemin), 14.0, 600.0, th.encre).max_w(L).single_line())
            .child(mot(duree, 13.0, 500.0, th.attenue));
        let aide = format!("Remettre {} à la fin du film", nom(&m.chemin));
        grille = grille.child(appuyable(e, &format!("media/{id}"), &aide, true, th, move |s: &mut Etat| s.poser(id, Piste::Video)));
    }
    c = c.child(grille);
    c.child(mot("Cliquez sur un fichier pour le remettre à la fin du film.", 14.0, 500.0, th.attenue).wrap())
}

fn titres(s: &Etat) -> El {
    let th = &s.theme;
    let modele = |style: StyleTitre, titre: &'static str, taille: f32, dessin: fn(El) -> El| {
        let apercu = dessin(row().px(10.0).py(4.0).child(mot(titre, taille, 700.0, Color::srgb(0xffffff))));
        let e = col().w(DEDANS).h(76.0).center().fill(Color::srgb(0x17181c)).child(apercu);
        let e = if style == StyleTitre::SousTitre { e.justify_end().pb(6.0) } else { e };
        appuyable(e, &format!("titre/{titre}"), &format!("Ajouter un titre {titre}"), s.projet().duree() > 0, th, move |s: &mut Etat| s.ajouter_titre(style))
    };
    col()
        .child(ecoute::bouton_sous_titres(s))
        .child(mot("Cliquez sur un modèle : il se pose à la tête de lecture.", 15.0, 500.0, th.attenue).wrap())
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
        .children(attente(s));
    for m in s.projet().medias.iter().filter(|m| m.genre == Genre::Son) {
        let id = m.id;
        let e = row().w(DEDANS).h(44.0).px(10.0).gap(8.0).items_center().fill(th.champ)
            .child(icon(&ic::MUSIQUE, 18.0).color(th.encre))
            .child(mot(nom(&m.chemin), 15.0, 600.0, th.encre).single_line().grow(1.0).min_w(0.0))
            .child(mot(temps(m.duree, false), 13.0, 500.0, th.attenue));
        let aide = format!("Poser {} à la tête de lecture", nom(&m.chemin));
        c = c.child(appuyable(e, &format!("son/{id}"), &aide, true, th, move |s: &mut Etat| s.poser(id, Piste::Sons)));
    }
    c
}

// ---- image du film

fn ecran(s: &Etat, cx: &Cx<Etat>) -> El {
    let th = &s.theme;
    let duree = s.projet().duree();
    let vide = duree == 0;
    let zone = col().key("ecran/zone").w_full().grow(1.0).min_h(0.0).center().fill(th.ecran);
    let scene_vide = s.page == Page::Motion && !s.projet().calques.iter().any(|c| Some(c.scene) == s.scene);
    let zone = if scene_vide && vide {
        zone.gap(14.0)
            .child(mot("Créez une scène animée", 24.0, 800.0, th.encre))
            .child(mot("Ajoutez un fond, un texte, une forme ou une photo avec les boutons de gauche.", 16.0, 500.0, th.attenue))
    } else if vide {
        zone.gap(14.0)
            .child(mot("Commencez par ajouter une vidéo", 24.0, 800.0, th.encre))
            .child(mot("Glissez-la dans cette fenêtre, ou choisissez-la.", 16.0, 500.0, th.attenue))
            .child(bouton("ecran/importer", Some(&ic::PLUS), "Importer").allure(Allure::Fort)
                .el(th, |s: &mut Etat, tx: &mut rune::Tx| s.demander_fichiers(Piste::Video, tx)))
    } else {
        zone.child(el().key("ecran").w_full().h_full().role("img").label("Image du film").pixels_fit(&s.image, SurfaceFit::Fit))
            .children((s.page == Page::Motion).then(|| motion::prises(s, cx)))
    };
    let format = |f: Format, titre: &'static str, aide: &'static str| {
        bouton(titre, None, titre).aide(aide).fort_si(s.projet().format == f)
            .el(th, move |s: &mut Etat| _ = s.agir(Action::ChangerFormat { format: f }))
    };
    let large = cx.window_size().0 >= 1000.0;
    let (icone, nom) = if s.joue { (&ic::PAUSE, "Pause") } else { (&ic::LIRE, "Lire") };
    let lire = bouton("lire", Some(icone), if large { nom } else { "" }).aide(nom);
    col().grow(1.0).min_w(0.0).min_h(0.0).fill(th.panneau).child(zone).child(
        row().w_full().h(54.0).shrink_by(0.0).px(12.0).gap(8.0).items_center()
            .child(bouton("debut", Some(&ic::DEBUT), "").aide("Revenir au début").actif(!vide).el(th, |s: &mut Etat| s.aller(0)))
            .child(lire.allure(Allure::Fort).actif(!vide).el(th, |s: &mut Etat| s.jouer(!s.joue)))
            .child(mot(temps(0, true), 18.0, 700.0, th.encre).w(84.0).live_text(&s.temps))
            .children(large.then(|| mot(format!("sur {}", temps(s.limites().1 - s.limites().0, true)), 15.0, 500.0, th.attenue)))
            .child(spacer())
            .child(format(Format::Paysage, "16:9", "Format large, pour YouTube"))
            .child(format(Format::Portrait, "9:16", "Format vertical, pour téléphone")),
    )
}

// ---- réglages

fn reglages(s: &Etat) -> El {
    let th = &s.theme;
    let p = s.projet();
    let c = col().w_full().padding(12.0).gap(16.0);
    let c = if let Some(t) = s.titre_choisi() {
        reglages_titre(s, t, c)
    } else if let Some(x) = p.clips.iter().find(|x| Some(x.id) == s.choix) {
        let (id, zoom, lumiere) = (x.id, x.zoom, x.lumiere);
        let m = p.media(x.media);
        let c = c.child(grand_titre(th, &m.map_or_else(String::new, |m| nom(&m.chemin))));
        let c = if m.is_some_and(|m| m.a_du_son) { c.child(volume(th, id, x.volume)) } else { c };
        c.child(Curseur { cle: "reglage/zoom", nom: "Taille de l'image", valeur: zoom, min: 0.3, max: 3.0, unite: Unite::Pourcent, repos: Some(1.0) }
            .el(th, DEDANS, move |s: &mut Etat, zoom, fini| s.regler(id, "taille", Action::ReglerClip { id, zoom, lumiere }, fini)))
            .child(Curseur { cle: "reglage/lumiere", nom: "Lumière", valeur: lumiere, min: 0.4, max: 1.7, unite: Unite::Pourcent, repos: Some(1.0) }
                .el(th, DEDANS, move |s: &mut Etat, lumiere, fini| s.regler(id, "lumière", Action::ReglerClip { id, zoom, lumiere }, fini)))
            .child(fondus(th, id, x.fondu, ["Vient du noir", "Finit au noir"]))
    } else if let Some(m) = p.musiques.iter().find(|m| Some(m.id) == s.choix) {
        c.child(grand_titre(th, &p.media(m.media).map_or_else(String::new, |m| nom(&m.chemin)))).child(volume(th, m.id, m.volume))
            .child(fondus(th, m.id, m.fondu, ["Monte doucement", "Baisse doucement"]))
    } else if let Some(x) = p.scenes.iter().find(|x| Some(x.id) == s.choix) {
        let id = x.id;
        let nombre = p.calques.iter().filter(|c| c.scene == id).count();
        c.child(grand_titre(th, &timeline::nom_scene(s, id)))
            .child(mot(format!("{nombre} calque{}, {}", if nombre > 1 { "s" } else { "" }, temps(p.bornes(id).1, true)), 15.0, 500.0, th.attenue))
            .child(bouton("scene/ouvrir", Some(&ic::ANIMATION), "Modifier dans Motion").allure(Allure::Fort).el(th, move |s: &mut Etat| s.ouvrir_scene(id)))
            .child(mot("Un double-clic sur la scène l'ouvre aussi.", 14.0, 500.0, th.attenue).wrap())
    } else {
        c.child(grand_titre(th, "Réglages"))
            .child(mot("Cliquez sur un clip, un titre ou un son pour le régler ici.", 15.0, 500.0, th.attenue).wrap())
    };
    col().key("reglages").w(DROITE).shrink_by(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default()).child(c)
}

pub fn grand_titre(th: &Theme, texte: &str) -> El {
    mot(texte, 19.0, 800.0, th.encre).max_w(DEDANS).single_line()
}

fn volume(th: &Theme, id: projet::Id, valeur: f32) -> El {
    Curseur { cle: "reglage/volume", nom: "Volume", valeur, min: 0.0, max: 2.0, unite: Unite::Pourcent, repos: Some(1.0) }
        .el(th, DEDANS, move |s: &mut Etat, volume, fini| s.regler(id, "volume", Action::Volume { id, volume }, fini))
}

fn fondus(th: &Theme, id: projet::Id, (debut, fin): (projet::Images, projet::Images), noms: [&'static str; 2]) -> El {
    let un = |cle, nom, valeur: projet::Images, au_debut: bool| {
        Curseur { cle, nom, valeur: valeur as f32 / 30.0, min: 0.0, max: 5.0, unite: Unite::Secondes, repos: Some(0.0) }
            .el(th, DEDANS, move |s: &mut Etat, v: f32, fini| {
                let v = (v * 30.0).round() as projet::Images;
                let (debut, fin) = if au_debut { (v, fin) } else { (debut, v) };
                s.regler(id, nom, Action::Fondre { id, debut, fin }, fini);
            })
    };
    col().w_full().gap(16.0).child(un("reglage/fondu-debut", noms[0], debut, true)).child(un("reglage/fondu-fin", noms[1], fin, false))
}

pub fn bloc(th: &Theme, nom: &'static str, contenu: El) -> El {
    col().w_full().gap(6.0).child(mot(nom, 15.0, 600.0, th.encre)).child(contenu)
}

pub fn couleurs(th: &Theme, actuelle: [u8; 3], change: fn(&mut Etat, [u8; 3])) -> El {
    row().w_full().flex_wrap().gap(6.0).children(COULEURS.into_iter().map(|(rvb, n)| {
        let choisie = actuelle == rvb;
        let e = el().size(36.0, 36.0).fill(rgb(rvb)).border(if choisie { 4.0 } else { 1.0 }, if choisie { th.focus } else { th.attenue });
        appuyable(e, &format!("couleur/{n}"), n, true, th, move |s: &mut Etat| {
            change(s, rvb);
            s.film.finir();
        }).checked(choisie)
    }))
}

pub fn champ_texte(s: &Etat, nom: &'static str, change: fn(&mut Etat, String)) -> El {
    TextArea::new(&s.texte).label(nom).width(Some(DEDANS)).auto_grow(2, 4)
        .on_edit(|s: &mut Etat| &mut s.texte)
        .on_change(move |s: &mut Etat, _| change(s, s.texte.text.clone()))
        .build(&s.theme.kit)
}

fn reglages_titre(s: &Etat, t: &Titre, c: El) -> El {
    let th = &s.theme;
    let bloc = |nom, contenu| bloc(th, nom, contenu);
    let animations = row().w_full().flex_wrap().gap(6.0).children(Animation::TOUTES.into_iter().map(|a| {
        bouton(a.nom(), None, a.nom()).fort_si(t.animation == a).el(th, move |s: &mut Etat| {
            s.modifier_titre("animation", |t| t.animation = a);
            s.film.finir();
            s.montrer_titre();
        })
    }));
    let couleurs = couleurs(th, t.couleur, |s, rvb| s.modifier_titre("couleur", |t| t.couleur = rvb));
    let texte = champ_texte(s, "Texte du titre", |s, texte| s.modifier_titre("texte", |t| t.texte = texte));
    let c = c.child(grand_titre(th, "Titre"))
        .child(bloc("Texte", texte))
        .child(bloc("Animation", animations))
        .child(bouton("titre/revoir", Some(&ic::LIRE), "Revoir l'animation").el(th, |s: &mut Etat| s.montrer_titre()))
        .child(bloc("Couleur", couleurs))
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
        Curseur { cle, nom, valeur, min, max, unite: Unite::Pourcent, repos: None }.el(th, DEDANS, move |s: &mut Etat, v, fini| {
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
            let part = (faites as f32 / total as f32).min(1.0);
            ("Création de la vidéo…", col().gap(14.0)
                .child(el().w(480.0).h(14.0).fill(th.ligne).role("progressbar").label(format!("{:.0} %", part * 100.0))
                    .child(el().absolute(0.0, 0.0).size(480.0 * part, 14.0).fill(th.exporter)))
                .child(phrase(format!("{:.0} % terminé. Laissez Studio ouvert.", part * 100.0)))
                .child(row().child(bouton("export/arreter", None, "Arrêter").el(th, |s: &mut Etat| s.arreter_export()))))
        }
        Fenetre::Fini(f) => {
            let (voir, dossier) = (f.clone(), f.clone());
            ("Votre vidéo est prête", col().gap(14.0)
                .child(phrase(format!("Elle s'appelle « {} ».", nom(f))))
                .child(row().gap(8.0)
                    .child(bouton("fini/voir", Some(&ic::LIRE), "Regarder").allure(Allure::Fort).el(th, move |_: &mut Etat, tx: &mut rune::Tx| _ = tx.open_path(&voir)))
                    .child(bouton("fini/dossier", None, "Voir dans le dossier").el(th, move |_: &mut Etat, tx: &mut rune::Tx| _ = tx.reveal_path(&dossier)))
                    .child(bouton("fini/fermer", None, "Fermer").el(th, |s: &mut Etat| s.fenetre = None))))
        }
        Fenetre::Renommer => ("Nom du film", col().gap(14.0)
            .child(TextArea::new(&s.texte).label("Nom du film").width(Some(480.0)).auto_grow(1, 1).on_edit(|s: &mut Etat| &mut s.texte).build(&th.kit))
            .child(row().child(bouton("renommer/garder", None, "Garder ce nom").allure(Allure::Fort).el(th, |s: &mut Etat| s.renommer())))),
        Fenetre::Parole => ("Écouter les vidéos", ecoute::fenetre(s)),
        Fenetre::Aide => ("Aide", col().gap(12.0)
            .child(phrase("1. Importez vos vidéos et vos photos : elles se suivent toutes seules.".into()))
            .child(phrase("2. Placez la barre blanche où vous voulez, puis « Couper ici ». Cliquez sur un morceau et « Supprimer » pour l'enlever.".into()))
            .child(phrase("3. La page « Motion » crée des scènes animées : textes, formes, photos. Choisissez un calque, puis une entrée et une sortie. Chaque scène est un bloc rose dans le montage.".into()))
            .child(phrase("4. « Exporter » crée votre vidéo.".into()))
            .child(phrase("Touches : Espace pour lire, C pour couper, Ctrl+D pour dupliquer, Suppr pour enlever, Ctrl+Z pour annuler.".into()))
            .child(phrase("Un souci ? Le diagnostic crée un fichier à joindre à votre message. Studio ne l'envoie pas tout seul. Il contient le nom de vos fichiers.".into()))
            .child(row().gap(8.0)
                .child(bouton("aide/diagnostic", None, "Créer un diagnostic").el(th, |s: &mut Etat, tx: &mut rune::Tx| s.diagnostic(tx)))
                .child(bouton("aide/fermer", None, "Fermer").allure(Allure::Fort).el(th, |s: &mut Etat| s.fenetre = None)))
            .child(mot(format!("Studio {}", env!("CARGO_PKG_VERSION")), 13.0, 500.0, th.attenue))),
    };
    Dialog::new("fenetre", titre)
        .open(true)
        .width(520.0)
        .fit()
        .close_disabled(*f == Fenetre::EnCours)
        .on_close(|s: &mut Etat| s.fenetre = None)
        .child(contenu.w_full().px(20.0).pt(4.0).pb(20.0))
        .build(&th.kit, dessus);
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
        .child(bouton("export/creer", Some(&ic::EXPORTER), "Créer le fichier MP4").allure(Allure::Exporter)
            .el(th, |s: &mut Etat, tx: &mut rune::Tx| s.choisir_sortie(tx)))
}

/// Durée montrée après le début d'un titre pour revoir son animation.
pub const REVOIR: Images = 75;
