//! Studio, l'éditeur de montage.
//! `studio --essai 15 --rapport r.json a.mp4 b.mp4` lit les clips à la suite, écrit les mesures, quitte.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod accueil;
mod apporter;
mod cadrer;
mod choix;
mod confort;
mod demo;
mod dossier;
mod ecoute;
mod elements;
mod enchainer;
mod etat;
mod fichiers;
mod frise;
mod ia;
mod icone_fenetre;
mod icones;
mod lecture;
mod maintenir;
mod mesures;
mod modeles;
mod motion;
mod parametres;
mod planches;
mod plugins;
mod scenes;
mod sons;
mod theme;
mod timeline;
mod titres;
mod travaux;
mod versions;
mod vitesse;
mod vue;

use etat::{Etat, Page};
use mesures::Compteurs;
use projet::{Action, Effet, Format, Forme, Historique, Moment, Projet, StyleFiltre, StyleTitre, Transition};
use rune::{App, AppSpec, CpuFirst, Key, KeyEvent, QuitResponse, Tx};
use std::path::PathBuf;
use std::sync::Arc;

/// Le même que celui du fichier `.desktop` : la barre des tâches retrouve ainsi l'icône.
const NOM_DU_PROGRAMME: &str = "fr.studio.montage";

struct Options {
    fichiers: Vec<PathBuf>,
    essai: Option<(f64, PathBuf)>,
    /// Démarre avec les plugins éteints, quand l'un d'eux gêne.
    sans_plugins: bool,
    /// Images de fondu enchaîné entre les deux premiers clips de l'essai.
    fondu: projet::Images,
    /// Vitesse du premier clip de l'essai.
    vitesse: f32,
    /// Ajoute à l'essai un filtre sur chaque clip, une transition et des autocollants.
    elements: bool,
    motion: bool,
}

fn options() -> Options {
    let (mut fichiers, mut duree, mut rapport) = (vec![], None, PathBuf::from("rapport.json"));
    let (mut fondu, mut vitesse, mut sans_plugins, mut elements, mut motion) = (0, 1.0, false, false, false);
    let mut args = rune::extra_args().iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--essai" => duree = args.next().and_then(|d| d.parse().ok()),
            "--vitesse" => vitesse = args.next().and_then(|d| d.parse().ok()).unwrap_or(1.0),
            "--fondu" => fondu = args.next().and_then(|d| d.parse().ok()).unwrap_or(0),
            "--rapport" => rapport = args.next().map(PathBuf::from).unwrap_or(rapport),
            "--elements" => elements = true,
            "--motion" => motion = true,
            "--sans-plugins" => sans_plugins = true,
            _ => fichiers.push(a.into()),
        }
    }
    Options { fichiers, essai: duree.map(|d| (d, rapport)), sans_plugins, fondu, vitesse, elements, motion }
}

fn film_d_essai(Options { fichiers, fondu, vitesse, elements, motion, .. }: &Options) -> Result<Projet, Box<dyn std::error::Error>> {
    let mut p = Projet::nouveau(Format::Paysage);
    for f in fichiers {
        p.appliquer(film::importer(f)?)?;
    }
    if let Some(id) = p.clips.get(1).map(|c| c.id).filter(|_| *fondu > 0) {
        p.appliquer(Action::Enchainer { id, duree: *fondu })?;
    }
    if let Some(id) = p.clips.first().map(|c| c.id).filter(|_| *vitesse != 1.0) {
        p.appliquer(Action::Vitesse { id, vitesse: *vitesse })?;
    }
    if *elements {
        // Le zoom est la transition la plus lourde à calculer.
        for (i, id) in p.clips.iter().map(|c| c.id).collect::<Vec<_>>().into_iter().enumerate() {
            p.appliquer(Action::Filtrer { id, style: Some(StyleFiltre::Ancien), force: 0.8 })?;
            if i > 0 {
                p.appliquer(Action::ChangerTransition { id, transition: Transition::Zoom })?;
            }
        }
        for debut in (0..p.duree()).step_by(90) {
            p.appliquer(serde_json::from_value(serde_json::json!({"action": "ajouter_element", "debut": debut, "calque": {"forme": "feu", "duree": 90, "taille": 0.4, "x": 0.2}}))?)?;
        }
    }
    if *motion {
        // Les scènes toutes prêtes l'une après l'autre, avec leur caméra, leurs ombres et leurs flous.
        let mut debut = 0;
        while debut < p.duree() {
            for x in projet::pretes() {
                let id = p.appliquer(x.creer(Format::Paysage))?.ok_or("une scène")?;
                if debut < p.duree().max(1) {
                    p.appliquer(Action::PoserScene { id, debut })?;
                    debut += p.bornes(id).1;
                }
            }
        }
        return Ok(p);
    }
    let duree = p.duree();
    let fond = p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Carre, scene: None, media: None })?.expect("un calque est créé");
    p.appliquer(Action::AnimerCalque { id: fond, moment: Moment::Entree, effet: Some(Effet::Tourne), duree: None })?;
    p.appliquer(Action::AnimerCalque { id: fond, moment: Moment::Continu, effet: Some(Effet::ZoomLent), duree: None })?;
    for debut in (0..duree).step_by(120) {
        p.appliquer(Action::AjouterTitre { debut, texte: "Un titre animé".into(), style: StyleTitre::Grand })?;
    }
    Ok(p)
}

