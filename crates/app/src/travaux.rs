//! Tout ce qui prend du temps se fait ici, en dehors de l'interface.

use crate::dossier;
use film::Suivi;
use parole::Phrase;
use projet::{Action, Genre, Id, Images, Projet};
use rune::Waker;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// `STUDIO_MAJ` la remplace pendant les essais ; la signature reste exigée.
const MAJ: &str = "https://github.com/Ilyan-Margueritte/Studio/releases/latest/download/maj.json";

pub enum Demande {
    /// Fichier choisi par l'utilisateur.
    Importer(PathBuf),
    /// Vignettes, forme du son et copie légère d'un fichier du film.
    Preparer(PathBuf, Genre, bool),
    /// Petite image d'un film enregistré, pour l'accueil.
    Miniature(String),
}

pub enum Fait {
    Importe(PathBuf, Result<Action, String>),
    Vignettes(PathBuf, Vec<Vec<u8>>),
    Volumes(PathBuf, Vec<f32>),
    Copie(PathBuf, PathBuf),
    /// Nom du film, sa durée, taille et points de l'image.
    Miniature(String, Images, (u32, u32), Vec<u8>),
    Exporte(PathBuf, Result<bool, String>),
    MiseAJour(maj::Prete),
    Demande(partage::Demande),
    /// Film écouté, et ce qui est dit dans chacun de ses fichiers.
    Paroles(String, Result<Vec<(Id, Vec<Phrase>)>, String>),
    /// Modèle de parole téléchargé.
    Modele(Result<(), String>),
    /// Octets que prennent les copies légères.
    Place(u64),
}

pub struct Travaux {
    demandes: Sender<Demande>,
    envoi: Sender<Fait>,
    faits: Receiver<Fait>,
    reveil: Waker,
    stop: Arc<AtomicBool>,
    film: Arc<Mutex<Option<PathBuf>>>,
}

impl Travaux {
    pub fn demarrer(reveil: Waker) -> Self {
        let (demandes, recues) = channel();
        let (envoi, faits) = channel();
        let (copies, a_copier) = channel::<PathBuf>();
        let stop = Arc::new(AtomicBool::new(false));
        let dire = {
            let (envoi, reveil) = (envoi.clone(), reveil.clone());
            move |f| {
                let _ = envoi.send(f);
                reveil();
            }
        };
        std::thread::spawn({
            let dire = dire.clone();
            move || {
                for d in recues {
                    match d {
                        Demande::Importer(f) => {
                            let r = film::importer(&f).map_err(|e| e.to_string());
                            dire(Fait::Importe(f, r));
                        }
                        Demande::Miniature(nom) => {
                            // Un film abîmé garde une tuile vide : l'erreur est dite quand on l'ouvre.
                            let Ok(p) = dossier::ouvrir(&nom) else { continue };
                            let (l, h) = p.format.taille_apercu();
                            let taille = (l / 4, h / 4);
                            let rgba = film::Apercu::nouveau(taille).image(&p, &film::origine(), p.duree() / 3);
                            dire(Fait::Miniature(nom, p.duree(), taille, rgba));
                        }
                        Demande::Preparer(f, genre, a_du_son) => {
                            if genre == Genre::Video {
                                let _ = copies.send(f.clone());
                            }
                            if genre != Genre::Son
                                && let Ok(v) = media::vignettes(&f)
                            {
                                dire(Fait::Vignettes(f.clone(), v));
                            }
                            if genre == Genre::Son && a_du_son
                                && let Ok(v) = media::volumes(&f)
                            {
                                dire(Fait::Volumes(f, v));
                            }
                        }
                    }
                }
            }
        });
        std::thread::spawn({
            let stop = stop.clone();
            move || {
                for f in a_copier {
                    let Some(copie) = dossier::copie(&f) else { continue };
                    if copie.is_file() || media::copie_legere(&f, &copie, &stop).is_ok() {
                        dire(Fait::Copie(f, copie));
                    }
                }
            }
        });
        let film = Arc::new(Mutex::new(None::<PathBuf>));
        std::thread::spawn({
            let (film, stop, envoi, reveil) = (film.clone(), stop.clone(), envoi.clone(), reveil.clone());
            move || while !stop.load(Ordering::Relaxed) {
                // Le verrou de ce nom reste pris pendant le relevé : le film ne change pas en route.
                if let Some(f) = film.lock().expect("jamais empoisonné").as_deref() {
                    for d in partage::relever(f) {
                        let _ = envoi.send(Fait::Demande(d));
                        reveil();
                    }
                }
                std::thread::sleep(Duration::from_millis(300));
            }
        });
        Self { demandes, envoi, faits, reveil, stop, film }
    }

    /// Film dont on écoute les demandes des autres programmes.
    pub fn surveiller(&self, film: Option<PathBuf>) {
        *self.film.lock().expect("jamais empoisonné") = film;
    }

    pub fn demander(&self, d: Demande) {
        let _ = self.demandes.send(d);
    }

    pub fn fait(&self) -> Option<Fait> {
        self.faits.try_recv().ok()
    }

    /// Cherche une nouvelle version, sans jamais déranger : un échec va au journal.
    pub fn chercher_maj(&self) {
        let Some(programme) = dossier::programme() else { return };
        let (envoi, reveil) = (self.envoi.clone(), self.reveil.clone());
        std::thread::spawn(move || {
            maj::nettoyer(&programme);
            let adresse = std::env::var("STUDIO_MAJ").unwrap_or_else(|_| MAJ.into());
            match maj::chercher(&adresse, env!("CARGO_PKG_VERSION"), &dossier::donnees().join("maj"), &programme) {
                Ok(Some(p)) => {
                    let _ = envoi.send(Fait::MiseAJour(p));
                    reveil();
                }
                Ok(None) => {}
                Err(e) => dossier::noter(&format!("mise à jour : {e}")),
            }
        });
    }

    /// Un travail long, seul sur son fil.
    pub fn a_part(&self, f: impl FnOnce() -> Fait + Send + 'static) {
        let (envoi, reveil) = (self.envoi.clone(), self.reveil.clone());
        std::thread::spawn(move || {
            let _ = envoi.send(f());
            reveil();
        });
    }

    pub fn exporter(&self, projet: Projet, taille: (u32, u32), sortie: PathBuf, suivi: Arc<Suivi>) {
        self.a_part(move || {
            let r = film::exporter(projet, taille, &sortie, &suivi).map_err(|e| e.to_string());
            Fait::Exporte(sortie, r)
        });
    }
}

impl Drop for Travaux {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
