//! Retrouver des fichiers déplacés.

use crate::importer;
use media::Erreur;
use projet::{Action, Id, Media, Projet};
use std::path::Path;

fn action(m: &Media, f: &Path) -> Result<Action, Erreur> {
    let Action::Importer { chemin, genre, duree, a_du_son, proportion, .. } = importer(f)? else { unreachable!("importer rend toujours Importer") };
    Ok(Action::RetrouverMedia { id: m.id, chemin, genre, duree, a_du_son, proportion })
}

/// Les actions qui remplacent le fichier `id` par `choisi`, puis les autres fichiers manquants qui
/// sont dans le même dossier. Un voisin de même nom mais de durée différente est laissé de côté.
pub fn retrouver(projet: &Projet, id: Id, choisi: &Path) -> Result<Vec<Action>, String> {
    let m = projet.media(id).ok_or("Ce fichier n'est plus dans le film.")?;
    let mut essai = projet.clone();
    let premiere = action(m, choisi).map_err(|e| e.to_string())?;
    essai.appliquer(premiere.clone()).map_err(|e| e.to_string())?;
    let mut actions = vec![premiere];
    let dossier = choisi.parent().unwrap_or(Path::new(""));
    for m in projet.medias.iter().filter(|m| m.id != id && !m.chemin.is_file()) {
        let Some(voisin) = m.chemin.file_name().map(|n| dossier.join(n)).filter(|v| v.is_file()) else { continue };
        let Ok(a) = action(m, &voisin) else { continue };
        let pareil = matches!(&a, Action::RetrouverMedia { duree, .. } if duree.abs_diff(m.duree) <= 1);
        if pareil && essai.appliquer(a.clone()).is_ok() {
            actions.push(a);
        }
    }
    Ok(actions)
}
