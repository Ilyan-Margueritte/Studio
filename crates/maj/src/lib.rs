//! Mises à jour : cherche une nouvelle version, vérifie sa signature, puis remplace les fichiers.

use rune_sha::Sha256;
use rune_update::trust::verify_signature_strict;
use serde::Deserialize;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Seules les versions signées avec la clé privée correspondante sont acceptées.
const CLE: [u8; 32] = [
    238, 89, 25, 218, 65, 248, 222, 129, 112, 177, 10, 185, 65, 41, 252, 117, 21, 173, 60, 50, 191, 225, 255, 15, 208,
    250, 192, 244, 7, 78, 86, 216,
];
const VIEUX: &str = "vieux";
/// Fichier copié à côté de celui qu'il va remplacer.
const NEUF: &str = "neuf";

/// Contenu de `maj.json`, publié à côté du zip.
#[derive(Deserialize)]
struct Annonce {
    version: String,
    /// SHA-256 du zip, en hexadécimal.
    empreinte: String,
    signature: String,
    /// Nom du zip, au même endroit que `maj.json`.
    fichier: String,
}

impl Annonce {
    fn verifier(&self) -> Result<(), String> {
        let message = format!("studio-maj\n{}\n{}\n", self.version, self.empreinte);
        verify_signature_strict(&[CLE], message.as_bytes(), &self.signature).map_err(|e| e.to_string())?;
        if self.fichier.contains(['/', '\\', ':']) {
            return Err("nom de fichier refusé".into());
        }
        Ok(())
    }
}

/// Une version téléchargée et vérifiée, prête à être installée.
pub struct Prete {
    pub version: String,
    dossier: PathBuf,
}

/// Le numéro de la version signée plus récente que `actuelle`, sans rien télécharger d'autre : pour
/// les installations qu'on ne peut pas remplacer soi-même, comme le paquet `.deb`.
pub fn annoncee(adresse: &str, actuelle: &str, travail: &Path) -> Result<Option<String>, String> {
    Ok(lire_annonce(adresse, actuelle, travail)?.map(|a| a.version))
}

fn lire_annonce(adresse: &str, actuelle: &str, travail: &Path) -> Result<Option<Annonce>, String> {
    let dire = |e: io::Error| e.to_string();
    let _ = std::fs::remove_dir_all(travail);
    std::fs::create_dir_all(travail).map_err(dire)?;
    let annonce = travail.join("maj.json");
    telecharger(adresse, &annonce, 60)?;
    let a: Annonce = serde_json::from_slice(&std::fs::read(&annonce).map_err(dire)?).map_err(|e| e.to_string())?;
    a.verifier()?;
    Ok(plus_recente(&a.version, actuelle).then_some(a))
}

/// Cherche à `adresse` (l'adresse de `maj.json`) une version plus récente que `actuelle`, et la
/// prépare dans `travail`. Rend `None` si le programme est à jour. Peut durer plusieurs minutes.
pub fn chercher(adresse: &str, actuelle: &str, travail: &Path, programme: &Path) -> Result<Option<Prete>, String> {
    let dire = |e: io::Error| e.to_string();
    let Some(a) = lire_annonce(adresse, actuelle, travail)? else { return Ok(None) };
    let zip = travail.join("maj.zip");
    let (base, _) = adresse.rsplit_once('/').ok_or("adresse sans dossier")?;
    telecharger(&format!("{base}/{}", a.fichier), &zip, 3600)?;
    if empreinte(&zip).map_err(dire)? != a.empreinte {
        return Err("le fichier téléchargé est abîmé".into());
    }
    let nouveau = travail.join("nouveau");
    std::fs::create_dir(&nouveau).map_err(dire)?;
    // Le `tar` de Windows ouvre aussi les zips.
    lancer(systeme("tar").arg("-xf").arg(&zip).arg("-C").arg(&nouveau))?;
    let _ = std::fs::remove_file(zip);
    let dossier = nouveau.join("Studio");
    // Rien à remplacer pour les fichiers qui n'ont pas changé, comme ffmpeg.
    for f in fichiers(&dossier).map_err(dire)? {
        let actuel = programme.join(&f);
        if actuel.is_file() && empreinte(&actuel).map_err(dire)? == empreinte(&dossier.join(&f)).map_err(dire)? {
            std::fs::remove_file(dossier.join(&f)).map_err(dire)?;
        }
    }
    Ok(Some(Prete { version: a.version, dossier }))
}

