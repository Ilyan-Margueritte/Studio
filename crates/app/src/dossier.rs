//! Fichiers de Studio : films enregistrés, copies légères, journal, diagnostic.

pub use partage::versions::{jeter, reprendre};
pub use partage::{chemin, donnees, films};
use partage::remplacer;
use projet::{Images, Projet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Dossier du programme.
pub fn programme() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_owned())
}

pub fn enregistrer(nom: &str, projet: &Projet) -> std::io::Result<()> {
    remplacer(&chemin(nom), projet.ecrire().as_bytes())
}

pub fn ouvrir(nom: &str) -> Result<Projet, String> {
    let json = std::fs::read_to_string(chemin(nom)).map_err(|e| format!("Ce film n'a pas pu être lu ({e})."))?;
    Projet::lire(&json)
}

/// Ce que la personne a réglé dans la fenêtre, gardé d'une fois sur l'autre.
#[derive(Clone, Debug, PartialEq)]
pub struct Gouts {
    /// Largeur des colonnes.
    pub gauche: f32,
    pub droite: f32,
    /// Hauteur du bas de la fenêtre : 1 est la taille normale.
    pub bas: f32,
    pub sombre: bool,
    /// Le thème suit celui du PC.
    pub comme_le_pc: bool,
    /// Les prochains films sont verticaux.
    pub vertical: bool,
    /// Export en 720p.
    pub leger: bool,
    /// Dossier proposé pour les vidéos.
    pub videos: Option<PathBuf>,
    /// Moins de mouvements dans l'interface.
    pub calme: bool,
    pub aimant: bool,
}

impl Gouts {
    pub const NORMAUX: Self = Self {
        gauche: 270.0, droite: 272.0, bas: 1.0, sombre: true, comme_le_pc: false,
        vertical: false, leger: false, videos: None, calme: false, aimant: true,
    };

    pub fn lire() -> Self {
        let n = Self::NORMAUX;
        let texte = std::fs::read_to_string(donnees().join("gouts.json")).unwrap_or_default();
        let v: serde_json::Value = serde_json::from_str(&texte).unwrap_or_default();
        let f = |nom: &str, normal: f32, max: f32| v[nom].as_f64().map_or(normal, |x| (x as f32).clamp(0.5, max));
        let b = |nom: &str, normal: bool| v[nom].as_bool().unwrap_or(normal);
        Self {
            gauche: f("gauche", n.gauche, 2000.0),
            droite: f("droite", n.droite, 2000.0),
            bas: f("bas", n.bas, 3.0),
            sombre: b("sombre", n.sombre),
            comme_le_pc: b("comme_le_pc", n.comme_le_pc),
            vertical: b("vertical", n.vertical),
            leger: b("leger", n.leger),
            videos: v["videos"].as_str().map(PathBuf::from),
            calme: b("calme", n.calme),
            aimant: b("aimant", n.aimant),
        }
    }

    pub fn garder(&self) {
        let v = serde_json::json!({
            "gauche": self.gauche, "droite": self.droite, "bas": self.bas, "sombre": self.sombre, "comme_le_pc": self.comme_le_pc,
            "vertical": self.vertical, "leger": self.leger, "videos": self.videos.as_ref().map(|d| d.to_string_lossy()),
            "calme": self.calme, "aimant": self.aimant,
        });
        if let Err(e) = remplacer(&donnees().join("gouts.json"), v.to_string().as_bytes()) {
            noter(&format!("goûts non gardés : {e}"));
        }
    }
}

pub fn nom_libre() -> String {
    let pris = films();
    (1..).map(|i| format!("Film {i}")).find(|n| !pris.contains(n) && !partage::versions::nom_pris(n)).expect("il reste toujours un nombre")
}

