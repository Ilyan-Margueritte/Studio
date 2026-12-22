//! Fichiers de Studio : films enregistrés, copies légères, journal, diagnostic.

use projet::Projet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Dossier des données. `STUDIO_DONNEES` le remplace pendant les essais.
pub fn donnees() -> &'static Path {
    static D: OnceLock<PathBuf> = OnceLock::new();
    D.get_or_init(|| {
        let var = |n| std::env::var_os(n).map(PathBuf::from);
        let d = var("STUDIO_DONNEES")
            .or_else(|| var("LOCALAPPDATA").map(|d| d.join("Studio")))
            .or_else(|| var("HOME").map(|d| d.join(".local/share/Studio")))
            .unwrap_or_else(|| std::env::temp_dir().join("Studio"));
        for sous in ["films", "copies"] {
            let _ = std::fs::create_dir_all(d.join(sous));
        }
        d
    })
}

/// Dossier du programme.
pub fn programme() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_owned())
}

fn chemin(nom: &str) -> PathBuf {
    donnees().join("films").join(format!("{nom}.json"))
}

/// Écrit à côté puis remplace : une coupure de courant laisse toujours une version entière.
pub fn enregistrer(nom: &str, projet: &Projet) -> std::io::Result<()> {
    remplacer(&chemin(nom), projet.ecrire().as_bytes())
}

fn remplacer(f: &Path, octets: &[u8]) -> std::io::Result<()> {
    let a_cote = f.with_extension("nouveau");
    let mut e = std::fs::File::create(&a_cote)?;
    e.write_all(octets)?;
    e.sync_all()?;
    drop(e);
    std::fs::rename(a_cote, f)
}

pub fn ouvrir(nom: &str) -> Result<Projet, String> {
    let json = std::fs::read_to_string(chemin(nom)).map_err(|e| e.to_string())?;
    Projet::lire(&json)
}

/// Noms des films, le dernier modifié en premier.
pub fn films() -> Vec<String> {
    let mut v: Vec<_> = (std::fs::read_dir(donnees().join("films")).into_iter().flatten().flatten())
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path().file_stem()?.to_str()?.to_owned())))
        .collect();
    v.sort();
    v.into_iter().rev().map(|(_, n)| n).collect()
}

pub fn nom_libre() -> String {
    let pris = films();
    (1..).map(|i| format!("Film {i}")).find(|n| !pris.contains(n)).expect("il reste toujours un nombre")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remplacer_garde_un_fichier_entier() {
        let f = std::env::temp_dir().join(format!("studio-essai-{}.json", std::process::id()));
        remplacer(&f, b"un").unwrap();
        remplacer(&f, b"deux").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"deux");
        assert!(!f.with_extension("nouveau").exists());
        std::fs::remove_file(f).unwrap();
    }
}
