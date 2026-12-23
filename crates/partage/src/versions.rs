//! Les versions gardées d'un film, rangées à part : `versions/<film>/<moment> <nom>.json`.
//! Elles suivent le film quand il change de nom, part à la corbeille ou en revient.
//! Rien ici n'écrit jamais par-dessus un film ou une version.

use crate::{Verrou, chemin, donnees};
use projet::Projet;
use std::fs::File;
use std::io::{Error, ErrorKind, Result, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub fichier: PathBuf,
    /// Millisecondes depuis 1970.
    pub quand: u64,
    pub nom: String,
}

impl Version {
    pub fn lire(&self) -> std::result::Result<Projet, String> {
        lire(&self.fichier)
    }
}

fn lire(f: &Path) -> std::result::Result<Projet, String> {
    Projet::lire(&std::fs::read_to_string(f).map_err(|e| e.to_string())?)
}

fn dossier(film: &str) -> PathBuf {
    donnees().join("versions").join(film)
}

/// Les discussions de ce film avec l'IA. Rangées ici, elles le suivent partout.
pub fn discussions(film: &str) -> PathBuf {
    dossier(film).join("discussions.json")
}

pub fn garder_discussions(film: &str, octets: &[u8]) -> Result<()> {
    std::fs::create_dir_all(dossier(film))?;
    crate::remplacer(&discussions(film), octets)
}

/// Un film porte ce nom, ou des versions l'attendent encore.
pub fn nom_pris(film: &str) -> bool {
    chemin(film).exists() || dossier(film).exists()
}

/// Crée un fichier neuf. Échoue s'il existe déjà.
fn creer(f: &Path, octets: &[u8]) -> Result<()> {
    let mut e = File::create_new(f)?;
    let r = e.write_all(octets).and_then(|()| e.sync_all());
    drop(e);
    if r.is_err() {
        // Disque plein : ne pas laisser un morceau de film.
        let _ = std::fs::remove_file(f);
    }
    r
}

/// Garde une copie du film tel qu'il est.
pub fn garder(film: &str, nom: &str, projet: &Projet) -> Result<Version> {
    let d = dossier(film);
    std::fs::create_dir_all(&d)?;
    // Ces signes sont interdits dans un nom de fichier sous Windows.
    let nom: String = nom.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { ' ' } else { c }).take(60).collect();
    let nom = nom.trim();
    let mut quand = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64);
    loop {
        // Le « v » de la fin : sans lui, Windows perdrait un nom qui finit par un point.
        let fichier = d.join(format!("{quand} {nom} v.json"));
        match creer(&fichier, projet.ecrire().as_bytes()) {
            Ok(()) => return Ok(Version { fichier, quand, nom: nom.to_owned() }),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => quand += 1,
            Err(e) => return Err(e),
        }
    }
}

/// Les versions d'un film, la plus récente en premier.
pub fn liste(film: &str) -> Vec<Version> {
    let mut v: Vec<_> = (std::fs::read_dir(dossier(film)).into_iter().flatten().flatten())
        .filter_map(|e| {
            let fichier = e.path();
            let (quand, nom) = fichier.file_name()?.to_str()?.strip_suffix(" v.json")?.split_once(' ')?;
            Some(Version { quand: quand.parse().ok()?, nom: nom.to_owned(), fichier: fichier.clone() })
        })
        .collect();
    v.sort_by_key(|v| std::cmp::Reverse(v.quand));
    v
}

