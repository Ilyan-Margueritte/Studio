//! Les films sur le disque, et le travail à plusieurs programmes sur le même film.
//! Un seul écrit à la fois : celui qui tient le verrou. Les autres lui déposent des demandes.

use projet::{Action, Historique, Id, Projet};
use serde::{Deserialize, Serialize};
use std::fs::{File, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Dossier des données. `STUDIO_DONNEES` le remplace pendant les essais.
pub fn donnees() -> &'static Path {
    static D: OnceLock<PathBuf> = OnceLock::new();
    D.get_or_init(|| {
        let var = |n| std::env::var_os(n).map(PathBuf::from);
        let d = var("STUDIO_DONNEES")
            .or_else(|| var("LOCALAPPDATA").map(|d| d.join("Studio")))
            .or_else(|| var("HOME").map(|d| d.join(".local/share/Studio")))
            .unwrap_or_else(|| std::env::temp_dir().join("Studio"));
        for sous in ["films", "copies", "corbeille"] {
            let _ = std::fs::create_dir_all(d.join(sous));
        }
        d
    })
}

pub fn chemin(nom: &str) -> PathBuf {
    donnees().join("films").join(format!("{nom}.json"))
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

/// Met un film dans la corbeille de Studio. Rend le chemin où il attend.
// shortcut: la corbeille n'est jamais vidée ; un film pèse quelques Ko, un ménage n'est pas encore utile.
pub fn jeter(nom: &str) -> Result<PathBuf, String> {
    let film = chemin(nom);
    let Some(_verrou) = Verrou::prendre(&film).map_err(|e| e.to_string())? else {
        return Err("Ce film est ouvert dans un autre programme.".into());
    };
    let quand = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis());
    let jete = donnees().join("corbeille").join(format!("{nom} {quand}.json"));
    std::fs::rename(&film, &jete).map_err(|e| e.to_string())?;
    Ok(jete)
}

/// Remet un film jeté, sauf si son nom a été repris entre-temps.
pub fn reprendre(jete: &Path, nom: &str) -> Result<(), String> {
    if chemin(nom).exists() {
        return Err("Un autre film porte maintenant ce nom.".into());
    }
    std::fs::rename(jete, chemin(nom)).map_err(|e| e.to_string())
}

/// Écrit à côté puis remplace : une coupure de courant laisse toujours une version entière.
pub fn remplacer(f: &Path, octets: &[u8]) -> std::io::Result<()> {
    let a_cote = f.with_extension("nouveau");
    let mut e = File::create(&a_cote)?;
    e.write_all(octets)?;
    e.sync_all()?;
    drop(e);
    std::fs::rename(a_cote, f)
}

