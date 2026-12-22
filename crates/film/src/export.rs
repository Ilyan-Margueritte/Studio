//! Export du film en MP4.

use crate::{Images, Son, origine};
use media::{Encodeur, Erreur};
use projet::Projet;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Partagé avec l'interface pendant l'export.
#[derive(Default)]
pub struct Suivi {
    /// Images écrites.
    pub faites: AtomicU32,
    pub annuler: AtomicBool,
}

struct Temporaire(PathBuf);
impl Drop for Temporaire {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn disque(e: std::io::Error) -> Erreur {
    Erreur::Export(e.to_string())
}

/// Écrit `sortie`. Rend `false` si l'utilisateur a annulé. En cas d'échec ou d'annulation,
/// `sortie` n'est pas touchée.
pub fn exporter(projet: Projet, taille: (u32, u32), sortie: &Path, suivi: &Suivi) -> Result<bool, Erreur> {
    if projet.duree() == 0 {
        return Err(Erreur::Export("le film est vide".into()));
    }
    let projet = Arc::new(projet);
    let son = Temporaire(sortie.with_extension("son-temporaire"));
    let video = Temporaire(sortie.with_extension("video-temporaire"));
    let stop = || suivi.annuler.load(Ordering::Relaxed);

    let mut f = BufWriter::new(std::fs::File::create(&son.0).map_err(disque)?);
    let mut lecteur = Son::nouveau(projet.clone(), origine(), 0);
    while let Some(m) = lecteur.suivant() {
        if stop() {
            return Ok(false);
        }
        for s in m {
            f.write_all(&s.to_le_bytes()).map_err(disque)?;
        }
    }
    f.flush().map_err(disque)?;
    drop(f);

    let mut encodeur = Encodeur::nouveau(&video.0, taille.0, taille.1, &son.0)?;
    let mut images = Images::nouveau(projet, origine(), 0, taille);
    while let Some((n, i)) = images.suivante() {
        if stop() {
            return Ok(false);
        }
        encodeur.image(&i)?;
        suivi.faites.store(n + 1, Ordering::Relaxed);
    }
    encodeur.finir()?;
    std::fs::rename(&video.0, sortie).map_err(disque)?;
    Ok(true)
}
