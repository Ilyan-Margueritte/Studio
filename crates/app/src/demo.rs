//! Un film inventé, sans fichiers, pour les captures d'écran de l'interface.

use crate::apporter::Quoi;
use crate::elements::Rayon;
use crate::etat::{Etat, Fenetre, Fichier, Glisse, Miniature, Onglet, Page, Prise};
use crate::fichiers::Copie;
use crate::ia::demo as ia;
use crate::motion::Souris;
use crate::planches;
use crate::sons::Volet;
use crate::theme::Theme;
use projet::{Action, Effet, Format, Forme, Genre, Moment, Propriete, StyleFiltre, StyleTitre, Transition};
use rune::{Phase, Pixels};
use std::sync::atomic::Ordering;

pub const SCENES: &[(&str, fn(&mut Etat))] = &[
    ("montage", montage),
    ("titre", |s| {
        montage(s);
        s.choisir(s.projet().titres.first().map(|t| t.id));
        s.avance = true;
    }),
    ("clair", |s| {
        montage(s);
        s.theme = Theme::nouveau(false);
        s.onglet = Onglet::Titres;
    }),
    ("sons", |s| {
        montage(s);
        s.onglet = Onglet::Sons;
        s.choisir(s.projet().musiques.first().map(|m| m.id));
        s.dire("holiday n'a pas pu être importé. Essayez avec un autre fichier (MP4, PNG, MP3…).");
    }),
    ("bruitages", |s| {
        montage(s);
        crate::sons::demo(s, Volet::Bruitages, "souffle-court");
        s.sons.avance = true;
    }),
    ("bruitages-clair", |s| {
        montage(s);
        s.theme = Theme::nouveau(false);
        crate::sons::demo(s, Volet::Bruitages, "pop");
    }),
    ("sons-en-ligne", |s| {
        montage(s);
        s.sons.recherche = rune::TextEdit::new("cloche");
        crate::sons::demo(s, Volet::EnLigne, "tones/tone-ding-high");
    }),
    ("sons-en-ligne-clair", |s| {
        montage(s);
        s.theme = Theme::nouveau(false);
        (s.sons.usage, s.sons.categories) = (Some("Impacts"), true);
        crate::sons::demo(s, Volet::EnLigne, "impacts/impact-deep-firm");
    }),
    ("sons-hors-ligne", |s| {
        montage(s);
        crate::sons::demo(s, Volet::EnLigne, "");
        s.dire("Ce son n'a pas pu être téléchargé. Vérifiez votre connexion à internet : sans elle, les sons de « Bruitages » marchent toujours.");
    }),
    ("sons-en-ligne-rien", |s| {
        montage(s);
        s.sons.recherche = rune::TextEdit::new("xylophone");
        crate::sons::demo(s, Volet::EnLigne, "");
    }),
    ("exporter", |s| {
        montage(s);
        s.fenetre = Some(Fenetre::Exporter);
    }),
    ("aide", |s| {
        montage(s);
        s.fenetre = Some(Fenetre::Aide);
    }),
    ("parole", |s| {
        montage(s);
        s.onglet = Onglet::Titres;
        s.fenetre = Some(Fenetre::Parole);
    }),
    ("parole-en-ligne", |s| {
        montage(s);
        s.ecoute.en_ligne = true;
        s.fenetre = Some(Fenetre::Parole);
    }),
    ("parametres", |s| {
        montage(s);
        s.confort.place = Some(1_240_000_000);
        s.fenetre = Some(Fenetre::Parametres);
    }),
    ("parametres-maj", |s| {
        montage(s);
        s.version_disponible = Some("0.5.0".into());
        s.fenetre = Some(Fenetre::Parametres);
    }),
    ("versions", |s| {
        montage(s);
        let il_y_a = |minutes: u64| std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64) - minutes * 60_000;
        s.confort.versions = [(12, "Avec la nouvelle musique"), (150, ""), (4500, "Version envoyée à toute la famille pour les fêtes de Noël")]
            .map(|(age, nom)| partage::versions::Version { fichier: Default::default(), quand: il_y_a(age), nom: nom.into() }).into();
        s.fenetre = Some(Fenetre::Versions);
    }),
    ("renommer", |s| {
        montage(s);
        s.texte = rune::TextEdit::new("Vacances 2026/2027");
        s.confort.erreur = Some("Choisissez un nom simple, sans / \\ : * ? \" < > |".into());
        s.fenetre = Some(Fenetre::Renommer);
    }),
    ("annonce", |s| {
        montage(s);
        s.annoncer("12 sous-titres ajoutés. Relisez-les : cliquez sur l'un d'eux pour le corriger.");
    }),
    ("annonce-accueil", |s| {
        s.accueil = true;
        s.films.push("Film 3".into());
        s.theme = Theme::nouveau(false);
        s.annoncer("« Film 3 (copie) » est prêt.");
    }),
    ("motion", motion),
    ("fiche-animation", |s| {
        motion(s);
        let nom = s.projet().calques.last().map(|c| c.id);
        s.choisir(nom);
        s.motion.animation = true;
        s.agir(Action::AnimerCalque { id: s.choix.expect("la maison"), moment: Moment::Continu, effet: Some(Effet::Berce), duree: None });
        s.aller(8);
        peindre(s);
    }),
    ("fiche-continu", |s| {
        motion(s);
        (s.motion.cle, s.motion.animation, s.motion.moment) = (None, true, Moment::Continu);
        s.agir(Action::AnimerCalque { id: s.choix.expect("la maison"), moment: Moment::Continu, effet: Some(Effet::Berce), duree: None });
        s.theme = Theme::nouveau(false);
        s.figer();
    }),
    ("fiche-losange", |s| {
        motion(s);
        s.motion.animation = true;
        s.modifier_calque("démo", |c| c.y.cles[0].courbe = anim::Courbe::REBOND);
        peindre(s);
    }),
    ("fiche-scene", |s| {
        motion(s);
        s.agir(Action::Renommer { id: s.scene.expect("la démo a une scène"), nom: "Intro".into() });
        s.choisir(None);
        s.figer();
    }),
    ("nommer", |s| {
        motion(s);
        s.demander_nom(s.choix.expect("la maison"));
    }),
    ("motion-clair", |s| {
        motion(s);
        s.theme = Theme::nouveau(false);
        s.choisir(s.projet().calques.first().map(|c| c.id));
    }),
    ("montage-vide", |_| {}),
    ("motion-vide", |s| s.page = Page::Motion),
    ("motion-texte", |s| {
        motion(s);
        s.choisir(s.projet().calques.last().map(|c| c.id));
        s.motion.moment = Moment::Sortie;
        s.palette = true;
        s.modifier_calque("démo", |c| {
            c.poser_couleur(20, [23, 24, 28]);
            c.poser_couleur(90, [124, 77, 220]);
        });
        s.motion.teinte = Some(1);
        s.position = 90;
        s.guide = Some(60);
    }),
    ("ancrage", |s| {
        motion(s);
        let souris = |phase, dx| Souris { phase, x: 480.0 + dx, y: 243.0, w: 960.0, h: 540.0, dx, dy: 0.0, annule: false };
        s.tirer(souris(Phase::Down, 0.0));
        s.tirer(souris(Phase::Move, 65.0));
    }),
    ("grand", |s| {
        motion(s);
        s.gouts = crate::dossier::Gouts { gauche: 360.0, droite: 380.0, bas: 1.3, ..crate::dossier::Gouts::NORMAUX };
    }),
    ("montage-grand", |s| {
        montage(s);
        s.gouts.bas = 1.4;
    }),
    ("montage-serre", |s| {
        montage(s);
        s.gouts.bas = 0.7;
    }),
    ("motion-serre", |s| {
        motion(s);
        s.gouts.bas = 0.7;
    }),
    ("montage-zoom", |s| {
        montage(s);
        s.zoomer(3.0);
        s.faire_defiler(260.0);
        s.aussi = s.projet().titres.iter().map(|t| t.id).chain(s.projet().musiques.first().map(|m| m.id)).collect();
    }),
    ("motion-zoom", |s| {
        motion(s);
        s.zoomer(3.0);
    }),
    ("insertion", |s| {
        montage(s);
        let id = s.projet().clips[0].id;
        s.glisse = Some(Glisse { id, prise: Prise::Milieu, ecart: 0 });
        s.glisser(520.0);
    }),
    ("apporter", |s| {
        montage(s);
        let photo = s.projet().medias[2].id;
        crate::apporter::demo(s, Quoi::Media(photo), 430);
    }),
    ("enchaine", |s| {
        montage(s);
        let id = s.projet().clips[1].id;
        s.agir(Action::Enchainer { id, duree: 60 });
        s.choisir(Some(id));
    }),
    ("elements", |s| elements(s, Rayon::Formes)),
    ("elements-clair", |s| {
        elements(s, Rayon::Formes);
        s.theme = Theme::nouveau(false);
    }),
    ("autocollants", |s| {
        elements(s, Rayon::Autocollants);
        s.motion.animation = true;
        crate::apporter::demo(s, Quoi::Element(12), 500);
    }),
    ("autocollants-clair", |s| {
        elements(s, Rayon::Autocollants);
        s.theme = Theme::nouveau(false);
        s.choisir(None);
    }),
    ("transitions", |s| {
        montage(s);
        s.voir_les_elements(Rayon::Transitions);
        let id = s.projet().clips[1].id;
        s.poser_transition(Some(Transition::Volet), Some(id));
        s.figer();
    }),
    ("transitions-clair", |s| {
        montage(s);
        s.theme = Theme::nouveau(false);
        s.voir_les_elements(Rayon::Transitions);
        crate::apporter::demo(s, Quoi::Transition(Some(Transition::Rond)), 500);
    }),
    ("filtres", |s| {
        montage(s);
        s.voir_les_elements(Rayon::Filtres);
        s.poser_filtre(Some(StyleFiltre::Ancien), None);
        s.figer();
    }),
    ("filtres-clair", |s| {
        montage(s);
        s.theme = Theme::nouveau(false);
        s.voir_les_elements(Rayon::Filtres);
        crate::apporter::demo(s, Quoi::Filtre(Some(StyleFiltre::Froid)), 600);
    }),
    ("elements-plugins", |s| {
        montage(s);
        crate::plugins::demo(s, true);
        s.voir_les_elements(Rayon::Formes);
    }),
    ("planche-autocollants", planches::autocollants),
    ("vitesse", |s| {
        montage(s);
        s.theme = Theme::nouveau(false);
        let id = s.projet().clips[0].id;
        s.agir(Action::Vitesse { id, vitesse: 2.0 });
    }),
    ("cadrage", |s| {
        montage(s);
        let id = s.projet().clips[2].id;
        s.agir(Action::ReglerClip { id, zoom: 1.6, lumiere: 1.0 });
        s.agir(Action::ZoomerLentement { id, debut: 1.0, fin: 1.15 });
        s.position = 760;
        s.choisir(Some(id));
        s.avance = true;
    }),
    ("apporter-son", |s| {
        montage(s);
        s.theme = Theme::nouveau(false);
        s.onglet = Onglet::Sons;
        let son = s.projet().medias[4].id;
        crate::apporter::demo(s, Quoi::Media(son), 500);
    }),
    ("long-film", |s| {
        montage(s);
        for _ in 0..60 {
            s.agir(Action::Importer { chemin: "Marché.mp4".into(), genre: Genre::Video, duree: 300, a_du_son: true, bruitage: None, proportion: 0.0, calque: None });
        }
        for i in 0..500 {
            s.agir(Action::AjouterTitre { debut: i * 36, texte: format!("Sous-titre {}", i + 1), style: StyleTitre::Simple });
        }
        s.zoomer(8.0);
        s.aller(9000);
    }),
    ("jeter", |s| {
        s.accueil = true;
        s.films.push("Film 3".into());
        s.jete = Some((Default::default(), "Vieil essai".into()));
        s.fenetre = Some(Fenetre::Jeter("Film 3".into()));
    }),
    ("jeter-scene", |s| {
        motion(s);
        s.demander_supprimer_scene(s.scene.expect("la démo a une scène"));
        s.maintien.montrer(0.6);
    }),
    ("scenes", scenes),
    ("scenes-clair", |s| {
        scenes(s);
        s.theme = Theme::nouveau(false);
    }),
    ("scenes-seules", |s| {
        s.prendre_prete(&crate::scenes::PRETES[0]);
        crate::scenes::dessiner_pour_la_demo(s);
        s.figer();
    }),
    ("scenes-pretes", |s| {
        montage(s);
        s.fenetre = Some(Fenetre::Pretes);
        crate::scenes::dessiner_pour_la_demo(s);
    }),
    ("scenes-pretes-clair", |s| {
        s.agir(Action::ChangerFormat { format: Format::Portrait });
        s.theme = Theme::nouveau(false);
        s.fenetre = Some(Fenetre::Pretes);
        crate::scenes::dessiner_pour_la_demo(s);
    }),
    ("scene-a-poser", |s| {
        s.page = Page::Motion;
        s.prendre_prete(&crate::scenes::PRETES[1]);
        peindre(s);
    }),
    ("plugins", |s| {
        montage(s);
        crate::plugins::demo(s, false);
        s.fenetre = Some(Fenetre::Plugins);
    }),
    ("plugins-installes", |s| {
        montage(s);
        crate::plugins::demo(s, true);
        s.plugins.magasin.couper("generique", "Coupé : il était trop lent.");
        s.fenetre = Some(Fenetre::Plugins);
    }),
    ("plugins-accepter", |s| {
        montage(s);
        s.plugins.examine = plugins::Plugin::lire(plugins::EXEMPLES[1].as_bytes()).ok().map(|p| (p, vec![]));
        s.fenetre = Some(Fenetre::Plugin);
    }),
    ("plugins-retirer", |s| {
        montage(s);
        crate::plugins::demo(s, true);
        s.theme = Theme::nouveau(false);
        s.fenetre = Some(Fenetre::RetirerPlugin("generique".into()));
    }),
    ("plugins-onglet", |s| {
        montage(s);
        crate::plugins::demo(s, true);
        s.onglet = Onglet::Plugins;
    }),
    ("plugins-onglet-clair", |s| {
        montage(s);
        crate::plugins::demo(s, true);
        s.theme = Theme::nouveau(false);
        s.onglet = Onglet::Plugins;
    }),
    ("plugins-onglet-vide", |s| {
        montage(s);
        s.onglet = Onglet::Plugins;
    }),
    ("plugins-catalogue", |s| {
        montage(s);
        crate::plugins::demo(s, true);
        crate::plugins::catalogue::demo(s, true);
    }),
    ("plugins-catalogue-hors-ligne", |s| {
        montage(s);
        crate::plugins::catalogue::demo(s, false);
    }),
    ("plugins-motion", |s| {
        motion(s);
        crate::plugins::demo(s, true);
        s.prendre_le_theme(Some("nuit-d-ete"));
    }),
    ("plugins-generique", |s| {
        crate::plugins::demo(s, true);
        crate::plugins::demo_clic(s, "generique", "creer");
        s.page = Page::Motion;
        (s.scene, s.position) = (s.projet().scenes.first().map(|x| x.id), 75);
        peindre(s);
    }),
    ("plugins-theme", |s| {
        montage(s);
        crate::plugins::demo(s, true);
        s.prendre_le_theme(Some("nuit-d-ete"));
        s.choisir(s.projet().titres.first().map(|t| t.id));
        s.palette = true;
    }),
    ("plugins-pretes", |s| {
        montage(s);
        crate::plugins::demo(s, true);
        s.fenetre = Some(Fenetre::Pretes);
        crate::scenes::dessiner_pour_la_demo(s);
    }),
    ("pretes-large", planches::pretes_large),
    ("pretes-haut", planches::pretes_haut),
    ("pretes-haut-2", planches::pretes_haut_2),
    ("scene", |s| {
        montage(s);
        s.choisir(s.projet().scenes.first().map(|x| x.id));
    }),
    ("accueil", |s| {
        s.accueil = true;
        let maintenant = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64);
        let films = [("Vacances à la mer", 2700, [70, 130, 180], 12), ("Annonce du concert de Noël", 450, [190, 110, 60], 1500), ("Film 3", 0, [40, 40, 44], 4500), ("Recette", 900, [90, 120, 60], 9000)];
        for (i, (nom, duree, c, minutes)) in films.into_iter().enumerate() {
            s.films.push(nom.into());
            s.dates.insert(nom.into(), maintenant.saturating_sub(minutes * 60_000));
            s.miniatures.insert(nom.into(), Miniature { image: Pixels::from_rgba(480, 270, paysage(480, 270, c, i * 5)), duree });
        }
        crate::scenes::dessiner_pour_la_demo(s);
    }),
    ("modele", |s| {
        s.partir_du_modele(&crate::modeles::MODELES[1]);
        // Une capture n'enregistre rien.
        s.a_enregistrer = false;
        peindre(s);
    }),
    ("accueil-vide", |s| {
        s.accueil = true;
        crate::scenes::dessiner_pour_la_demo(s);
    }),
    ("ia-sans-assistant", ia::sans_assistant),
    ("ia-vide", ia::vide),
    ("ia-attente", ia::attente),
    ("ia-proposition", ia::proposition),
    ("ia-clair", ia::clair),
    ("ia-erreur", ia::erreur),
    ("ia-assistants", ia::assistants),
    ("ia-installer", ia::installer),
    ("ia-depart", ia::depart),
    ("ia-limite", ia::limite),
    ("ia-modeles", ia::modeles),
    ("ia-film", ia::film),
    ("ia-construit", ia::construit),
    ("ia-calque", ia::calque),
    ("ia-anciennes", ia::anciennes),
    ("ia-plugin", ia::plugin),
    ("ia-installation", ia::installation),
    ("effets-1", planches::effets_1),
    ("effets-2", planches::effets_2),
    ("effets-texte", planches::effets_texte),
    ("effets-titres", planches::effets_titres),
    ("continus", planches::continus),
    ("formes", planches::formes),
    ("motion-formes", |s| {
        motion(s);
        s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Cadre, scene: None, media: None });
        s.choisir(s.projet().calques.last().map(|c| c.id));
        peindre(s);
    }),
    ("motion-camera", camera),
    ("motion-distance", |s| {
        camera(s);
        s.choisir(s.projet().calques.iter().find(|c| c.forme == Forme::Rond).map(|c| c.id));
        s.motion.cible = Default::default();
    }),
    ("motion-vitesse", |s| {
        camera(s);
        let rond = s.projet().calques.iter().find(|c| c.forme == Forme::Rond).map(|c| c.id);
        s.choisir(rond);
        s.modifier_calque("démo", |c| c.entree = Some(projet::Passage { effet: Effet::Gauche, duree: 20, courbe: Some(projet::Courbe::REBOND) }));
        (s.motion.animation, s.motion.moment) = (true, Moment::Entree);
        s.figer();
    }),
    ("matiere", planches::matiere),
    ("motion-continu", |s| {
        motion(s);
        s.choisir(s.projet().calques.last().map(|c| c.id));
        (s.motion.cle, s.motion.animation, s.motion.moment) = (None, true, Moment::Continu);
        s.gouts.bas = 0.7;
    }),
    ("titre-animations", |s| {
        montage(s);
        s.choisir(s.projet().titres.first().map(|t| t.id));
        s.motion.tous = true;
        s.gouts.bas = 0.7;
    }),
    ("titre-sortie", |s| {
        montage(s);
        s.theme = Theme::nouveau(false);
        let id = s.projet().titres[0].id;
        s.agir(Action::AnimerCalque { id, moment: Moment::Sortie, effet: Some(Effet::Monte), duree: None });
        s.choisir(Some(id));
        s.motion.moment = Moment::Sortie;
        s.figer();
    }),
    ("introuvable", introuvable),
    ("introuvable-clair", |s| {
        introuvable(s);
        s.theme = Theme::nouveau(false);
        s.onglet = Onglet::Sons;
    }),
    ("preparation", |s| {
        montage(s);
        fichier(s, "Plage du matin avec les enfants.mp4").copie = Copie::EnCours(0.62);
        fichier(s, "Marché.mp4").copie = Copie::EnCours(0.0);
    }),
    ("sans-son", |s| {
        montage(s);
        s.compteurs.sans_son("démonstration".into());
        s.sans_son = true;
    }),
    ("export-son", |s| {
        montage(s);
        s.suivi.sons.store(300, Ordering::Relaxed);
        s.fenetre = Some(Fenetre::EnCours);
    }),
    ("export-fermer", |s| {
        montage(s);
        s.suivi.faites.store(500, Ordering::Relaxed);
        s.export_prevenu = true;
        s.fenetre = Some(Fenetre::EnCours);
    }),
    ("export-abime", |s| {
        montage(s);
        s.suivi.illisibles.lock().unwrap().push("Marché.mp4".into());
        s.fenetre = Some(Fenetre::Fini("Vacances à la mer.mp4".into()));
    }),
];

