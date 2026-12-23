//! Les plugins installés : leurs fichiers, et ce que la personne a décidé pour chacun.

use crate::fichier::{EXTENSION, OCTETS_MAX, Plugin, ThemePlugin, identifiant};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Au-delà, démarrer deviendrait lent.
const PLUGINS_MAX: usize = 30;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Etat {
    nom: String,
    actif: bool,
    /// Du fichier accepté : un autre fichier à sa place n'a pas été accepté.
    empreinte: String,
    /// Studio porte ses couleurs.
    #[serde(default)]
    theme: bool,
    #[serde(default)]
    panne: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Installe {
    pub id: String,
    pub nom: String,
    /// `None` : son fichier manque, est abîmé ou a changé.
    pub plugin: Option<Plugin>,
    pub actif: bool,
    /// Pourquoi Studio l'a coupé.
    pub panne: Option<String>,
}

pub struct Magasin {
    dossier: PathBuf,
    /// Studio a été démarré sans plugins : ils restent installés, aucun ne travaille.
    pub sans: bool,
    liste: Vec<Installe>,
    etats: BTreeMap<String, Etat>,
}

fn empreinte(octets: &[u8]) -> String {
    rune_sha::Sha256::digest(octets).iter().map(|o| format!("{o:02x}")).collect()
}

/// Lit un fichier choisi par la personne, sans jamais en lire plus que permis.
fn lire_borne(f: &Path) -> Result<Vec<u8>, String> {
    let illisible = |e: std::io::Error| format!("Ce fichier n'a pas pu être lu ({e}).");
    // Un tuyau ou un dossier ferait attendre sans fin.
    if !std::fs::metadata(f).map_err(illisible)?.is_file() {
        return Err("Ce n'est pas un fichier.".into());
    }
    let mut octets = vec![];
    std::fs::File::open(f).map_err(illisible)?.take(OCTETS_MAX + 1).read_to_end(&mut octets).map_err(illisible)?;
    Ok(octets)
}

impl Magasin {
    /// Aucun plugin, et rien sur le disque.
    pub fn absent() -> Self {
        Self { dossier: PathBuf::new(), sans: true, liste: vec![], etats: BTreeMap::new() }
    }

    /// Le thème choisi, si son plugin est actif.
    pub fn theme(&self) -> Option<&ThemePlugin> {
        self.actifs().filter(|p| self.etats.get(&p.id).is_some_and(|e| e.theme)).find_map(|p| p.theme.as_ref())
    }

    /// Prend les couleurs de ce plugin, ou reprend celles de Studio.
    pub fn choisir_theme(&mut self, id: Option<&str>) -> Result<(), String> {
        if self.etats.iter().all(|(i, e)| e.theme == (Some(i.as_str()) == id)) {
            return Ok(());
        }
        self.etats.iter_mut().for_each(|(i, e)| e.theme = Some(i.as_str()) == id);
        self.garder()
    }

    /// Ne plante jamais et n'exécute rien : un plugin abîmé est montré comme tel.
    pub fn ouvrir(dossier: PathBuf, sans: bool) -> Self {
        let etats: BTreeMap<String, Etat> = lire_borne(&dossier.join("etat.json")).ok().and_then(|o| serde_json::from_slice(&o).ok()).unwrap_or_default();
        let mut m = Self { dossier, sans, liste: vec![], etats };
        m.etats.retain(|id, _| identifiant(id));
        // Encore là : Studio s'est arrêté net pendant que ce plugin travaillait.
        if let Ok(octets) = lire_borne(&m.temoin()) {
            let id = String::from_utf8_lossy(&octets).into_owned();
            m.couper(&id, "Studio s'est arrêté pendant qu'il travaillait.");
            m.finir();
        }
        m.relire();
        m
    }

    fn temoin(&self) -> PathBuf {
        self.dossier.join("en-cours.txt")
    }

    fn fichier(&self, id: &str) -> PathBuf {
        self.dossier.join(id).with_extension(EXTENSION)
    }

    fn relire(&mut self) {
        self.liste = self.etats.iter().take(PLUGINS_MAX).map(|(id, e)| {
            let lu = lire_borne(&self.fichier(id)).and_then(|o| {
                if empreinte(&o) != e.empreinte {
                    return Err("Son fichier a changé depuis que vous l'avez accepté. Installez-le de nouveau.".into());
                }
                Plugin::lire(&o).and_then(|p| if p.id == *id { Ok(p) } else { Err("Son fichier ne correspond pas.".into()) })
            });
            let (plugin, erreur) = match lu {
                Ok(p) => (Some(p), None),
                Err(e) => (None, Some(e)),
            };
            Installe { id: id.clone(), nom: e.nom.clone(), actif: e.actif && plugin.is_some(), panne: erreur.or_else(|| e.panne.clone()), plugin }
        }).collect();
    }

    fn garder(&mut self) -> Result<(), String> {
        self.relire();
        let ecrire = || {
            std::fs::create_dir_all(&self.dossier)?;
            partage::remplacer(&self.dossier.join("etat.json"), &serde_json::to_vec_pretty(&self.etats)?)
        };
        ecrire().map_err(|e: std::io::Error| format!("Ce choix n'a pas pu être enregistré ({e})."))
    }

    pub fn liste(&self) -> &[Installe] {
        &self.liste
    }

    /// Ceux qui travaillent.
    pub fn actifs(&self) -> impl Iterator<Item = &Plugin> {
        self.liste.iter().filter(|i| i.actif && !self.sans).filter_map(|i| i.plugin.as_ref())
    }

    /// Lit un plugin pour le montrer. Rien n'est installé.
    pub fn examiner(f: &Path) -> Result<(Plugin, Vec<u8>), String> {
        let octets = lire_borne(f)?;
        Plugin::lire(&octets).map(|p| (p, octets))
    }

    /// La personne a lu ce qu'il peut faire, et l'accepte. Les octets sont ceux qu'on lui a montrés.
    pub fn installer(&mut self, octets: &[u8]) -> Result<Plugin, String> {
        let p = Plugin::lire(octets)?;
        if !self.etats.contains_key(&p.id) && self.etats.len() >= PLUGINS_MAX {
            return Err(format!("Vous avez déjà {PLUGINS_MAX} plugins. Retirez-en un d'abord."));
        }
        let ecrire = || {
            std::fs::create_dir_all(&self.dossier)?;
            partage::remplacer(&self.fichier(&p.id), octets)
        };
        ecrire().map_err(|e| format!("Ce plugin n'a pas pu être rangé ({e})."))?;
        self.etats.insert(p.id.clone(), Etat { nom: p.nom.clone(), actif: true, empreinte: empreinte(octets), theme: false, panne: None });
        self.garder()?;
        Ok(p)
    }

    pub fn activer(&mut self, id: &str, actif: bool) -> Result<(), String> {
        let Some(e) = self.etats.get_mut(id) else { return Ok(()) };
        (e.actif, e.panne) = (actif, None);
        self.garder()
    }

    pub fn retirer(&mut self, id: &str) -> Result<(), String> {
        if self.etats.remove(id).is_none() {
            return Ok(());
        }
        // L'état d'abord : un fichier oublié dans le dossier n'est plus un plugin installé.
        self.garder()?;
        let _ = std::fs::remove_file(self.fichier(id));
        Ok(())
    }

    /// Il est tombé en panne : il ne travaillera plus tant qu'on ne le rallume pas.
    pub fn couper(&mut self, id: &str, raison: &str) {
        if let Some(e) = self.etats.get_mut(id) {
            (e.actif, e.panne) = (false, Some(raison.to_owned()));
            // Non enregistré : il sera coupé de nouveau à la prochaine panne.
            let _ = self.garder();
        }
    }

    /// Laisse un témoin sur le disque pendant qu'un script travaille.
    pub fn commencer(&self, id: &str) {
        let _ = std::fs::write(self.temoin(), id);
    }

    pub fn finir(&self) {
        let _ = std::fs::remove_file(self.temoin());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fichier::tests::simple;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("studio-plugins-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn installer_couper_rallumer_retirer() {
        let d = dossier("vie");
        let mut m = Magasin::ouvrir(d.clone(), false);
        assert!(m.liste().is_empty() && !d.exists(), "rien n'est écrit pour rien");
        m.installer(simple().to_string().as_bytes()).unwrap();
        assert_eq!((m.liste().len(), m.actifs().count()), (1, 1));
        m.couper("essai", "il était trop lent");
        let mut m = Magasin::ouvrir(d.clone(), false);
        assert_eq!((m.actifs().count(), m.liste()[0].panne.as_deref()), (0, Some("il était trop lent")));
        m.activer("essai", true).unwrap();
        assert!(m.actifs().count() == 1 && m.liste()[0].panne.is_none());
        assert_eq!(Magasin::ouvrir(d.clone(), true).actifs().count(), 0, "sans plugins");
        m.retirer("essai").unwrap();
        assert!(m.liste().is_empty() && !d.join("essai.studioplugin").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn un_arret_net_le_coupe_et_un_fichier_change_n_est_pas_accepte() {
        let d = dossier("panne");
        let mut m = Magasin::ouvrir(d.clone(), false);
        m.installer(simple().to_string().as_bytes()).unwrap();
        m.commencer("essai");
        let mut m = Magasin::ouvrir(d.clone(), false);
        assert!(m.actifs().count() == 0 && m.liste()[0].panne.as_ref().unwrap().contains("arrêté"));
        assert!(!d.join("en-cours.txt").exists());
        m.activer("essai", true).unwrap();
        let mut autre = simple();
        autre["description"] = "Autre chose.".into();
        std::fs::write(d.join("essai.studioplugin"), autre.to_string()).unwrap();
        // Un fichier posé là sans passer par Studio n'est pas installé.
        std::fs::write(d.join("intrus.studioplugin"), simple().to_string()).unwrap();
        let m = Magasin::ouvrir(d.clone(), false);
        assert_eq!((m.liste().len(), m.actifs().count()), (1, 0));
        assert!(m.liste()[0].panne.as_ref().unwrap().contains("changé"));
        // Un état abîmé, ou qui vise ailleurs : Studio démarre quand même.
        for etat in ["{ coupé", "[]", r#"{"../../film":{"nom":"a","actif":true,"empreinte":""}}"#] {
            std::fs::write(d.join("etat.json"), etat).unwrap();
            assert!(Magasin::ouvrir(d.clone(), false).liste().is_empty());
        }
        assert!(Magasin::examiner(&d).is_err(), "un dossier n'est pas un plugin");
        assert!(Magasin::examiner(&d.join("absent")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn un_lien_ne_fait_rien_lire_d_autre_qu_un_plugin() {
        let d = dossier("lien");
        std::fs::create_dir_all(&d).unwrap();
        for cible in ["/etc/passwd", "/dev/zero"] {
            let lien = d.join("l.studioplugin");
            let _ = std::fs::remove_file(&lien);
            std::os::unix::fs::symlink(cible, &lien).unwrap();
            assert!(Magasin::examiner(&lien).is_err());
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}