/// Remplace les fichiers du programme. Sous Windows, un programme ouvert peut être renommé mais
/// pas effacé : l'ancien est mis de côté, et `nettoyer` l'efface au démarrage suivant.
/// Tout est d'abord copié à côté : l'échange lui-même ne fait que renommer, une coupure ne laisse
/// jamais de fichier à moitié écrit. Au moindre souci, tout revient comme avant.
pub fn installer(p: &Prete, programme: &Path) -> io::Result<()> {
    let mut liste = fichiers(&p.dossier)?;
    // Le programme en dernier : si l'échange s'arrête avant, l'ancien s'ouvre encore.
    liste.sort_by_key(|f| f.file_stem().is_some_and(|n| n == "studio"));
    let copies = liste.iter().try_for_each(|f| {
        let cible = programme.join(f);
        std::fs::create_dir_all(cible.parent().expect("dans le programme"))?;
        let neuf = a_cote(&cible, NEUF);
        std::fs::copy(p.dossier.join(f), &neuf)?;
        std::fs::File::options().write(true).open(neuf)?.sync_all()
    });
    let mut faits = vec![];
    let r = copies.and_then(|()| {
        for f in &liste {
            let cible = programme.join(f);
            let (vieux, neuf) = (a_cote(&cible, VIEUX), a_cote(&cible, NEUF));
            let existait = cible.exists();
            if existait {
                std::fs::rename(&cible, &vieux)?;
            }
            faits.push((cible.clone(), existait.then_some(vieux)));
            std::fs::rename(neuf, &cible)?;
        }
        Ok(())
    });
    if r.is_err() {
        for (cible, vieux) in faits.into_iter().rev() {
            let _ = std::fs::remove_file(&cible);
            if let Some(v) = vieux {
                let _ = std::fs::rename(v, cible);
            }
        }
        for f in &liste {
            let _ = std::fs::remove_file(a_cote(&programme.join(f), NEUF));
        }
    }
    r
}

/// Efface les anciennes versions laissées par `installer`, et les copies d'une installation coupée.
pub fn nettoyer(programme: &Path) {
    for f in fichiers(programme).unwrap_or_default() {
        if f.extension().is_some_and(|e| e == VIEUX || e == NEUF) {
            let _ = std::fs::remove_file(programme.join(f));
        }
    }
}

fn a_cote(f: &Path, extension: &str) -> PathBuf {
    let mut n = f.as_os_str().to_owned();
    n.push(".");
    n.push(extension);
    n.into()
}

/// Tous les fichiers d'un dossier, en chemins relatifs.
fn fichiers(dossier: &Path) -> io::Result<Vec<PathBuf>> {
    let (mut v, mut a_voir) = (vec![], vec![dossier.to_owned()]);
    while let Some(d) = a_voir.pop() {
        for e in std::fs::read_dir(d)? {
            let e = e?;
            if e.file_type()?.is_dir() {
                a_voir.push(e.path());
            } else {
                v.push(e.path().strip_prefix(dossier).expect("vient du dossier").to_owned());
            }
        }
    }
    Ok(v)
}

fn plus_recente(nouvelle: &str, actuelle: &str) -> bool {
    let nombres = |v: &str| v.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    matches!((nombres(nouvelle), nombres(actuelle)), (Some(n), Some(a)) if n > a)
}

fn empreinte(f: &Path) -> io::Result<String> {
    let (mut f, mut h, mut tampon) = (std::fs::File::open(f)?, Sha256::new(), vec![0; 1 << 16]);
    loop {
        let n = f.read(&mut tampon)?;
        if n == 0 {
            return Ok(h.finalize().iter().map(|o| format!("{o:02x}")).collect());
        }
        h.update(&tampon[..n]);
    }
}

fn telecharger(adresse: &str, sortie: &Path, secondes: u32) -> Result<(), String> {
    lancer(systeme("curl").args(["-sSfL", "--max-time", &secondes.to_string(), "-o"]).arg(sortie).arg(adresse))
}

/// Outil fourni avec Windows 10 et 11, pris dans le dossier du système et nulle part ailleurs.
fn systeme(nom: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let racine = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let mut c = Command::new(PathBuf::from(racine).join("System32").join(format!("{nom}.exe")));
        c.creation_flags(0x0800_0000);
        c
    }
    #[cfg(not(windows))]
    Command::new(nom)
}