fn fichier<'a>(s: &'a mut Etat, nom: &str) -> &'a mut Fichier {
    s.fichiers.get_mut(std::path::Path::new(nom)).expect("dans le film de démonstration")
}

/// Des éléments posés sur le film, une flèche choisie.
fn elements(s: &mut Etat, rayon: Rayon) {
    montage(s);
    s.voir_les_elements(rayon);
    let mut poser = |rang, x, y| {
        s.ajouter_element(rang, 90);
        s.modifier_calque("démo", |c| (c.x.base, c.y.base) = (x, y));
        s.film.finir();
    };
    poser(1, 0.24, 0.32);
    poser(10, 0.82, 0.3);
    poser(3, 0.5, 0.5);
    poser(0, 0.42, 0.68);
    s.modifier_calque("démo", |c| c.rotation.base = -20.0);
    s.film.finir();
    let (l, h) = Format::Paysage.taille_apercu();
    let mut image = paysage(l, h, [70, 130, 180], 4);
    rendu::Moteur::nouveau(l as u16, h as u16).dessiner(s.projet(), s.position, &mut image);
    s.image.set(l, h, image);
    s.figer();
}

/// Des scènes dans Médias, dont une posée deux fois et choisie.
fn scenes(s: &mut Etat) {
    montage(s);
    for i in [0, 4] {
        s.prendre_prete(&crate::scenes::PRETES[i]);
    }
    let affiche = s.projet().scenes[1].id;
    s.position = 300;
    s.poser_scene(affiche);
    s.poser_scene(affiche);
    crate::scenes::dessiner_pour_la_demo(s);
    s.figer();
}