/// Crée un film à partir de celui-ci, sous un nom libre. Rend ce nom.
pub fn nouveau_film(film: &str, projet: &Projet) -> Result<String> {
    let base: String = film.split(" (copie").next().unwrap_or(film).chars().take(65).collect();
    for i in 1..1000 {
        let nom = if i == 1 { format!("{base} (copie)") } else { format!("{base} (copie {i})") };
        if nom_pris(&nom) {
            continue;
        }
        match creer(&chemin(&nom), projet.ecrire().as_bytes()) {
            Ok(()) => return Ok(nom),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(Error::other("trop de copies"))
}

/// Copie un film enregistré. Rend le nom de la copie.
pub fn dupliquer(film: &str) -> std::result::Result<String, String> {
    nouveau_film(film, &lire(&chemin(film))?).map_err(|e| e.to_string())
}

/// Déplace un film avec ses versions : les deux, ou aucun.
fn deplacer(film: (&Path, &Path), versions: (&Path, &Path)) -> Result<()> {
    if film.1.exists() || versions.1.exists() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    let en_a = versions.0.is_dir();
    if en_a {
        std::fs::rename(versions.0, versions.1)?;
    }
    std::fs::rename(film.0, film.1).inspect_err(|_| {
        if en_a {
            let _ = std::fs::rename(versions.1, versions.0);
        }
    })
}

/// Change le nom d'un film. Jamais par-dessus un autre.
pub fn renommer(avant: &str, apres: &str) -> Result<()> {
    deplacer((&chemin(avant), &chemin(apres)), (&dossier(avant), &dossier(apres)))
}

/// Met un film et ses versions dans la corbeille de Studio. Rend le chemin où le film attend.
// shortcut: la corbeille n'est jamais vidée ; un film pèse quelques Ko, un ménage n'est pas encore utile.
pub fn jeter(film: &str) -> std::result::Result<PathBuf, String> {
    let f = chemin(film);
    let Some(_verrou) = Verrou::prendre(&f).map_err(|e| e.to_string())? else {
        return Err("Ce film est ouvert dans un autre programme.".into());
    };
    let quand = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis());
    let jete = (quand..).map(|q| donnees().join("corbeille").join(format!("{film} {q}.json"))).find(|f| !f.exists()).expect("il reste toujours un nombre");
    deplacer((&f, &jete), (&dossier(film), &jete.with_extension("versions"))).map_err(|e| e.to_string())?;
    Ok(jete)
}

/// Remet un film jeté et ses versions, sauf si son nom a été repris entre-temps.
pub fn reprendre(jete: &Path, film: &str) -> std::result::Result<(), String> {
    if nom_pris(film) {
        return Err("Un autre film porte maintenant ce nom.".into());
    }
    deplacer((jete, &chemin(film)), (&jete.with_extension("versions"), &dossier(film))).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::{Action, Format, Forme};

    fn film(calques: usize) -> Projet {
        let mut p = Projet::nouveau(Format::Paysage);
        for _ in 0..calques {
            p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None }).unwrap();
        }
        p
    }

    /// Un seul essai : le dossier des données est choisi une fois pour tout le programme.
    #[test]
    fn aucun_film_ni_aucune_version_ne_se_perd() {
        let d = std::env::temp_dir().join(format!("studio-versions-{}", std::process::id()));
        // SAFETY: seul cet essai lit `donnees` dans ce programme.
        unsafe { std::env::set_var("STUDIO_DONNEES", &d) };
        let ouvrir = |n: &str| lire(&chemin(n)).unwrap();
        crate::remplacer(&chemin("Été 1.5"), film(1).ecrire().as_bytes()).unwrap();

        // Deux versions au même instant, avec un nom que Windows refuserait.
        assert!(liste("Été 1.5").is_empty());
        let a = garder("Été 1.5", " avant : la fin ?. ", &film(1)).unwrap();
        let b = garder("Été 1.5", "", &film(2)).unwrap();
        assert_eq!((a.nom.as_str(), b.nom.as_str()), ("avant   la fin  .", ""));
        assert!(b.quand > a.quand || a.fichier != b.fichier);
        let v = liste("Été 1.5");
        assert_eq!(v.len(), 2);
        assert!(v.contains(&a) && v.contains(&b) && v[0].quand >= v[1].quand);
        assert_eq!((a.lire().unwrap(), b.lire().unwrap()), (film(1), film(2)));

        // Une copie ne remplace jamais rien, même quand les noms se ressemblent.
        assert_eq!(dupliquer("Été 1.5").unwrap(), "Été 1.5 (copie)");
        crate::remplacer(&chemin("Été 1.5 (copie)"), film(3).ecrire().as_bytes()).unwrap();
        assert_eq!(dupliquer("Été 1.5 (copie)").unwrap(), "Été 1.5 (copie 2)");
        assert_eq!((ouvrir("Été 1.5 (copie)"), ouvrir("Été 1.5 (copie 2)")), (film(3), film(3)));
        assert!(dupliquer("inconnu").is_err());

        // Les versions suivent le nom, sauf vers un nom déjà pris : alors rien ne bouge.
        assert!(renommer("Été 1.5", "Été 1.5 (copie)").is_err());
        assert_eq!((liste("Été 1.5").len(), ouvrir("Été 1.5 (copie)")), (2, film(3)));
        garder_discussions("Été 1.5", b"[]").unwrap();
        renommer("Été 1.5", "Mer").unwrap();
        assert!(discussions("Mer").exists() && !discussions("Été 1.5").exists());
        assert!(!nom_pris("Été 1.5") && liste("Mer").len() == 2 && ouvrir("Mer") == film(1));
        assert!(renommer("inconnu", "autre").is_err() && !nom_pris("autre"));

        // Corbeille, puis retour. Le nom repris entre-temps garde son film et ses versions.
        let jete = jeter("Mer").unwrap();
        assert!(!nom_pris("Mer") && liste("Mer").is_empty());
        crate::remplacer(&chemin("Mer"), film(4).ecrire().as_bytes()).unwrap();
        garder("Mer", "autre", &film(4)).unwrap();
        assert!(reprendre(&jete, "Mer").is_err());
        assert_eq!((liste("Mer").len(), ouvrir("Mer")), (1, film(4)));
        let autre = jeter("Mer").unwrap();
        reprendre(&jete, "Mer").unwrap();
        assert_eq!((liste("Mer").len(), ouvrir("Mer")), (2, film(1)));
        assert_eq!(lire(&autre).unwrap(), film(4), "l'autre attend toujours dans la corbeille");

        // Le film ne part pas : ses versions reviennent à leur place.
        std::fs::remove_file(chemin("Mer")).unwrap();
        assert!(renommer("Mer", "Lac").is_err());
        assert_eq!((liste("Mer").len(), nom_pris("Lac")), (2, false));
        std::fs::remove_dir_all(d).unwrap();
    }
}