fn touche(s: &mut Etat, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.fenetre.is_some() || s.accueil {
        return false;
    }
    let pas = if e.mods.shift { 30 } else { 1 };
    match &e.key {
        _ if e.is_command('z') && e.mods.shift => s.retablir(),
        _ if e.is_command('z') => s.annuler(),
        _ if e.is_command('y') => s.retablir(),
        _ if e.is_command('c') && !tx.text_focused() => return s.copier(),
        _ if e.is_command('x') && !tx.text_focused() => return s.emporter(),
        _ if e.is_command('v') && !tx.text_focused() => s.coller(),
        _ if e.is_command('d') => s.dupliquer(),
        _ if e.is_command('i') && s.page == Page::Motion => s.demander_fichiers(projet::Piste::Motion, tx),
        _ if e.is_command('i') => s.demander_fichiers(projet::Piste::Video, tx),
        Key::Text(t) if t == " " => s.jouer(!s.en_lecture()),
        // Sur la page IA, sans timeline, on ne coupe ni ne supprime rien à l'aveugle.
        Key::Delete | Key::Backspace if s.page == Page::Ia && s.choix.is_none() => return false,
        // Sur la page Motion, rien ne doit toucher à un clip qu'on ne voit pas.
        Key::Delete | Key::Backspace if s.page == Page::Motion && (s.motion.cle.is_some() || s.motion.teinte.is_some()) => s.enlever_cle(),
        Key::Text(t) if s.page == Page::Montage && !e.mods.cmd && t.eq_ignore_ascii_case("c") => s.couper(),
        Key::Delete | Key::Backspace => s.supprimer(),
        Key::Escape if s.choix.is_some() => s.choisir(None),
        // Sur la page Motion, les flèches poussent l'objet choisi.
        Key::Left | Key::Right | Key::Up | Key::Down if s.page == Page::Motion && s.calque_choisi().is_some() => {
            let (x, y) = match e.key {
                Key::Left => (-1.0, 0.0),
                Key::Right => (1.0, 0.0),
                Key::Up => (0.0, -1.0),
                _ => (0.0, 1.0),
            };
            s.pousser(x, y, e.mods.shift);
        }
        Key::Left => s.aller(s.position.saturating_sub(pas)),
        Key::Right => s.aller(s.position + pas),
        Key::Home => s.aller(0),
        Key::End => s.aller(u32::MAX),
        _ => return false,
    }
    true
}

fn programme() -> AppSpec<Etat> {
    AppSpec {
        min_size: Some((900.0, 520.0)),
        setup: Some(|s: &mut Etat, reveil| s.demarrer(reveil)),
        poll: Some(Etat::battre),
        on_key: Some(touche),
        scenes: demo::SCENES,
        fonts: &[rendu::JOST],
        families: ("Jost", "Jost"),
        ..AppSpec::without_init("Studio", (1366.0, 768.0), vue::vue)
    }
}

fn main() {
    let o = options();
    let essai = o.essai.is_some();
    if !essai {
        // Un seul Studio à la fois : deux fenêtres écriraient le même film.
        if !rune::single_instance(NOM_DU_PROGRAMME) {
            return;
        }
        dossier::ouvrir_journal();
    }
    let compteurs = Arc::new(Compteurs::default());
    let (pour_etat, pour_images) = (compteurs.clone(), compteurs);
    App::new_with(programme(), move || {
        let mut s = Etat::nouveau(pour_etat);
        s.sans_plugins = o.sans_plugins;
        if essai {
            match film_d_essai(&o) {
                Ok(p) => s.film = Historique::nouveau(p),
                Err(e) => s.dire(e.to_string()),
            }
            s.essai = o.essai;
        }
        s
    })
    .app_id(NOM_DU_PROGRAMME)
    .on_window(icone_fenetre::poser)
    // Les petits écrans n'ont pas la place d'une fenêtre de 1366 x 768 avec ses barres.
    .maximized(!essai)
    .on_key_capture(maintenir::avaler)
    // La puce graphique s'il y en a une. Sinon le processeur : plus fluide que la carte simulée.
    .cpu_first(CpuFirst::Gpu)
    .on_quit_request(|s: &mut Etat, _| {
        // Tout ce qui peut retenir la fermeture passe avant : un refus n'arrête rien.
        if s.fenetre == Some(etat::Fenetre::EnCours) && !std::mem::replace(&mut s.export_prevenu, true) {
            return QuitResponse::Defer;
        }
        if !s.peut_fermer() {
            return QuitResponse::Defer;
        }
        s.arreter_export();
        s.ecoute.arreter();
        s.sons.arreter();
        s.sons.arreter_la_reserve();
        s.ia.quitter();
        s.quitter_les_plugins();
        // Leurs ffmpeg s'arrêtent avec eux.
        (s.lecture, s.fixe) = (None, None);
        if let Some(t) = &s.travaux {
            t.arreter(std::time::Duration::from_secs(3));
        }
        // Le serveur d'opencode démarré par Studio s'arrête avec lui.
        ::ia::fermer();
        s.installer_maj();
        QuitResponse::Quit
    })
    .on_frame_drawn(move |rt| pour_images.dessinee(rt.render_tier()))
    .run();
}