fn introuvable(s: &mut Etat) {
    montage(s);
    let clip = s.projet().clips[1].id;
    s.agir(Action::Supprimer { id: clip });
    fichier(s, "Plage du matin avec les enfants.mp4").absent = true;
    fichier(s, "Vagues.wav").absent = true;
    s.figer();
}

fn motion(s: &mut Etat) {
    s.page = Page::Motion;
    let mut ajouter = |forme, couleur, taille, y, texte: &str| {
        let id = s.agir(Action::AjouterCalque { debut: 0, forme, scene: None, media: None }).expect("toujours possible");
        s.choisir(Some(id));
        s.modifier_calque("démo", |c| {
            (c.couleur, c.taille.base, c.y.base, c.texte) = (couleur, taille, y, texte.into());
        });
        id
    };
    ajouter(Forme::Fond, [249, 200, 14], 1.0, 0.5, "");
    let soleil = ajouter(Forme::Rond, [242, 84, 45], 0.55, 0.38, "");
    let maison = ajouter(Forme::Carre, [23, 24, 28], 0.3, 0.4, "");
    let nom = ajouter(Forme::Texte, [23, 24, 28], 0.2, 0.84, "La ferme");
    let animer = |id, moment, effet| Action::AnimerCalque { id, moment, effet: Some(effet), duree: None };
    s.agir(animer(soleil, Moment::Entree, Effet::Rebondit));
    s.agir(animer(nom, Moment::Entree, Effet::Mots));
    s.agir(animer(nom, Moment::Sortie, Effet::Bas));
    for (image, valeur) in [(15, 1.3), (42, 0.4), (126, 0.4), (144, 1.3)] {
        s.agir(Action::ReglerCalque { id: maison, propriete: Propriete::Y, valeur, image: Some(image) });
    }
    s.agir(animer(maison, Moment::Entree, Effet::Tourne));
    s.scene = s.projet().scenes.first().map(|x| x.id);
    s.choisir(Some(maison));
    s.motion.cle = Some((Propriete::Y, 15));
    s.position = 36;
    s.voir_tout();
    peindre(s);
}