/// Le droit d'écrire un film. Rendu quand il est détruit, même après un plantage.
pub struct Verrou(#[allow(dead_code)] File);

impl Verrou {
    /// `None` : un autre programme tient ce film.
    // Lecture et écriture : Windows refuse de verrouiller un fichier ouvert seulement en ajout.
    // Un fichier à part : sous Windows, verrouiller le film empêcherait de le lire et de le remplacer.
    pub fn prendre(film: &Path) -> std::io::Result<Option<Self>> {
        let f = File::options().read(true).write(true).create(true).truncate(false).open(film.with_extension("verrou"))?;
        match f.try_lock() {
            Ok(()) => Ok(Some(Self(f))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Reponse {
    /// Identifiant créé par chaque action, dans l'ordre.
    Faites(Vec<Option<Id>>),
    Refus(String),
}

/// Des actions demandées par un autre programme sur le film ouvert.
pub struct Demande {
    pub film: PathBuf,
    pub actions: Vec<Action>,
    reponse: PathBuf,
}

impl Demande {
    pub fn repondre(self, r: Result<Vec<Option<Id>>, String>) {
        ecrire_reponse(&self.reponse, r);
    }
}

fn ecrire_reponse(f: &Path, r: Result<Vec<Option<Id>>, String>) {
    let r = r.map_or_else(Reponse::Refus, Reponse::Faites);
    // Sans réponse, l'autre programme dira lui-même qu'il n'en a pas eu.
    let _ = remplacer(f, serde_json::to_string(&r).expect("toujours possible").as_bytes());
}

fn boite(film: &Path) -> PathBuf {
    film.with_extension("demandes")
}

/// Prend les demandes en attente, de la plus ancienne à la plus récente.
/// À n'appeler que par celui qui tient le verrou.
pub fn relever(film: &Path) -> Vec<Demande> {
    let mut v: Vec<_> = (std::fs::read_dir(boite(film)).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|f| f.extension().is_some_and(|x| x == "demande"))
        .collect();
    v.sort();
    v.into_iter()
        .filter_map(|f| {
            let texte = std::fs::read_to_string(&f).ok()?;
            // Effacer, c'est prendre : si l'autre l'a retirée avant, elle n'est plus à faire.
            std::fs::remove_file(&f).ok()?;
            let reponse = f.with_extension("reponse");
            match serde_json::from_str(&texte) {
                Ok(actions) => Some(Demande { film: film.to_owned(), actions, reponse }),
                Err(e) => {
                    ecrire_reponse(&reponse, Err(format!("demande illisible : {e}")));
                    None
                }
            }
        })
        .collect()
}

/// Fait toutes les actions sur un film, ou aucune. Rend l'identifiant créé par chacune.
pub fn agir(film: &Path, actions: Vec<Action>, patience: Duration) -> Result<Vec<Option<Id>>, String> {
    let panne = |e: std::io::Error| e.to_string();
    if let Some(_verrou) = Verrou::prendre(film).map_err(panne)? {
        let mut h = Historique::nouveau(Projet::lire(&std::fs::read_to_string(film).map_err(panne)?)?);
        let ids = h.lot(actions).map_err(|e| e.to_string())?;
        remplacer(film, h.projet().ecrire().as_bytes()).map_err(panne)?;
        return Ok(ids);
    }
    let dossier = boite(film);
    std::fs::create_dir_all(&dossier).map_err(panne)?;
    let quand = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos());
    let demande = dossier.join(format!("{quand:024}-{}.demande", std::process::id()));
    remplacer(&demande, serde_json::to_string(&actions).map_err(|e| e.to_string())?.as_bytes()).map_err(panne)?;
    let reponse = demande.with_extension("reponse");
    let mut fin = Instant::now() + patience;
    let mut prise = false;
    loop {
        match std::fs::read_to_string(&reponse) {
            Ok(r) => {
                let _ = std::fs::remove_file(&reponse);
                return match serde_json::from_str(&r).map_err(|e| e.to_string())? {
                    Reponse::Faites(ids) => Ok(ids),
                    Reponse::Refus(m) => Err(m),
                };
            }
            Err(e) if e.kind() != ErrorKind::NotFound && cfg!(not(windows)) => return Err(e.to_string()),
            Err(_) => {}
        }
        if Instant::now() > fin {
            if prise {
                return Err("Studio a pris la demande mais n'a pas répondu. Regardez le film avant de recommencer.".into());
            }
            if std::fs::remove_file(&demande).is_ok() {
                return Err("Studio tient ce film mais ne répond pas. Rien n'a été changé.".into());
            }
            // Studio vient de la prendre : la réponse arrive.
            (prise, fin) = (true, Instant::now() + patience);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::{Format, Forme};

    fn film(nom: &str) -> (PathBuf, PathBuf) {
        let d = std::env::temp_dir().join(format!("studio-partage-{nom}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("Été 1.json");
        remplacer(&f, Projet::nouveau(Format::Paysage).ecrire().as_bytes()).unwrap();
        (d, f)
    }
    fn rond() -> Action {
        Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None }
    }
    fn calques(f: &Path) -> usize {
        Projet::lire(&std::fs::read_to_string(f).unwrap()).unwrap().calques.len()
    }

    #[test]
    fn film_libre_tout_ou_rien() {
        let (d, f) = film("libre");
        assert_eq!(agir(&f, vec![rond(), rond()], Duration::ZERO).unwrap(), [Some(1), Some(3)]);
        assert!(agir(&f, vec![rond(), Action::Supprimer { id: 99 }], Duration::ZERO).is_err());
        assert_eq!(calques(&f), 2);
        assert!(!d.join("Été 1.nouveau").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn film_ouvert_ailleurs_la_demande_passe_par_lui_ou_ne_change_rien() {
        let (d, f) = film("ouvert");
        let verrou = Verrou::prendre(&f).unwrap().expect("libre");
        assert!(Verrou::prendre(&f).unwrap().is_none());
        let e = agir(&f, vec![rond()], Duration::from_millis(100)).unwrap_err();
        assert!(e.contains("Rien n'a été changé"), "{e}");
        assert!(relever(&f).is_empty(), "la demande abandonnée est retirée");

        let autre = std::thread::spawn({
            let f = f.clone();
            move || agir(&f, vec![rond()], Duration::from_secs(20))
        });
        let demande = loop {
            if let Some(d) = relever(&f).pop() {
                break d;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!((demande.actions.as_slice(), &demande.film), ([rond()].as_slice(), &f));
        demande.repondre(Ok(vec![Some(7)]));
        assert_eq!(autre.join().unwrap().unwrap(), [Some(7)]);
        assert_eq!(calques(&f), 0, "seul celui qui tient le film l'écrit");
        drop(verrou);
        agir(&f, vec![rond()], Duration::ZERO).unwrap();
        assert_eq!(calques(&f), 1);
        std::fs::remove_dir_all(d).unwrap();
    }
}
