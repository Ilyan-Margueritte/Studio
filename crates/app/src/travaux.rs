//! Tout ce qui prend du temps se fait ici, en dehors de l'interface.

use crate::dossier;
use film::Suivi;
use parole::Phrase;
use projet::{Action, Genre, Id, Images, Projet};
use rune::Waker;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// `STUDIO_MAJ` la remplace pendant les essais ; la signature reste exigée.
const MAJ: &str = "https://github.com/Ilyan-Margueritte/Studio/releases/latest/download/maj.json";

pub enum Demande {
    /// Numéro de l'import, et fichier choisi par l'utilisateur.
    Importer(u32, PathBuf),
    /// Ajoute un fichier importé à un film qui n'est plus ouvert.
    Ranger(String, PathBuf, Action),
    /// Vignettes, forme du son et copie légère d'un fichier du film.
    Preparer(PathBuf, Genre, bool),
    /// Le fichier est-il toujours à sa place ?
    Verifier(PathBuf),
    /// Petite image d'un film enregistré, pour l'accueil.
    Miniature(String),
}

pub enum Fait {
    Catalogue(crate::plugins::catalogue::Nouvelle),
    Importe(u32, PathBuf, Result<Action, String>),
    Range(String, PathBuf, Result<(), String>),
    /// Fichiers du film ouvert retrouvés ailleurs.
    Retrouve(String, Result<Vec<Action>, String>),
    /// Le fichier est à sa place, ou non.
    Present(PathBuf, bool),
    Vignettes(PathBuf, Vec<Vec<u8>>),
    /// Une vignette, avec son rang, pendant que la copie légère se fait.
    Vignette(PathBuf, usize, Vec<u8>),
    Volumes(PathBuf, Vec<f32>),
    /// La copie légère attend son tour.
    CopieAFaire(PathBuf),
    /// `None` : elle n'a pas pu être faite.
    Copie(PathBuf, Option<PathBuf>),
    /// Nom du film, sa durée, taille et points de l'image.
    Miniature(String, Images, (u32, u32), Vec<u8>),
    Exporte(PathBuf, Result<bool, String>),
    MiseAJour(maj::Prete),
    /// Une version à télécharger soi-même.
    VersionDisponible(String),
    Demande(partage::Demande),
    /// Film écouté, et ce qui est dit dans chacun de ses fichiers.
    Paroles(String, Result<Vec<(Id, Vec<Phrase>)>, String>),
    /// Modèle de parole téléchargé.
    Modele(Result<(), String>),
    /// Octets que prennent les copies légères.
    Place(u64),
    /// Bruitages : formes, écoutes et ajouts.
    Sons(crate::sons::Recu),
    Ia(crate::ia::Nouvelle),
    /// Petite image d'une scène, avec l'empreinte de ce qu'elle montre.
    /// Plugin, ce qu'on lui a demandé, film ouvert à ce moment, et sa réponse.
    Plugin(String, plugins::Demande, String, Result<plugins::Reponse, plugins::Panne>),
    Scene(crate::scenes::Sujet, u64, (u32, u32), Vec<u8>),
}

/// Compte un travail tant qu'il existe : on ne quitte pas en laissant un `ffmpeg` derrière.
struct Occupe(Arc<AtomicUsize>);

impl Occupe {
    fn nouveau(n: &Arc<AtomicUsize>) -> Self {
        n.fetch_add(1, Ordering::Relaxed);
        Self(n.clone())
    }
}