/// Une scène avec sa caméra, choisie.
fn camera(s: &mut Etat) {
    s.page = Page::Motion;
    s.motion.calme.set(true);
    for f in [Forme::Fond, Forme::Lueur, Forme::Rond, Forme::Carre, Forme::Texte] {
        s.ajouter_calque(f);
    }
    s.modifier_calque("démo", |c| (c.texte, c.couleur) = ("Profondeur".into(), [255; 3]));
    s.film.finir();
    s.ajouter_calque(Forme::Camera);
    s.position = 60;
    s.voir_tout();
    peindre(s);
}

/// Dessine la scène à la place du curseur.
fn peindre(s: &mut Etat) {
    let (l, h) = s.projet().format.taille_apercu();
    let mut image = [0, 0, 0, 255].repeat((l * h) as usize);
    rendu::Moteur::nouveau(l as u16, h as u16).dessiner(&s.a_l_ecran(), s.position, &mut image);
    s.image.set(l, h, image);
    s.figer();
}

pub fn montage(s: &mut Etat) {
    let noms = [("Plage du matin avec les enfants.mp4", Genre::Video, 420, [70, 130, 180]), ("Marché.mp4", Genre::Video, 300, [190, 110, 60]), ("Photo de groupe.jpg", Genre::Image, 0, [90, 140, 90])];
    for (i, (nom, genre, duree, c)) in noms.into_iter().enumerate() {
        s.agir(Action::Importer { chemin: nom.into(), genre, duree, a_du_son: genre == Genre::Video, bruitage: None, proportion: 0.0, calque: None });
        let v = (0..8).map(|k| Pixels::from_rgba(96, 54, paysage(96, 54, c, i * 9 + k * 3))).collect();
        s.fichiers.insert(nom.into(), Fichier { vignettes: v, copie: Copie::Prete, ..Default::default() });
    }
    for (nom, duree, bruitage) in [("Musique douce.mp3", 760, None), ("Vagues.wav", 150, Some(60))] {
        s.agir(Action::Importer { chemin: nom.into(), genre: Genre::Son, duree, a_du_son: true, bruitage, proportion: 0.0, calque: None });
        let volumes = (0..260).map(|i| 0.35 + 0.3 * (i as f32 * 0.7).sin() * (i as f32 * 0.13).cos()).collect();
        s.fichiers.insert(nom.into(), Fichier { volumes, ..Default::default() });
    }
    s.agir(Action::AjouterTitre { debut: 40, texte: "Un été à la mer".into(), style: StyleTitre::Grand });
    s.agir(Action::AjouterTitre { debut: 330, texte: "Le marché".into(), style: StyleTitre::Bandeau });
    let id = s.agir(Action::AjouterCalque { debut: 150, forme: Forme::Texte, scene: None, media: None });
    s.choisir(id);
    s.modifier_calque("démo", |c| c.texte = "Jour 1".into());
    s.position = 90;
    s.voir_tout();
    s.choisir(s.projet().clips.first().map(|c| c.id));
    let (l, h) = Format::Paysage.taille_apercu();
    let mut image = paysage(l, h, noms[0].3, 4);
    rendu::Moteur::nouveau(l as u16, h as u16).dessiner(s.projet(), 90, &mut image);
    s.image.set(l, h, image);
    s.figer();
}

/// Ciel, soleil et sol.
fn paysage(l: u32, h: u32, [r, v, b]: [u8; 3], decalage: usize) -> Vec<u8> {
    let (cx, cy, ray) = (l as f32 * (0.2 + decalage as f32 * 0.02), h as f32 * 0.3, h as f32 * 0.12);
    (0..l * h)
        .flat_map(|i| {
            let (x, y) = ((i % l) as f32, (i / l) as f32);
            let part = y / h as f32;
            if (x - cx).hypot(y - cy) < ray {
                [250, 220, 120, 255]
            } else if part > 0.68 + 0.05 * (x / l as f32 * 9.0 + decalage as f32).sin() {
                [r / 2, v / 2, b / 2, 255]
            } else {
                let plus = (part * 70.0) as u8;
                [r.saturating_add(plus), v.saturating_add(plus), b.saturating_add(plus), 255]
            }
        })
        .collect()
}
