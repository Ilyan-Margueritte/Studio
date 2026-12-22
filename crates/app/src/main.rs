//! Test de faisabilité : vidéo + son + titre animé, avec les images par seconde et la mémoire.
//! `studio --essai 15 --rapport r.json a.mp4 b.mp4` lit les clips à la suite, écrit le rapport, quitte.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod lecture;
mod mesures;

use lecture::Lecture;
use projet::{Action, Format, Projet, StyleTitre};
use mesures::{Charge, Compteurs};
use rune::{App, AppSpec, Cx, El, Pixels, Tx, col, el, row, text};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const LARGEUR: u32 = 960;
const HAUTEUR: u32 = 540;

struct Etat {
    image: Pixels,
    compteurs: Arc<Compteurs>,
    lecture: Option<Lecture>,
    erreur: Option<String>,
    charge: Charge,
    ligne: String,
    derniere_mesure: f64,
    dernier_total: u64,
    essai: Option<(f64, PathBuf)>,
}

struct Options {
    fichiers: Vec<PathBuf>,
    essai: Option<(f64, PathBuf)>,
}

fn options() -> Options {
    let (mut fichiers, mut duree, mut rapport) = (vec![], None, PathBuf::from("rapport.json"));
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--essai") => duree = args.next().and_then(|d| d.to_str()?.parse().ok()),
            Some("--rapport") => rapport = args.next().map(PathBuf::from).unwrap_or(rapport),
            _ => fichiers.push(a.into()),
        }
    }
    // Double-clic : la vidéo d'exemple fournie dans le zip.
    if fichiers.is_empty()
        && let Some(d) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_owned()))
    {
        fichiers = vec![d.join("exemple-1.mp4"), d.join("exemple-2.mp4")];
    }
    Options { fichiers, essai: duree.map(|d| (d, rapport)) }
}

fn film_d_essai(fichiers: &[PathBuf]) -> Result<Projet, Box<dyn std::error::Error>> {
    let mut p = Projet::nouveau(Format::Paysage);
    for f in fichiers {
        p.appliquer(film::importer(f)?)?;
    }
    for debut in (0..p.duree()).step_by(120) {
        p.appliquer(Action::AjouterTitre { debut, texte: "Un titre animé".into(), style: StyleTitre::Grand })?;
    }
    Ok(p)
}

fn demarrer(compteurs: Arc<Compteurs>) -> Etat {
    let o = options();
    let image = Pixels::new();
    let (lecture, erreur) = match film_d_essai(&o.fichiers) {
        Ok(p) => {
            let l = Lecture::lancer(p.into(), film::origine(), 0, true, image.clone(), compteurs.clone());
            (Some(l), None)
        }
        Err(e) => (None, Some(e.to_string())),
    };
    Etat {
        image,
        compteurs,
        lecture,
        erreur,
        charge: Charge::default(),
        ligne: "Mesure en cours…".into(),
        derniere_mesure: 0.0,
        dernier_total: 0,
        essai: o.essai,
    }
}

fn chaque_image(s: &mut Etat, t: f64, tx: &mut Tx) -> bool {
    if let Some((duree, rapport)) = &s.essai
        && t >= *duree
    {
        let r = s.compteurs.rapport(&s.charge, s.erreur.as_deref());
        if let Err(e) = std::fs::write(rapport, format!("{r:#}")) {
            eprintln!("rapport non écrit : {e}");
        }
        s.lecture = None;
        tx.quit();
        return false;
    }
    let ecoule = t - s.derniere_mesure;
    if ecoule < 1.0 {
        tx.wake_after(Duration::from_secs_f64(1.0 - ecoule));
        return false;
    }
    let total = s.compteurs.affichees();
    let ips = (total - s.dernier_total) as f64 / ecoule;
    (s.derniere_mesure, s.dernier_total) = (t, total);
    s.charge.relever();
    s.ligne = format!(
        "{ips:.0} images/s   ·   {} perdues   ·   {:.0} Mo de mémoire   ·   {}",
        s.compteurs.perdues(),
        s.charge.memoire_mo(),
        s.compteurs.dessin(),
    );
    tx.wake_after(Duration::from_secs(1));
    true
}

fn vue(s: &Etat, _: &mut Cx<Etat>) -> El {
    let t = rune::tok::theme(true);
    let ecran = match &s.erreur {
        Some(e) => col().size(LARGEUR as f32, HAUTEUR as f32).center().child(text(e.as_str()).color(t.text).wrap()),
        None => el().key("ecran").size(LARGEUR as f32, HAUTEUR as f32).pixels(&s.image),
    };
    col().w_full().h_full().center().gap(16.0).fill(t.bg).child(ecran).child(
        row().child(text(s.ligne.as_str()).color(t.text)),
    )
}

fn main() {
    let compteurs = Arc::new(Compteurs::default());
    let (pour_etat, pour_images) = (compteurs.clone(), compteurs);
    let spec = AppSpec {
        poll: Some(chaque_image),
        ..AppSpec::without_init("Studio — test", (1000.0, 640.0), vue)
    };
    App::new_with(spec, move || demarrer(pour_etat))
        .on_frame_drawn(move |rt| pour_images.dessinee(rt.render_tier()))
        .run();
}
