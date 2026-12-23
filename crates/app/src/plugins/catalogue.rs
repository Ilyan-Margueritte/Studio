//! Le catalogue en ligne : lu quand on l'ouvre, puis un clic télécharge un plugin et demande l'accord habituel.

use crate::dossier;
use crate::etat::{Etat, Fenetre};
use crate::theme::{Allure, bouton, mot};
use crate::travaux::Fait;
use plugins::{CATALOGUE, Entree, OCTETS_MAX, Plugin, adresse_du_catalogue, lire_catalogue};
use rune::{El, col, row, spacer};

const HORS_LIGNE: &str = "Le catalogue n'est pas joignable. Vérifiez votre connexion à Internet, puis réessayez. Les plugins livrés avec Studio s'installent sans Internet.";

pub enum Nouvelle {
    Liste(Result<Vec<Entree>, String>),
    Fichier(String, Result<Vec<u8>, String>),
}

/// En HTTPS, sans suivre aucune redirection : rien ne vient d'ailleurs que du site.
fn telecharger(adresse: &str) -> Result<Vec<u8>, String> {
    let mut c = parole::curl();
    c.args(["-sSf", "--proto", "=https", "--connect-timeout", "10", "--max-time", "30", "-A", "Studio"]);
    c.args(["--max-filesize", &OCTETS_MAX.to_string()]).arg(adresse);
    parole::lancer(c, None, &Default::default()).map_err(|e| {
        dossier::noter(&format!("catalogue des plugins : {e}"));
        HORS_LIGNE.to_owned()
    })
}

impl Etat {
    /// Relu à chaque ouverture : un plugin ajouté au site apparaît sans nouvelle version.
    pub fn voir_le_catalogue(&mut self) {
        self.jouer(false);
        self.ouvrir_fenetre(Fenetre::Catalogue);
        self.plugins.catalogue = None;
        let Some(t) = &self.travaux else { return };
        t.a_part(|| Fait::Catalogue(Nouvelle::Liste(telecharger(&adresse_du_catalogue(CATALOGUE)).and_then(|o| lire_catalogue(&o)))));
    }

    fn prendre_au_catalogue(&mut self, e: &Entree) {
        let Some(t) = &self.travaux else { return };
        if self.plugins.demande.is_some() {
            return;
        }
        let (id, adresse) = (e.id.clone(), e.adresse());
        self.plugins.demande = Some(id.clone());
        self.confort.erreur = None;
        t.a_part(move || Fait::Catalogue(Nouvelle::Fichier(id, telecharger(&adresse))));
    }

    pub fn catalogue_recu(&mut self, n: Nouvelle) {
        match n {
            Nouvelle::Liste(l) => self.plugins.catalogue = Some(l),
            Nouvelle::Fichier(id, r) => {
                self.plugins.demande = None;
                // Fermé entre-temps : aucune fenêtre ne surgit.
                if self.fenetre != Some(Fenetre::Catalogue) {
                    return;
                }
                // Les mêmes vérifications que pour un fichier, et il doit être celui qu'on a montré.
                let lu = r.and_then(|o| Plugin::lire(&o).and_then(|p| if p.id == id { Ok((p, o)) } else { Err("Le fichier reçu n'est pas le bon.".into()) }));
                match lu {
                    Ok(p) => {
                        self.plugins.examine = Some(p);
                        self.ouvrir_fenetre(Fenetre::Plugin);
                    }
                    Err(e) => self.confort.erreur = Some(e),
                }
            }
        }
    }
}

pub fn catalogue(s: &Etat) -> El {
    let th = &s.theme;
    let deja = s.plugins.magasin.liste();
    let texte = |t: &str| mot(t, 15.0, 500.0, th.encre).wrap();
    let mut c = col().w_full().gap(10.0).children(crate::confort::erreur(s));
    c = match &s.plugins.catalogue {
        None => c.child(texte("Lecture du catalogue…")),
        Some(Err(e)) => c.child(texte(e)).child(row().child(bouton("catalogue/reessayer", None, "Réessayer").el(th, |s: &mut Etat| s.voir_le_catalogue()))),
        Some(Ok(l)) if l.is_empty() => c.child(texte("Aucun plugin au catalogue pour l'instant.")),
        Some(Ok(l)) => c.children(l.iter().map(|e| {
            let ici = deja.iter().any(|i| i.id == e.id);
            let recu = s.plugins.demande.as_deref() == Some(e.id.as_str());
            let nom = if ici { "Installé" } else if recu { "Un instant…" } else { "Installer" };
            let choisie = e.clone();
            row().w_full().padding(10.0).gap(10.0).items_center().fill(th.champ)
                .child(col().grow(1.0).min_w(0.0).gap(2.0)
                    .child(mot(&e.nom, 16.0, 700.0, th.encre).truncate())
                    .child(mot(&e.description, 14.0, 500.0, th.attenue).wrap()))
                .child(bouton(&format!("catalogue/{}", e.id), None, nom).actif(!ici && s.plugins.demande.is_none())
                    .el(th, move |s: &mut Etat| s.prendre_au_catalogue(&choisie)))
        })),
    };
    c.child(row().w_full().gap(8.0).child(spacer())
        .child(bouton("catalogue/retour", None, "Mes plugins").allure(Allure::Fort).el(th, |s: &mut Etat| s.voir_les_plugins())))
}

/// Pour les captures : sans réseau.
pub fn demo(s: &mut Etat, joignable: bool) {
    let un = |id: &str, nom: &str, description: &str| Entree { id: id.into(), nom: nom.into(), description: description.into() };
    s.plugins.catalogue = Some(if joignable {
        Ok(vec![un("generique", "Générique", "Déjà dans Studio."), un("exemple", "Un nouveau", "Ajouté au site après votre version de Studio.")])
    } else {
        Err(HORS_LIGNE.into())
    });
    s.fenetre = Some(Fenetre::Catalogue);
}
