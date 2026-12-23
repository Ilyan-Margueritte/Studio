//! La liste des plugins publiés sur le site. Elle vient d'Internet : rien n'y est cru sur parole.

use crate::fichier::{EXTENSION, OCTETS_MAX, identifiant};
use serde::Deserialize;

/// La seule adresse d'où Studio télécharge des plugins.
const ADRESSE: &str = "https://ilyan-margueritte.github.io/Studio/plugins/";
/// La liste, à côté des plugins. Fabriquée à chaque publication du site.
pub const CATALOGUE: &str = "catalogue.json";

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Entree {
    pub id: String,
    pub nom: String,
    pub description: String,
}

/// L'adresse d'un fichier du catalogue.
pub fn adresse(fichier: &str) -> String {
    format!("{ADRESSE}{fichier}")
}

impl Entree {
    /// Le nom du fichier vient de l'identifiant vérifié, jamais d'un chemin écrit dans la liste.
    pub fn adresse(&self) -> String {
        adresse(&format!("{}.{EXTENSION}", self.id))
    }
}

pub fn lire_catalogue(octets: &[u8]) -> Result<Vec<Entree>, String> {
    let abime = || "Le catalogue reçu n'est pas lisible.".to_owned();
    if octets.len() as u64 > OCTETS_MAX {
        return Err(abime());
    }
    let mut v: Vec<Entree> = serde_json::from_slice(octets).map_err(|_| abime())?;
    v.retain(|e| identifiant(&e.id));
    v.truncate(100);
    for e in &mut v {
        e.nom = e.nom.chars().take(40).collect();
        e.description = e.description.chars().take(200).collect();
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_liste_ne_peut_pas_faire_telecharger_ailleurs() {
        let e = |id: &str| format!(r#"{{"id":"{id}","nom":"N","description":"D"}}"#);
        let v = lire_catalogue(format!("[{},{},{}]", e("voyage"), e("../secret"), e("https://ailleurs")).as_bytes()).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].adresse(), "https://ilyan-margueritte.github.io/Studio/plugins/voyage.studioplugin");
        assert!(lire_catalogue(b"<html>404</html>").is_err());
        assert!(lire_catalogue(&vec![b' '; OCTETS_MAX as usize + 1]).is_err());
    }
}
