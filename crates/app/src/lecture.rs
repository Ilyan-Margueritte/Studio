//! Fil de lecture : prend les images et le son de `media`, ajoute le titre, suit l'horloge du son.

use crate::mesures::Compteurs;
use audio::{Horloge, Sortie};
use media::{Erreur, Flux, IMAGES_PAR_SECONDE};
use rendu::Moteur;
use rune::Pixels;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const LARGEUR: u32 = 960;
pub const HAUTEUR: u32 = 540;

pub struct Lecture {
    arret: Arc<AtomicBool>,
    fil: Option<JoinHandle<()>>,
}

impl Lecture {
    pub fn lancer(fichiers: Vec<PathBuf>, image: Pixels, c: Arc<Compteurs>) -> Result<Self, Erreur> {
        // Tous les décodeurs démarrent d'avance : leur file bornée les met en pause, et le
        // passage d'un clip au suivant n'attend pas le lancement de ffmpeg.
        // shortcut: un processus par clip dès le départ, à limiter au clip suivant pour le vrai montage.
        let videos: Vec<_> = fichiers
            .iter()
            .map(|f| Flux::images(f, 0.0, LARGEUR, HAUTEUR))
            .collect::<Result<_, _>>()?;
        let sons: Vec<_> = fichiers.iter().map(|f| Flux::son(f, 0.0)).collect::<Result<_, _>>()?;
        let arret = Arc::new(AtomicBool::new(false));
        let stop = arret.clone();
        let fil = std::thread::spawn(move || lire(videos, sons, &image, &c, &stop));
        Ok(Self { arret, fil: Some(fil) })
    }
}

impl Drop for Lecture {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
        if let Some(f) = self.fil.take() {
            let _ = f.join();
        }
    }
}

fn lire(videos: Vec<Flux>, sons: Vec<Flux>, image: &Pixels, c: &Compteurs, stop: &AtomicBool) {
    let mut moteur = Moteur::nouveau(LARGEUR as u16, HAUTEUR as u16);
    let mut images = videos.iter().flat_map(|v| std::iter::from_fn(|| v.suivant()));
    // La première image est prête avant de lancer le son.
    let mut prochaine = images.next();

    // `_sortie` garde le son ouvert pendant la lecture.
    let (_sortie, horloge) = match Sortie::ouvrir() {
        Ok((s, tx)) => {
            std::thread::spawn(move || {
                for m in sons.iter().flat_map(|s| std::iter::from_fn(|| s.suivant())) {
                    let e = m.as_chunks::<4>().0.iter().map(|o| f32::from_le_bytes(*o)).collect();
                    if tx.send(e).is_err() {
                        return;
                    }
                }
            });
            let h = s.horloge();
            (Some(s), h)
        }
        Err(e) => {
            c.sans_son(e);
            (None, Horloge::Pc { depart: Instant::now() })
        }
    };

    let mut n: u64 = 0;
    while let Some(mut rgba) = prochaine {
        let prevue = n as f64 / f64::from(IMAGES_PAR_SECONDE);
        loop {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let attente = prevue - horloge.secondes();
            if attente <= 0.0 {
                break;
            }
            // Par petits pas : l'horloge du son avance par à-coups et peut s'arrêter.
            std::thread::sleep(Duration::from_secs_f64(attente.min(0.005)));
        }
        let retard = horloge.secondes() - prevue;
        if retard > 1.0 / f64::from(IMAGES_PAR_SECONDE) {
            c.perdue();
        } else {
            let debut = Instant::now();
            // Le titre rejoue toutes les 4 secondes.
            moteur.titre(&mut rgba, "Un titre animé", prevue % 4.0);
            c.composee(debut.elapsed(), retard);
            image.set(LARGEUR, HAUTEUR, rgba);
            c.envoyee();
        }
        n += 1;
        prochaine = images.next();
    }
    c.fini();
}