impl Drop for Occupe {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub struct Travaux {
    /// Chacun a son fil : un import n'attend ni les vignettes, ni l'accueil.
    imports: Sender<Demande>,
    preparations: Sender<Demande>,
    miniatures: Sender<Demande>,
    envoi: Sender<Fait>,
    faits: Receiver<Fait>,
    reveil: Waker,
    stop: Arc<AtomicBool>,
    pub occupes: Arc<AtomicUsize>,
    film: Arc<Mutex<Option<PathBuf>>>,
}

fn fil(mut f: impl FnMut(Demande) + Send + 'static) -> Sender<Demande> {
    let (envoi, recues) = channel();
    std::thread::spawn(move || recues.into_iter().for_each(&mut f));
    envoi
}

impl Travaux {
    pub fn demarrer(reveil: Waker) -> Self {
        let (envoi, faits) = channel();
        let (copies, a_copier) = channel::<PathBuf>();
        let (stop, occupes) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        let dire = {
            let (envoi, reveil) = (envoi.clone(), reveil.clone());
            move |f| {
                let _ = envoi.send(f);
                reveil();
            }
        };
        let imports = fil({
            let dire = dire.clone();
            move |d| match d {
                Demande::Importer(n, f) => {
                    let r = film::importer(&f).map_err(|e| e.to_string());
                    dire(Fait::Importe(n, f, r));
                }
                Demande::Ranger(film, f, a) => {
                    let r = partage::agir(&dossier::chemin(&film), vec![a], Duration::from_secs(5)).map(|_| ());
                    dire(Fait::Range(film, f, r));
                }
                _ => {}
            }
        });
        let miniatures = fil({
            let dire = dire.clone();
            move |d| {
                if let Demande::Miniature(nom) = d
                    && let Some((duree, taille, rgba)) = miniature(&nom)
                {
                    dire(Fait::Miniature(nom, duree, taille, rgba));
                }
            }
        });
        let preparations = {
            let dire = dire.clone();
            let (envoi, recues) = channel();
            std::thread::spawn(move || {
                // Sur ce fil et en premier : une copie qu'on vient de rendre utile n'est jamais effacée.
                dossier::menage();
                for d in recues {
                    match d {
                        Demande::Verifier(f) => {
                            let la = f.is_file();
                            dire(Fait::Present(f, la));
                        }
                        Demande::Preparer(f, genre, a_du_son) => {
                            let la = f.is_file();
                            dire(Fait::Present(f.clone(), la));
                            match genre {
                                _ if !la => {}
                                Genre::Video => {
                                    if !copie_deja_faite(&f, &dire) {
                                        if let Ok(v) = media::vignettes(&f, true) {
                                            dire(Fait::Vignettes(f.clone(), v));
                                        }
                                        dire(Fait::CopieAFaire(f.clone()));
                                        let _ = copies.send(f);
                                    }
                                }
                                Genre::Image => {
                                    if let Ok(v) = media::vignettes(&f, true) {
                                        dire(Fait::Vignettes(f, v));
                                    }
                                }
                                Genre::Son => {
                                    if a_du_son && let Ok(v) = media::volumes(&f) {
                                        dire(Fait::Volumes(f, v));
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            });
            envoi
        };
        std::thread::spawn({
            let (dire, stop, occupes) = (dire.clone(), stop.clone(), Arc::clone(&occupes));
            move || {
                for f in a_copier {
                    let _occupe = Occupe::nouveau(&occupes);
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    // Le même fichier a pu être demandé deux fois.
                    if copie_deja_faite(&f, &dire) {
                        continue;
                    }
                    let Some(copie) = dossier::copie(&f) else {
                        dire(Fait::Copie(f, None));
                        continue;
                    };
                    let mut vignettes = vec![];
                    let r = media::copie_legere(&f, &copie, &stop, |v| {
                        dire(Fait::Vignette(f.clone(), vignettes.len() / media::OCTETS_VIGNETTE, v.clone()));
                        vignettes.extend(v);
                    });
                    match r {
                        Ok(()) => {
                            dossier::garder_vignettes(&copie, &vignettes);
                            dire(Fait::Copie(f, Some(copie)));
                        }
                        Err(_) if stop.load(Ordering::Relaxed) => return,
                        Err(e) => {
                            dossier::noter(&format!("copie légère : {e}"));
                            dire(Fait::Copie(f, None));
                        }
                    }
                }
            }
        });
        let film = Arc::new(Mutex::new(None::<PathBuf>));
        std::thread::spawn({
            let (film, stop) = (film.clone(), stop.clone());
            move || while !stop.load(Ordering::Relaxed) {
                // Le verrou de ce nom reste pris pendant le relevé : le film ne change pas en route.
                if let Some(f) = film.lock().expect("jamais empoisonné").as_deref() {
                    for d in partage::relever(f) {
                        dire(Fait::Demande(d));
                    }
                }
                std::thread::sleep(Duration::from_millis(300));
            }
        });
        Self { imports, preparations, miniatures, envoi, faits, reveil, stop, occupes, film }
    }

    /// Film dont on écoute les demandes des autres programmes.
    pub fn surveiller(&self, film: Option<PathBuf>) {
        *self.film.lock().expect("jamais empoisonné") = film;
    }

    pub fn demander(&self, d: Demande) {
        let fil = match d {
            Demande::Importer(..) | Demande::Ranger(..) => &self.imports,
            Demande::Preparer(..) | Demande::Verifier(_) => &self.preparations,
            Demande::Miniature(_) => &self.miniatures,
        };
        let _ = fil.send(d);
    }

    pub fn fait(&self) -> Option<Fait> {
        self.faits.try_recv().ok()
    }

    /// Cherche une nouvelle version, sans jamais déranger : un échec va au journal.
    pub fn chercher_maj(&self) {
        let Some(programme) = dossier::programme() else { return };
        let (envoi, reveil) = (self.envoi.clone(), self.reveil.clone());
        std::thread::spawn(move || {
            let adresse = std::env::var("STUDIO_MAJ").unwrap_or_else(|_| MAJ.into());
            let (actuelle, travail) = (env!("CARGO_PKG_VERSION"), dossier::donnees().join("maj"));
            // Sous Linux, le programme est dans un dossier système : on annonce, on ne remplace rien.
            let trouve = if cfg!(windows) {
                maj::nettoyer(&programme);
                maj::chercher(&adresse, actuelle, &travail, &programme).map(|p| p.map(Fait::MiseAJour))
            } else {
                maj::annoncee(&adresse, actuelle, &travail).map(|v| v.map(Fait::VersionDisponible))
            };
            match trouve {
                Ok(Some(f)) => {
                    let _ = envoi.send(f);
                    reveil();
                }
                Ok(None) => {}
                Err(e) => dossier::noter(&format!("mise à jour : {e}")),
            }
        });
    }

    /// Un travail long, seul sur son fil.
    pub fn a_part(&self, f: impl FnOnce() -> Fait + Send + 'static) {
        let (envoi, reveil, occupe) = (self.envoi.clone(), self.reveil.clone(), Occupe::nouveau(&self.occupes));
        std::thread::spawn(move || {
            let fait = f();
            drop(occupe);
            let _ = envoi.send(fait);
            reveil();
        });
    }

    pub fn exporter(&self, projet: Projet, taille: (u32, u32), sortie: PathBuf, suivi: Arc<Suivi>) {
        self.a_part(move || {
            let r = film::exporter(projet, taille, &sortie, &suivi).map_err(|e| e.to_string());
            Fait::Exporte(sortie, r)
        });
    }

    /// Arrête les travaux de fond et attend qu'ils aient rangé leurs fichiers, `patience` au plus.
    /// L'export et l'écoute ont leur propre arrêt, à demander avant.
    pub fn arreter(&self, patience: Duration) {
        self.stop.store(true, Ordering::Relaxed);
        let fin = Instant::now() + patience;
        while self.occupes.load(Ordering::Relaxed) > 0 && Instant::now() < fin {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Travaux {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Donne la copie légère et ses vignettes si elles sont déjà sur le disque.
fn copie_deja_faite(f: &std::path::Path, dire: &impl Fn(Fait)) -> bool {
    let Some(copie) = dossier::copie(f).filter(|c| c.is_file()) else { return false };
    dossier::servir(&copie);
    dire(Fait::Copie(f.to_owned(), Some(copie.clone())));
    let vignettes = dossier::vignettes(&copie).or_else(|| {
        // Une copie d'une ancienne version n'a pas les siennes.
        let v = media::vignettes(&copie, false).ok()?;
        dossier::garder_vignettes(&copie, &v.concat());
        Some(v)
    });
    if let Some(v) = vignettes {
        dire(Fait::Vignettes(f.to_owned(), v));
    }
    true
}

/// Durée, taille et image d'un film. Gardée sur le disque tant que le film ne change pas.
fn miniature(nom: &str) -> Option<(Images, (u32, u32), Vec<u8>)> {
    if let Some(m) = dossier::miniature(nom) {
        return Some(m);
    }
    // Un film abîmé garde une tuile vide : l'erreur est dite quand on l'ouvre.
    let p = dossier::ouvrir(nom).ok()?;
    let (l, h) = p.format.taille_apercu();
    // La moitié : les tuiles de l'accueil sont grandes.
    let taille = (l / 2, h / 2);
    // Un film fait seulement de scènes pas encore posées montre la première.
    let seule = p.scenes.iter().find(|_| p.duree() == 0).map(|s| p.scene_seule(s.id));
    let vu = seule.as_ref().unwrap_or(&p);
    let rgba = film::Apercu::nouveau(taille).image(vu, &film::origine(), vu.duree() / 3);
    // Un fichier absent peut revenir : son image noire ne se garde pas.
    if p.medias_utiles().all(|m| m.chemin.is_file()) {
        dossier::garder_miniature(nom, p.duree(), taille, &rgba);
    }
    Some((p.duree(), taille, rgba))
}
