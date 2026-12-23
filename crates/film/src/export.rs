//! Export du film en MP4.

use crate::{Images, Son, origine};
use media::{Encodeur, Erreur};
use projet::Projet;
use std::collections::BTreeSet;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Partagé avec l'interface pendant l'export.
#[derive(Default)]
pub struct Suivi {
    /// Images écrites.
    pub faites: AtomicU32,
    /// Morceaux de son préparés, un par image, avant la première image.
    pub sons: AtomicU32,
    pub annuler: AtomicBool,
    /// Noms des fichiers dont l'image ou le son manque dans la vidéo.
    pub illisibles: Mutex<Vec<String>>,
}

/// `sortie` est-elle un fichier du film, même écrite autrement ? L'exporter le détruirait.
pub fn sert_dans_le_film(projet: &Projet, sortie: &Path) -> bool {
    let vrai = |f: &Path| std::fs::canonicalize(f).ok();
    let ici = vrai(sortie);
    projet.medias.iter().any(|m| m.chemin == sortie || ici.is_some() && vrai(&m.chemin) == ici)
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
        suivi.sons.fetch_add(1, Ordering::Relaxed);
        for s in m {
            f.write_all(&s.to_le_bytes()).map_err(disque)?;
        }
    }
    f.flush().map_err(disque)?;
    drop(f);

    let mut encodeur = Encodeur::nouveau(&video.0, taille.0, taille.1, &son.0)?;
    let mut images = Images::nouveau(projet.clone(), origine(), 0, taille);
    while let Some((n, i)) = images.suivante() {
        if stop() {
            return Ok(false);
        }
        encodeur.image(&i)?;
        suivi.faites.store(n + 1, Ordering::Relaxed);
    }
    if !encodeur.finir(stop)? {
        return Ok(false);
    }
    let ids: BTreeSet<_> = lecteur.illisibles().chain(images.illisibles()).collect();
    let nom = |m: &projet::Media| m.chemin.file_name().unwrap_or_default().to_string_lossy().into_owned();
    *suivi.illisibles.lock().expect("jamais empoisonné") = ids.into_iter().filter_map(|id| projet.media(id)).map(nom).collect();
    std::fs::rename(&video.0, sortie).map_err(disque)?;
    Ok(true)
}