/// Où ranger ce que Studio calcule d'un fichier. Un fichier modifié change de place ; un fichier
/// déplacé garde la sienne.
fn calcule(source: &Path, extension: &str) -> Option<PathBuf> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let m = std::fs::metadata(source).ok()?;
    let mut h = DefaultHasher::new();
    (source.file_name(), m.len(), m.modified().ok()).hash(&mut h);
    Some(donnees().join("copies").join(format!("{:016x}.{extension}", h.finish())))
}

pub fn copie(source: &Path) -> Option<PathBuf> {
    calcule(source, "mp4")
}

/// Note que ce fichier calculé vient de servir : le ménage le laisse 30 jours de plus.
fn toucher(f: &Path) {
    let _ = std::fs::File::options().write(true).open(f).and_then(|f| f.set_modified(SystemTime::now()));
}

/// Une copie légère et ses vignettes viennent de servir.
pub fn servir(copie: &Path) {
    toucher(copie);
    toucher(&copie.with_extension("vignettes"));
}

fn garder(f: &Path, octets: &[u8]) {
    if let Err(e) = remplacer(f, octets) {
        noter(&format!("calcul non gardé : {e}"));
    }
}

/// Les vignettes rangées à côté d'une copie légère, à la suite.
pub fn vignettes(copie: &Path) -> Option<Vec<Vec<u8>>> {
    let o = std::fs::read(copie.with_extension("vignettes")).ok()?;
    let entier = !o.is_empty() && o.len() % media::OCTETS_VIGNETTE == 0;
    entier.then(|| o.chunks_exact(media::OCTETS_VIGNETTE).map(<[u8]>::to_vec).collect())
}

pub fn garder_vignettes(copie: &Path, octets: &[u8]) {
    garder(&copie.with_extension("vignettes"), octets);
}

/// Durée, taille et image d'un film déjà calculées : trois nombres, puis les points.
pub fn miniature(nom: &str) -> Option<(Images, (u32, u32), Vec<u8>)> {
    let f = calcule(&chemin(nom), "mini")?;
    let o = std::fs::read(&f).ok()?;
    let (entete, rgba) = o.split_at_checked(12)?;
    let [duree, l, h] = [0, 4, 8].map(|i| u32::from_le_bytes(entete[i..i + 4].try_into().expect("quatre octets")));
    // Les petites images d'avant seraient floues dans les grandes tuiles : elles se refont.
    if l.max(h) < 400 || rgba.len() as u64 != u64::from(l) * u64::from(h) * 4 {
        return None;
    }
    toucher(&f);
    Some((duree, (l, h), rgba.to_vec()))
}

pub fn garder_miniature(nom: &str, duree: Images, (l, h): (u32, u32), rgba: &[u8]) {
    if let Some(f) = calcule(&chemin(nom), "mini") {
        let entete = [duree, l, h].into_iter().flat_map(u32::to_le_bytes);
        garder(&f, &entete.chain(rgba.iter().copied()).collect::<Vec<_>>());
    }
}

/// Efface ce que Studio a calculé et qui n'a pas servi depuis 30 jours.
pub fn menage() {
    let n = nettoyer(&donnees().join("copies"), SystemTime::now());
    if n > 0 {
        noter(&format!("ménage : {n} fichiers calculés effacés"));
    }
}

/// N'efface que des fichiers nommés par `calcule`, directement dans `dossier`.
fn nettoyer(dossier: &Path, maintenant: SystemTime) -> usize {
    const GARDE: Duration = Duration::from_secs(30 * 24 * 3600);
    let a_effacer = |e: &std::fs::DirEntry| {
        let f = e.path();
        let nom = f.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
        let calcule = nom.len() == 16 && nom.bytes().all(|o| o.is_ascii_hexdigit());
        let vieux = || {
            let date = e.metadata().and_then(|m| m.modified());
            date.is_ok_and(|d| maintenant.duration_since(d).is_ok_and(|age| age > GARDE))
        };
        // Un lien n'est pas un fichier : `file_type` ne le suit pas.
        calcule && e.file_type().is_ok_and(|t| t.is_file()) && match f.extension().and_then(|x| x.to_str()) {
            Some("mp4" | "vignettes" | "mini") => vieux(),
            // Écriture interrompue par un plantage.
            Some("partiel" | "nouveau") => true,
            _ => false,
        }
    };
    (std::fs::read_dir(dossier).into_iter().flatten().flatten()).filter(|e| a_effacer(e) && std::fs::remove_file(e.path()).is_ok()).count()
}

