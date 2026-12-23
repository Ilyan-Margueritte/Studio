//! Les sons du recueil SFX Kit de Wyzowl (CC0). La liste est dans le programme : chercher n'envoie rien.
//! Un son se télécharge quand on l'écoute, qu'on l'ajoute, ou d'avance quand sa catégorie est à l'écran,
//! puis il reste sur le PC.

use crate::atelier::{FREQUENCE, IMAGES_MIN, PAR_IMAGE};
use projet::Images;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Version figée du recueil, chez l'un puis chez l'autre. L'empreinte est vérifiée dans les deux cas.
const HOTES: [&str; 2] = [
    "https://huggingface.co/datasets/wyzowl/sfx-kit/resolve/74e7a19b22f9f99f1d44a7b42f3b843aa18b24ab/sounds",
    "https://raw.githubusercontent.com/wyzowl/sfx-kit/92780e7ab0cdfb557497a988089c47f46e8c7412/sounds",
];

pub struct Son {
    pub usage: &'static str,
    /// Dossier et nom dans le recueil, sans extension. Sert aussi d'identifiant.
    pub chemin: &'static str,
    pub nom: &'static str,
    mots: &'static str,
    ms: u32,
    octets: u64,
    sha256: &'static str,
    /// Quarante barres, de 0 à f.
    forme: &'static str,
}

impl Son {
    pub fn forme(&self) -> impl Iterator<Item = f32> {
        self.forme.chars().map(|c| c.to_digit(16).unwrap_or(0) as f32 / 15.0)
    }

    /// Durée une fois rangé, en images : le fichier est complété par du silence.
    pub fn images(&self) -> Images {
        ((self.ms as usize * FREQUENCE / 1000).div_ceil(PAR_IMAGE) + 1).max(IMAGES_MIN) as Images
    }
}

fn lire(ligne: &'static str) -> Option<Son> {
    let mut c = ligne.split('\t');
    let mut suivant = || c.next();
    Some(Son {
        usage: suivant()?,
        chemin: suivant()?,
        nom: suivant()?,
        mots: suivant()?,
        ms: suivant()?.parse().ok()?,
        octets: suivant()?.parse().ok()?,
        sha256: suivant()?,
        forme: suivant()?,
    })
}

pub fn catalogue() -> &'static [Son] {
    static SONS: OnceLock<Vec<Son>> = OnceLock::new();
    SONS.get_or_init(|| include_str!("catalogue.tsv").lines().filter_map(lire).collect())
}

/// Les catégories, dans l'ordre de la liste.
pub fn usages() -> Vec<&'static str> {
    let mut v: Vec<_> = catalogue().iter().map(|s| s.usage).collect();
    v.dedup();
    v
}

/// Minuscules sans accents : « Écran » et « ecran » se valent.
fn simple(t: &str) -> String {
    t.to_lowercase().chars().map(|c| match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        '’' | '\'' | ',' | '-' => ' ',
        c => c,
    }).collect()
}

/// Les sons qui ont tous les mots cherchés. Ceux dont le nom répond passent devant.
pub fn chercher(texte: &str, usage: Option<&str>) -> Vec<&'static Son> {
    let cherche = simple(texte);
    // Au pluriel ou au singulier : « applaudissement » et « pops » se trouvent aussi.
    let mots: Vec<_> = cherche.split_whitespace().map(|m| if m.len() > 3 { m.trim_end_matches('s') } else { m }).collect();
    let a = |dans: &str| {
        let dans = simple(dans);
        mots.iter().all(|m| dans.split_whitespace().any(|d| d.starts_with(m)))
    };
    let mut v: Vec<_> = catalogue().iter()
        .filter(|s| usage.is_none_or(|u| u == s.usage))
        .filter_map(|s| if a(s.nom) { Some((0, s)) } else { a(&format!("{} {} {}", s.nom, s.mots, s.usage)).then_some((1, s)) })
        .collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// Le fichier du son, téléchargé et vérifié la première fois. À ne lancer que pour la liste que la
