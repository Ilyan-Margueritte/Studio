//! Ce qu'il faut savoir d'un fichier : durée, son, vignettes, forme du son.

use crate::{Erreur, Flux, commande, commande_de_fond};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Infos {
    /// En secondes. Zéro pour une image fixe.
    pub duree: f64,
    pub image_fixe: bool,
    pub video: bool,
    pub son: bool,
}

/// Interroge `ffprobe`.
pub fn sonder(f: &Path) -> Result<Infos, Erreur> {
    let r = commande("ffprobe")?
        .args(["-v", "error", "-of", "json", "-show_entries"])
        .arg("format=duration,format_name:stream=codec_type,duration:stream_disposition=attached_pic")
        .arg(f)
        .output()
        .map_err(|e| Erreur::Fichier(e.to_string()))?;
    lire(&r.stdout).ok_or_else(|| Erreur::Fichier("ce n'est ni une vidéo, ni une image, ni un son.".into()))
}

fn lire(json: &[u8]) -> Option<Infos> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    let pistes = v["streams"].as_array()?;
    // La pochette d'un MP3 est annoncée comme une vidéo.
    let video = pistes.iter().any(|p| p["codec_type"] == "video" && p["disposition"]["attached_pic"] != 1);
    let son = pistes.iter().any(|p| p["codec_type"] == "audio");
    if !video && !son {
        return None;
    }
    let format = v["format"]["format_name"].as_str().unwrap_or_default();
    let image_fixe = !son && (format == "image2" || format.ends_with("_pipe"));
    let secondes = |x: &serde_json::Value| x.as_str()?.parse::<f64>().ok().filter(|d| d.is_finite() && *d >= 0.0);
    // Pour une vidéo, la piste d'images commande : le son dure souvent un peu plus longtemps.
    let duree = (pistes.iter().find(|p| p["codec_type"] == if video { "video" } else { "audio" }))
        .and_then(|p| secondes(&p["duration"]))
        .or_else(|| secondes(&v["format"]["duration"]))
        .unwrap_or(0.0);
    Some(Infos { duree: if image_fixe { 0.0 } else { duree }, image_fixe, video, son })
}

pub const LARGEUR_VIGNETTE: u32 = 96;
pub const HAUTEUR_VIGNETTE: u32 = 54;
/// Une vignette toutes les 2 secondes.
pub const VIGNETTE_TOUTES_LES: u32 = 2;

pub const OCTETS_VIGNETTE: usize = (LARGEUR_VIGNETTE * HAUTEUR_VIGNETTE * 4) as usize;

pub(crate) fn filtre_vignettes() -> String {
    format!(
        "fps=1/{VIGNETTE_TOUTES_LES}:start_time=0:round=up,scale={LARGEUR_VIGNETTE}:{HAUTEUR_VIGNETTE}:force_original_aspect_ratio=increase:flags=bilinear,crop={LARGEUR_VIGNETTE}:{HAUTEUR_VIGNETTE},format=rgba"
    )
}

/// Vignettes RGBA d'une vidéo, ou l'unique vignette d'une image. `premiere` : s'arrête à la première.
/// Passe après tout le reste. [`crate::copie_legere`] les donne aussi, sans relire la vidéo.
pub fn vignettes(f: &Path, premiere: bool) -> Result<Vec<Vec<u8>>, Erreur> {
    let mut c = commande_de_fond("ffmpeg")?;
    c.args(["-v", "error", "-i"]).arg(f).args(["-an", "-vf", &filtre_vignettes()]);
    if premiere {
        c.args(["-frames:v", "1"]);
    }
    c.args(["-f", "rawvideo", "pipe:1"]);
    let flux = Flux::lancer(c, OCTETS_VIGNETTE, 8)?;
    Ok(std::iter::from_fn(|| flux.suivant()).collect())
}

/// Force du son, de 0 à 1, dix fois par seconde.
pub fn volumes(f: &Path) -> Result<Vec<f32>, Erreur> {
    const FREQUENCE: usize = 8000;
    let mut c = commande_de_fond("ffmpeg")?;
    c.args(["-v", "error", "-i"]).arg(f);
    c.args(["-vn", "-ac", "1", "-ar", &FREQUENCE.to_string(), "-f", "f32le", "pipe:1"]);
    let flux = Flux::lancer(c, FREQUENCE / 10 * 4, 8)?;
    let force = |m: Vec<u8>| {
        (m.as_chunks::<4>().0.iter()).fold(0.0_f32, |a, o| a.max(f32::from_le_bytes(*o).abs())).min(1.0)
    };
    Ok(std::iter::from_fn(|| flux.suivant()).map(force).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_mp3_a_pochette_et_photo() {
        let i = |s: &str| lire(s.as_bytes());
        let v = i(r#"{"streams":[{"codec_type":"video","duration":"2.5"},{"codec_type":"audio","duration":"2.6"}],"format":{"duration":"2.6","format_name":"mov,mp4"}}"#);
        assert_eq!(v, Some(Infos { duree: 2.5, image_fixe: false, video: true, son: true }));
        let mp3 = i(r#"{"streams":[{"codec_type":"audio","duration":"9"},{"codec_type":"video","disposition":{"attached_pic":1}}],"format":{"format_name":"mp3"}}"#);
        assert_eq!(mp3, Some(Infos { duree: 9.0, image_fixe: false, video: false, son: true }));
        let photo = i(r#"{"streams":[{"codec_type":"video"}],"format":{"format_name":"png_pipe"}}"#);
        assert_eq!(photo, Some(Infos { duree: 0.0, image_fixe: true, video: true, son: false }));
        assert_eq!(i(r#"{"streams":[],"format":{}}"#), None);
        assert_eq!(i(""), None);
    }
}
