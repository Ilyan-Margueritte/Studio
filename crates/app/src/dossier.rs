//! Fichiers de Studio : films enregistrés, copies légères, journal, diagnostic.

pub use partage::versions::{jeter, reprendre};
pub use partage::{chemin, donnees, films};
use partage::remplacer;
use projet::Projet;
use std::io::Write;
use std::path::{Path, PathBuf};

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

/// Où ranger la copie légère d'un fichier. Un fichier modifié change de copie.
// shortcut: les copies ne sont jamais effacées, prévoir un ménage quand le dossier grossira.
pub fn copie(source: &Path) -> Option<PathBuf> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let m = std::fs::metadata(source).ok()?;
    let mut h = DefaultHasher::new();
    (source, m.len(), m.modified().ok()).hash(&mut h);
    Some(donnees().join("copies").join(format!("{:016x}.mp4", h.finish())))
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
