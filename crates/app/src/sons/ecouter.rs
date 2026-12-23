//! Joue un son seul, hors du film, pour l'écouter avant de l'ajouter.

use audio::{FREQUENCE, Sortie};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::TrySendError;
use std::time::{Duration, Instant};

pub enum Matiere {
    /// 48 kHz, une voie.
    Calcule(Vec<f32>),
    Fichier(PathBuf),
}

/// Rend quand le son est fini, ou dès que `arret` est levé. À appeler hors de l'interface.
pub fn jouer(m: Matiere, arret: &AtomicBool) -> Result<(), String> {
    match m {
        Matiere::Calcule(s) => envoyer(s.chunks(1600).map(|c| c.iter().flat_map(|x| [*x, *x]).collect()), arret),
        Matiere::Fichier(f) => {
            let flux = media::Flux::son(&f, 0.0, 1.0).map_err(|e| e.to_string())?;
            let morceaux = std::iter::from_fn(|| flux.suivant());
            envoyer(morceaux.map(|m| m.as_chunks::<4>().0.iter().map(|o| f32::from_le_bytes(*o)).collect()), arret)
        }
    }
}

fn envoyer(morceaux: impl Iterator<Item = Vec<f32>>, arret: &AtomicBool) -> Result<(), String> {
    const PAS: Duration = Duration::from_millis(10);
    let (sortie, tx) = Sortie::ouvrir().map_err(|e| format!("{}. ({e})", crate::fichiers::PAS_DE_SON))?;
    let mut donnes = 0;
    for mut m in morceaux {
        donnes += m.len() / 2;
        loop {
            if arret.load(Ordering::Relaxed) {
                return Ok(());
            }
            match tx.try_send(m) {
                Ok(()) => break,
                Err(TrySendError::Full(x)) => m = x,
                Err(TrySendError::Disconnected(_)) => return Ok(()),
            }
            std::thread::sleep(PAS);
        }
    }
    drop(tx);
    // La carte son a encore de l'avance : couper maintenant mangerait la fin.
    let (fin, horloge) = (donnes as f64 / f64::from(FREQUENCE), sortie.horloge());
    // Carte débranchée : son horloge s'arrête, pas nous.
    let limite = Instant::now() + Duration::from_secs_f64((fin - horloge.secondes()).max(0.0) + 1.0);
    while horloge.secondes() < fin && Instant::now() < limite && !arret.load(Ordering::Relaxed) {
        std::thread::sleep(PAS);
    }
    Ok(())
}
