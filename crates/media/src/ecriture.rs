//! Écriture de vidéos MP4 : l'export, et les copies légères de l'aperçu.

use crate::infos::{OCTETS_VIGNETTE, filtre_vignettes};
use crate::{Erreur, IMAGES_PAR_SECONDE, commande, commande_de_fond};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Grand côté des copies légères.
const COTE_COPIE: u32 = 960;

/// Reçoit des images RGBA une à une et écrit un MP4 (H.264 et AAC).
pub struct Encodeur {
    enfant: Child,
    entree: Option<ChildStdin>,
}

impl Encodeur {
    /// `son` : fichier brut `f32` stéréo à 48 kHz.
    pub fn nouveau(sortie: &Path, largeur: u32, hauteur: u32, son: &Path) -> Result<Self, Erreur> {
        // 8 Mbit/s en Full HD, la qualité conseillée par YouTube.
        let debit = u64::from(largeur) * u64::from(hauteur) * 8_000_000 / (1920 * 1080);
        let mut c = commande("ffmpeg")?;
        c.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{largeur}x{hauteur}")]);
        c.args(["-r", &IMAGES_PAR_SECONDE.to_string(), "-i", "pipe:0"]);
        c.args(["-f", "f32le", "-ar", "48000", "-ac", "2", "-i"]).arg(son);
        c.args(["-map", "0:v", "-map", "1:a", "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p"]);
        c.args(["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"]);
        c.args(["-c:v", "libopenh264", "-b:v", &debit.to_string(), "-g", "60"]);
        c.args(["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", "-f", "mp4"]).arg(sortie);
        let mut enfant = (c.stdin(Stdio::piped()).stderr(Stdio::piped()).spawn())
            .map_err(|e| Erreur::Fichier(e.to_string()))?;
        let entree = enfant.stdin.take();
        Ok(Self { enfant, entree })
    }

    pub fn image(&mut self, rgba: &[u8]) -> Result<(), Erreur> {
        let r = self.entree.as_mut().expect("ouverte jusqu'à finir()").write_all(rgba);
        r.map_err(|_| self.panne())
    }

    /// Attend la fin de l'écriture. Rend `false` si `stop` l'a interrompue.
    pub fn finir(mut self, stop: impl Fn() -> bool) -> Result<bool, Erreur> {
        self.entree = None;
        loop {
            match self.enfant.try_wait() {
                Ok(Some(s)) if s.success() => return Ok(true),
                Ok(None) if stop() => return Ok(false),
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                _ => return Err(self.panne()),
            }
        }
    }

    fn panne(&mut self) -> Erreur {
        self.entree = None;
        let mut m = String::new();
        if let Some(mut e) = self.enfant.stderr.take() {
            let _ = e.read_to_string(&mut m);
        }
        Erreur::Export(m.trim().to_owned())
    }
}

impl Drop for Encodeur {
    fn drop(&mut self) {
        self.entree = None;
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

/// Écrit une seule image RGBA en PNG.
pub fn ecrire_png(rgba: &[u8], largeur: u32, hauteur: u32, sortie: &Path) -> Result<(), Erreur> {
    let mut c = commande("ffmpeg")?;
    c.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{largeur}x{hauteur}"), "-i", "pipe:0", "-frames:v", "1", "-update", "1", "-pix_fmt", "rgb24", "-f", "image2", "-c:v", "png"]);
    let mut enfant = (c.arg(sortie).stdin(Stdio::piped()).stderr(Stdio::piped()).spawn()).map_err(|e| Erreur::Fichier(e.to_string()))?;
    let entree = enfant.stdin.take();
    let mut e = Encodeur { enfant, entree };
    e.image(rgba)?;
    e.finir(|| false).map(|_| ())
}

/// Copie en 540p, rapide à lire même sur un petit PC. `stop` l'interrompt.
/// La copie n'apparaît sous son nom que lorsqu'elle est complète.
/// `vignette` reçoit au passage chaque vignette : la vidéo d'origine n'est lue qu'une fois.
pub fn copie_legere(source: &Path, copie: &Path, stop: &AtomicBool, mut vignette: impl FnMut(Vec<u8>) + Send) -> Result<(), Erreur> {
    let partielle = copie.with_extension("partiel");
    let mut c = commande_de_fond("ffmpeg")?;
    c.args(["-v", "error", "-y", "-i"]).arg(source).arg("-filter_complex").arg(format!(
        "[0:v:0]fps={IMAGES_PAR_SECONDE},scale='min({COTE_COPIE},iw)':'min({COTE_COPIE},ih)':force_original_aspect_ratio=decrease:force_divisible_by=2:flags=bilinear,format=yuv420p,split[v][p];[p]{}[m]",
        filtre_vignettes()
    ));
    c.args(["-map", "[v]", "-map", "0:a:0?"]);
    // Une image complète toutes les demi-secondes : se déplacer dans le film est immédiat.
    c.args(["-c:v", "libopenh264", "-b:v", "3M", "-g", "15", "-c:a", "aac", "-b:a", "160k", "-f", "mp4"]);
    c.arg(&partielle).args(["-map", "[m]", "-f", "rawvideo", "pipe:1"]).stdout(Stdio::piped());
    let mut enfant = c.spawn().map_err(|e| Erreur::Fichier(e.to_string()))?;
    let mut sortie = enfant.stdout.take().expect("demandée juste au-dessus");
    let reussi = std::thread::scope(|fils| {
        fils.spawn(move || {
            let mut m = vec![0; OCTETS_VIGNETTE];
            while sortie.read_exact(&mut m).is_ok() {
                vignette(m.clone());
            }
        });
        loop {
            match enfant.try_wait() {
                Ok(Some(s)) => break s.success(),
                Ok(None) if !stop.load(Ordering::Relaxed) => std::thread::sleep(Duration::from_millis(50)),
                _ => {
                    let _ = enfant.kill();
                    let _ = enfant.wait();
                    break false;
                }
            }
        }
    });
    if reussi && std::fs::rename(&partielle, copie).is_ok() {
        return Ok(());
    }
    let _ = std::fs::remove_file(&partielle);
    Err(Erreur::Fichier("la copie légère n'a pas pu être créée.".into()))
}