/// La version dont l'installation est commencée. Encore là au démarrage : elle a raté.
pub fn maj_en_cours() -> PathBuf {
    donnees().join("maj-en-cours.txt")
}

/// Ajoute une ligne au journal, et la garde au-delà d'un plantage.
pub fn noter(ligne: &str) {
    let secondes = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
    let f = std::fs::OpenOptions::new().create(true).append(true).open(donnees().join("journal.txt"));
    if let Ok(mut f) = f {
        let _ = writeln!(f, "{secondes} {ligne}");
    }
}

/// Démarre le journal : il garde aussi les plantages.
pub fn ouvrir_journal() {
    let journal = donnees().join("journal.txt");
    if std::fs::metadata(&journal).is_ok_and(|m| m.len() > 1_000_000) {
        let _ = std::fs::rename(&journal, donnees().join("journal-ancien.txt"));
    }
    noter(&format!("démarrage de Studio {}", env!("CARGO_PKG_VERSION")));
    let avant = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        noter(&format!("PLANTAGE : {p}"));
        avant(p);
    }));
}

/// Crée le fichier de diagnostic. Rien n'est envoyé.
pub fn diagnostic(performances: &str) -> std::io::Result<PathBuf> {
    let journal = std::fs::read_to_string(donnees().join("journal.txt")).unwrap_or_default();
    let lignes: Vec<_> = journal.lines().collect();
    let fin = lignes[lignes.len().saturating_sub(300)..].join("\n");
    let f = donnees().join("diagnostic-studio.txt");
    let texte = format!(
        "Studio {} sur {} {}\n\n== PC et lecture\n{performances}\n\n== Journal\n{fin}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    remplacer(&f, texte.as_bytes())?;
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_menage_n_efface_que_les_vieux_calculs() {
        let d = std::env::temp_dir().join(format!("studio-menage-{}", std::process::id()));
        std::fs::create_dir_all(d.join("0123456789abcdef.mp4")).unwrap();
        let maintenant = SystemTime::now();
        let poser = |nom: &str, jours: u64| {
            let f = std::fs::File::create(d.join(nom)).unwrap();
            f.set_modified(maintenant - Duration::from_secs(jours * 24 * 3600)).unwrap();
        };
        let vieux = ["00000000000000aa.mp4", "00000000000000aa.vignettes", "00000000000000ab.mini"];
        let gardes = ["00000000000000ac.mp4", "vacances.mp4", "Film 1.json", "00000000000000ad.json", "00000000000000ae.mov", "00000000000000aff.mp4"];
        vieux.iter().for_each(|n| poser(n, 31));
        gardes.iter().skip(1).for_each(|n| poser(n, 400));
        poser(gardes[0], 29);
        poser("00000000000000b0.partiel", 0);
        assert_eq!(nettoyer(&d, maintenant), 4);
        assert!(vieux.iter().all(|n| !d.join(n).exists()) && !d.join("00000000000000b0.partiel").exists());
        assert!(gardes.iter().all(|n| d.join(n).exists()) && d.join("0123456789abcdef.mp4").is_dir());
        // Servir rajeunit : le prochain ménage le laisse.
        servir(&d.join(gardes[0]));
        assert_eq!(nettoyer(&d, maintenant + Duration::from_secs(20 * 24 * 3600)), 0);
        std::fs::remove_dir_all(d).unwrap();
    }
}
