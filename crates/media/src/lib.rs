//! Lecture des médias par `ffmpeg` / `ffprobe`, lancés comme processus séparés.
//! Rien n'est chargé en entier : les images et le son arrivent au fil de l'eau.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, sync_channel};

mod ecriture;
mod infos;
pub use ecriture::{Encodeur, copie_legere, ecrire_png};
pub use infos::{HAUTEUR_VIGNETTE, Infos, LARGEUR_VIGNETTE, OCTETS_VIGNETTE, VIGNETTE_TOUTES_LES, sonder, vignettes, volumes};

pub const IMAGES_PAR_SECONDE: u32 = 30;
pub const FREQUENCE_SON: u32 = 48_000;

/// Images gardées d'avance. Quatre images 960x540 pèsent 8 Mo.
const IMAGES_D_AVANCE: usize = 4;
/// Morceaux de son gardés d'avance (1/30 s chacun).
const SONS_D_AVANCE: usize = 16;

#[derive(Debug)]
pub enum Erreur {
    /// `ffmpeg` n'est pas à côté du programme.
    OutilAbsent(PathBuf),
    Fichier(String),
    Export(String),
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutilAbsent(p) => write!(
                f,
                "Il manque un fichier du logiciel ({}). Décompressez le zip en entier, puis relancez.",
                p.display()
            ),
            Self::Export(m) => write!(
                f,
                "La vidéo n'a pas pu être créée. Vérifiez qu'il reste de la place sur le disque, puis réessayez. ({m})"
            ),
            Self::Fichier(m) => write!(f, "Impossible de lire ce fichier : {m}"),
        }
    }
}
impl std::error::Error for Erreur {}

/// Chemin de `ffmpeg` ou `ffprobe` : dossier `outils` à côté du programme.
/// Pendant le développement, la variable `STUDIO_OUTILS` désigne un autre dossier.
/// Jamais le PATH : une version GPL installée ailleurs masquerait un problème du zip.
pub fn outil(nom: &str) -> Result<PathBuf, Erreur> {
    let dossier = match std::env::var_os("STUDIO_OUTILS") {
        Some(d) => PathBuf::from(d),
        None => std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.join("outils")))
            .unwrap_or_else(|| PathBuf::from("outils")),
    };
    let chemin = dossier.join(format!("{nom}{}", std::env::consts::EXE_SUFFIX));
    if chemin.is_file() { Ok(chemin) } else { Err(Erreur::OutilAbsent(chemin)) }
}

/// Prépare une commande sans entrée ni fenêtre de console sous Windows.
pub fn commande(nom: &str) -> Result<Command, Erreur> {
    preparer(nom, false)
}

/// Comme `commande`, mais passe après tout le reste. `nom` peut contenir un sous-dossier d'`outils`.
pub fn commande_de_fond(nom: &str) -> Result<Command, Erreur> {
    preparer(nom, true)
}

/// `fond` : passe après tout le reste, pour ne pas gêner la lecture.
fn preparer(nom: &str, fond: bool) -> Result<Command, Erreur> {
    let mut c = Command::new(outil(nom)?);
    c.stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;
        c.creation_flags(CREATE_NO_WINDOW | if fond { BELOW_NORMAL_PRIORITY_CLASS } else { 0 });
    }
    #[cfg(unix)]
    if fond {
        use std::os::unix::process::CommandExt;
        unsafe extern "C" {
            fn nice(plus: std::ffi::c_int) -> std::ffi::c_int;
        }
        // SAFETY: `nice` est permis entre `fork` et `exec`, et ne touche à aucune mémoire.
        unsafe {
            c.pre_exec(|| {
                nice(19);
                Ok(())
            });
        }
    }
    Ok(c)
}

/// Un flux de morceaux de taille fixe produit par un processus `ffmpeg`.
pub struct Flux {
    enfant: Child,
    morceaux: Option<Receiver<Vec<u8>>>,
}

impl Flux {
    fn lancer(mut c: Command, taille: usize, avance: usize) -> Result<Self, Erreur> {
        let mut enfant =
            c.stdout(Stdio::piped()).spawn().map_err(|e| Erreur::Fichier(e.to_string()))?;
        let mut sortie = enfant.stdout.take().expect("stdout demandé juste au-dessus");
        let (tx, rx) = sync_channel(avance);
        std::thread::spawn(move || {
            loop {
                let mut m = vec![0; taille];
                if sortie.read_exact(&mut m).is_err() || tx.send(m).is_err() {
                    return;
                }
            }
        });
        Ok(Self { enfant, morceaux: Some(rx) })
    }