/// personne a ouverte.
pub fn obtenir(s: &Son, dossier: &Path, stop: &AtomicBool) -> Result<PathBuf, String> {
    // À part : un bruitage du moteur peut porter le même nom.
    let dossier = &dossier.join("en-ligne");
    // Le nom vient de notre liste, jamais du serveur.
    let f = dossier.join(format!("{}.wav", s.nom));
    if f.is_file() {
        return Ok(f);
    }
    std::fs::create_dir_all(dossier).map_err(|e| format!("Le dossier des sons n'a pas pu être créé. ({e})"))?;
    // À soi : écouter et ajouter le même son en même temps ne se gêne pas.
    static NUMERO: AtomicU32 = AtomicU32::new(0);
    let a_soi = format!("{}-{}", std::process::id(), NUMERO.fetch_add(1, Ordering::Relaxed));
    let (recu, complet) = (dossier.join(format!("{a_soi}.partiel")), dossier.join(format!("{a_soi}.nouveau")));
    let r = telecharger(s, &HOTES, &recu, stop).and_then(|()| completer(s, &recu, &complet, stop)).and_then(|()| {
        // Sous Windows, un fichier qu'on écoute ne se remplace pas : s'il est déjà là, tout va bien.
        std::fs::rename(&complet, &f).or_else(|e| if f.is_file() { Ok(()) } else { Err(format!("Le son n'a pas pu être rangé. ({e})")) })
    });
    let _ = std::fs::remove_file(recu);
    let _ = std::fs::remove_file(complet);
    r.map(|()| f)
}

/// Essaie chaque adresse, jusqu'à avoir exactement le fichier attendu.
fn telecharger(s: &Son, hotes: &[&str], recu: &Path, stop: &AtomicBool) -> Result<(), String> {
    let mut soucis = vec![];
    for h in hotes {
        let mut c = parole::curl();
        c.args(["-sSfL", "--proto-redir", "=https", "--connect-timeout", "10", "--max-time", "120", "-A", "Studio"]);
        c.args(["--max-filesize", &s.octets.to_string(), "-o"]).arg(recu).arg(format!("{h}/{}.wav", s.chemin));
        match parole::lancer(c, None, stop) {
            Err(e) if stop.load(Ordering::Relaxed) => return Err(e),
            Err(e) => soucis.push(e),
            Ok(_) if std::fs::metadata(recu).is_ok_and(|m| m.len() == s.octets) && parole::empreinte(recu).is_ok_and(|e| e == s.sha256) => return Ok(()),
            Ok(_) => soucis.push("le fichier reçu n'est pas le bon".into()),
        }
    }
    let _ = std::fs::remove_file(recu);
    Err(format!("Ce son n'a pas pu être téléchargé. Vérifiez votre connexion à internet : sans elle, les sons de « Bruitages » marchent toujours. ({})", soucis.join(" ; ")))
}