fn lancer(c: &mut Command) -> Result<(), String> {
    let r = c.output().map_err(|e| e.to_string())?;
    if r.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&r.stderr).trim().to_owned()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seule_la_bonne_signature_passe() {
        let mut a = Annonce {
            version: "0.2.0".into(),
            empreinte: "abcd".into(),
            signature: "DS1mMSb+Dqaesc5Y+XOaJzx007tbXwzVU0C6Uv6BYd1QcSDK3PpbOroGrH4MzwltrtfLskJFrQjd18zd3RgsAA==".into(),
            fichier: "Studio-Windows.zip".into(),
        };
        a.verifier().unwrap();
        a.fichier = "../x.zip".into();
        assert!(a.verifier().is_err());
        a.fichier = "x.zip".into();
        a.version = "0.3.0".into();
        assert!(a.verifier().is_err());
    }

    #[cfg(unix)]
    #[test]
    fn une_version_est_annoncee_sans_rien_telecharger_d_autre() {
        let base = std::env::temp_dir().join(format!("studio-maj-annonce-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let signature = "DS1mMSb+Dqaesc5Y+XOaJzx007tbXwzVU0C6Uv6BYd1QcSDK3PpbOroGrH4MzwltrtfLskJFrQjd18zd3RgsAA==";
        let json = serde_json::json!({"version": "0.2.0", "empreinte": "abcd", "signature": signature, "fichier": "absent.zip"});
        std::fs::write(base.join("maj.json"), json.to_string()).unwrap();
        let (adresse, travail) = (format!("file://{}/maj.json", base.display()), base.join("travail"));
        assert_eq!(annoncee(&adresse, "0.1.0", &travail), Ok(Some("0.2.0".into())));
        assert_eq!(annoncee(&adresse, "0.2.0", &travail), Ok(None));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn versions() {
        assert!(plus_recente("0.10.0", "0.9.3"));
        assert!(!plus_recente("0.1.0", "0.1.0"));
        assert!(!plus_recente("0.0.9", "0.1.0"));
        assert!(!plus_recente("n'importe quoi", "0.1.0"));
    }

    #[test]
    fn installer_remplace_ou_ne_touche_a_rien() {
        let base = std::env::temp_dir().join(format!("studio-maj-{}", std::process::id()));
        let (prog, neuf) = (base.join("prog"), base.join("neuf"));
        std::fs::create_dir_all(prog.join("outils")).unwrap();
        std::fs::create_dir_all(neuf.join("outils")).unwrap();
        for (f, t) in [(prog.join("a"), "1"), (prog.join("outils/b"), "1"), (neuf.join("a"), "2"), (neuf.join("outils/b"), "2"), (neuf.join("c"), "2")] {
            std::fs::write(f, t).unwrap();
        }
        let p = Prete { version: "2".into(), dossier: neuf };
        let lire = |f: &str| std::fs::read_to_string(prog.join(f)).ok();

        // Un dossier à la place de `c.vieux` empêche de mettre `c` de côté : retour en arrière.
        std::fs::write(prog.join("c"), "1").unwrap();
        std::fs::create_dir_all(prog.join("c.vieux/plein")).unwrap();
        assert!(installer(&p, &prog).is_err());
        assert_eq!([lire("a"), lire("outils/b"), lire("c")], [Some("1".into()), Some("1".into()), Some("1".into())]);

        assert!(!prog.join("a.neuf").exists() && !prog.join("c.neuf").exists());
        std::fs::remove_dir_all(prog.join("c.vieux")).unwrap();
        installer(&p, &prog).unwrap();
        assert_eq!([lire("a"), lire("outils/b"), lire("c")], [Some("2".into()), Some("2".into()), Some("2".into())]);
        assert_eq!(lire("a.vieux"), Some("1".into()));
        nettoyer(&prog);
        assert_eq!(lire("outils/b.vieux"), None);
        std::fs::remove_dir_all(base).unwrap();
    }

    /// Le vrai cas : Studio remplace son propre programme pendant qu'il tourne.
    #[cfg(windows)]
    #[test]
    fn installer_remplace_un_programme_ouvert() {
        let base = std::env::temp_dir().join(format!("studio-maj-ouvert-{}", std::process::id()));
        let (prog, neuf) = (base.join("prog"), base.join("neuf"));
        std::fs::create_dir_all(&prog).unwrap();
        std::fs::create_dir_all(&neuf).unwrap();
        let systeme = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let exe = prog.join("studio.exe");
        std::fs::copy(systeme.join("ping.exe"), &exe).unwrap();
        std::fs::copy(systeme.join("where.exe"), neuf.join("studio.exe")).unwrap();
        let mut ouvert = Command::new(&exe).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(500));

        installer(&Prete { version: "2".into(), dossier: neuf.clone() }, &prog).unwrap();
        assert!(ouvert.try_wait().unwrap().is_none(), "le programme tourne encore");
        assert_eq!(empreinte(&exe).unwrap(), empreinte(&neuf.join("studio.exe")).unwrap());
        assert!(prog.join("studio.exe.vieux").exists());

        ouvert.kill().unwrap();
        ouvert.wait().unwrap();
        nettoyer(&prog);
        assert!(!prog.join("studio.exe.vieux").exists());
        std::fs::remove_dir_all(base).unwrap();
    }
}