    /// Images RGBA de `largeur` x `hauteur`, à cadence fixe, à partir de `debut` secondes.
    /// À `zoom` 1 le plan remplit toute l'image et ce qui dépasse est coupé ; plus petit, il est
    /// entouré de noir.
    /// (x, y), de 0 à 1 : la partie gardée d'une image trop grande, ou la place d'une petite.
    /// `vitesse` 2 : deux fois moins d'images pour la même partie du fichier.
    pub fn images(f: &Path, debut: f64, largeur: u32, hauteur: u32, zoom: f32, (x, y): (f32, f32), vitesse: f32) -> Result<Self, Erreur> {
        let mut c = commande("ffmpeg")?;
        let grand = |v: u32| (v as f32 * zoom).round() as u32;
        c.args(["-v", "error", "-ss", &debut.to_string(), "-i"]).arg(f).args([
            "-an",
            "-vf",
            &format!(
                "{}fps={IMAGES_PAR_SECONDE},scale={}:{}:force_original_aspect_ratio=increase:flags=bilinear,\
                 crop='min(iw,{largeur})':'min(ih,{hauteur})':(iw-ow)*{x}:(ih-oh)*{y},pad={largeur}:{hauteur}:(ow-iw)*{x}:(oh-ih)*{y}",
                if vitesse == 1.0 { String::new() } else { format!("setpts=(PTS-STARTPTS)/{vitesse},") },
                grand(largeur),
                grand(hauteur)
            ),
            "-pix_fmt",
            "rgba",
            "-f",
            "rawvideo",
            "pipe:1",
        ]);
        Self::lancer(c, (largeur * hauteur * 4) as usize, IMAGES_D_AVANCE)
    }

    /// Son stéréo `f32` entrelacé à 48 kHz, à partir de `debut` secondes. Plus vite ou plus
    /// lentement, les voix gardent leur hauteur.
    pub fn son(f: &Path, debut: f64, vitesse: f32) -> Result<Self, Erreur> {
        let mut c = commande("ffmpeg")?;
        c.args(["-v", "error", "-ss", &debut.to_string(), "-i"]).arg(f);
        if vitesse != 1.0 {
            c.args(["-af", &tempo(vitesse)]);
        }
        c.args([
            "-vn", "-ac", "2", "-ar", "48000", "-f", "f32le", "pipe:1",
        ]);
        let taille = (FREQUENCE_SON / IMAGES_PAR_SECONDE) as usize * 2 * 4;
        Self::lancer(c, taille, SONS_D_AVANCE)
    }

    /// Prochain morceau, ou `None` à la fin du fichier.
    pub fn suivant(&self) -> Option<Vec<u8>> {
        self.morceaux.as_ref()?.recv().ok()
    }

    /// Une fois la fin atteinte : `ffmpeg` a-t-il tout lu sans panne ?
    pub fn reussi(&mut self) -> bool {
        self.enfant.wait().is_ok_and(|s| s.success())
    }
}

/// Hors de 0,5 à 2, `atempo` saute des bouts de son : on l'enchaîne.
fn tempo(mut v: f32) -> String {
    let mut pas = vec![];
    while !(0.5..=2.0).contains(&v) {
        let p = if v > 2.0 { 2.0 } else { 0.5 };
        pas.push(p);
        v /= p;
    }
    pas.push(v);
    pas.iter().map(|p| format!("atempo={p}")).collect::<Vec<_>>().join(",")
}

/// Une image avec sa transparence, réduite si son grand côté dépasse `cote` : (largeur, hauteur, RGBA).
pub fn photo(f: &Path, cote: u32) -> Result<(u32, u32, Vec<u8>), Erreur> {
    let r = commande("ffmpeg")?.args(["-v", "error", "-i"]).arg(f)
        .args(["-frames:v", "1", "-vf", &format!("scale='min({cote},iw)':'min({cote},ih)':force_original_aspect_ratio=decrease:flags=bilinear")])
        .args(["-pix_fmt", "rgba", "-c:v", "pam", "-f", "image2pipe", "pipe:1"])
        .output()
        .map_err(|e| Erreur::Fichier(e.to_string()))?;
    lire_pam(r.stdout).ok_or_else(|| Erreur::Fichier("cette image est illisible.".into()))
}

/// PAM : quelques lignes « NOM valeur », « ENDHDR », puis les points.
fn lire_pam(mut octets: Vec<u8>) -> Option<(u32, u32, Vec<u8>)> {
    const FIN: &[u8] = b"ENDHDR\n";
    let debut = octets.iter().take(200).collect::<Vec<_>>().windows(FIN.len()).position(|w| w.iter().copied().eq(FIN))? + FIN.len();
    let entete = std::str::from_utf8(&octets[..debut]).ok()?;
    let valeur = |nom: &str| entete.lines().find_map(|l| l.strip_prefix(nom)?.trim().parse::<u32>().ok());
    let (l, h) = (valeur("WIDTH ")?, valeur("HEIGHT ")?);
    octets.drain(..debut);
    (octets.len() == l as usize * h as usize * 4).then_some((l, h, octets))
}

impl Drop for Flux {
    fn drop(&mut self) {
        // Le récepteur part d'abord : le fil de lecture ne reste pas bloqué sur une file pleine.
        self.morceaux = None;
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::lire_pam;

    #[test]
    fn pam() {
        let entete = b"P7\nWIDTH 2\nHEIGHT 1\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n";
        let mut bon = entete.to_vec();
        bon.extend([1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(lire_pam(bon.clone()), Some((2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8])));
        bon.pop();
        assert_eq!(lire_pam(bon), None);
        assert_eq!(lire_pam(vec![]), None);
    }
}