/// Un son de quelques millièmes de seconde ne se pose pas dans un film : il est complété par du silence.
fn completer(s: &Son, recu: &Path, complet: &Path, stop: &AtomicBool) -> Result<(), String> {
    let i = media::sonder(recu).map_err(|e| e.to_string())?;
    if !i.son || i.video {
        return Err("Le fichier reçu n'est pas un son.".into());
    }
    let n = s.images() as usize * PAR_IMAGE;
    let mut c = media::commande("ffmpeg").map_err(|e| e.to_string())?;
    c.args(["-v", "error", "-y", "-i"]).arg(recu).args(["-af", &format!("aresample={FREQUENCE},apad=whole_len={n},atrim=end_sample={n}")]);
    c.args(["-c:a", "pcm_s16le", "-f", "wav"]).arg(complet);
    parole::lancer(c, None, stop).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn la_liste_est_entiere_et_sans_piege() {
        let v = catalogue();
        assert_eq!(v.len(), 320);
        let noms: std::collections::HashSet<_> = v.iter().map(|s| s.nom.to_lowercase()).collect();
        assert_eq!(noms.len(), v.len(), "deux fichiers se remplaceraient");
        for s in v {
            assert!(s.chemin.bytes().all(|o| o.is_ascii_lowercase() || o.is_ascii_digit() || b"-/".contains(&o)), "{}", s.chemin);
            assert!(!s.nom.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) && !s.nom.ends_with('.'), "{}", s.nom);
            assert!(s.sha256.len() == 64 && s.forme().count() == 40 && s.octets < 2_000_000, "{}", s.nom);
            assert!(s.images() >= projet::DUREE_MIN && s.images() < 160, "{}", s.nom);
        }
        assert_eq!(usages().len(), 10);
    }

    #[test]
    fn chercher_ignore_accents_majuscules_et_pluriels() {
        let noms = |t: &str| chercher(t, None).iter().map(|s| s.nom).collect::<Vec<_>>();
        assert_eq!(noms("").len(), 320);
        assert_eq!(noms("ECLAT")[0], "Éclat");
        assert!(noms("applaudissement").iter().all(|n| n.starts_with("Applaudissements")) && noms("applaudissement").len() == 2);
        assert!(noms("whoosh").len() >= 9 && noms("souffle doux").len() >= 3, "le mot anglais marche aussi");
        assert!(noms("zzz").is_empty());
        assert!(chercher("", Some("Impacts")).iter().all(|s| s.usage == "Impacts"));
    }

    /// Répond une fois à chaque demande, et rend ce qui a été demandé.
    fn serveur(reponses: Vec<(&'static str, &'static [u8])>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let s = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = format!("http://{}/sons", s.local_addr().unwrap());
        let fil = std::thread::spawn(move || reponses.into_iter().map(|(etat, corps)| {
            let (mut c, _) = s.accept().unwrap();
            let (mut tout, mut t) = (vec![], [0; 1024]);
            while !tout.ends_with(b"\r\n\r\n") {
                let n = c.read(&mut t).unwrap();
                assert!(n > 0);
                tout.extend_from_slice(&t[..n]);
            }
            write!(c, "HTTP/1.1 {etat}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corps.len()).unwrap();
            let _ = c.write_all(corps);
            String::from_utf8_lossy(&tout).into_owned()
        }).collect());
        (adresse, fil)
    }

    #[test]
    fn seul_le_bon_fichier_est_garde() {
        // Empreinte de « abc ».
        let son = Son { usage: "", chemin: "a/b", nom: "B", mots: "", ms: 10, octets: 3, sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", forme: "" };
        let recu = std::env::temp_dir().join(format!("studio-en-ligne-{}.partiel", std::process::id()));
        let non = AtomicBool::new(false);

        let (hote, fil) = serveur(vec![("200 OK", b"abc")]);
        telecharger(&son, &[&hote], &recu, &non).unwrap();
        assert_eq!(std::fs::read(&recu).unwrap(), b"abc");
        let demande = fil.join().unwrap().remove(0);
        assert!(demande.starts_with("GET /sons/a/b.wav ") && demande.contains("User-Agent: Studio\r\n"), "{demande}");

        // Absent, trop gros ou changé : refusé, et rien ne traîne.
        for reponse in [("404 Not Found", &b"non"[..]), ("200 OK", b"abcd"), ("200 OK", b"abd")] {
            let (hote, fil) = serveur(vec![reponse]);
            assert!(telecharger(&son, &[&hote], &recu, &non).is_err(), "{reponse:?}");
            assert!(!recu.exists());
            fil.join().unwrap();
        }

        // Le premier en panne, l'autre prend la suite.
        let (hote, fil) = serveur(vec![("200 OK", b"abc")]);
        telecharger(&son, &["http://127.0.0.1:1", &hote], &recu, &non).unwrap();
        fil.join().unwrap();
        std::fs::remove_file(&recu).unwrap();

        // Sans internet : une phrase qui dit quoi faire.
        let e = telecharger(&son, &["http://127.0.0.1:1"], &recu, &non).unwrap_err();
        assert!(e.contains("connexion à internet") && !recu.exists(), "{e}");
    }
}
