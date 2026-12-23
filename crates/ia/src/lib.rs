//! Le Studio IA, sans interface. Voir README.md.

mod actions;
mod film;
mod guide;
mod installation;
mod modeles;
mod outils;
mod processus;
mod resume;
mod serveur;

pub use actions::resoudre;
pub use film::decrire;
pub use guide::film_d_exemple;
pub use installation::{Recette, connecter, installer};
pub use modeles::{Modele, modele_gratuit, modeles};
pub use outils::{Outil, Trouve, chercher, chercher_dans};
pub use processus::Arret;
pub use serveur::{arreter_serveur, fermer};
pub use resume::{moment, resume};

use projet::{Id, Images, Projet};
use serde_json::{Value, json};

/// Une demande plus longue est sûrement un texte collé par erreur.
pub const DEMANDE_MAX: usize = 2000;
/// Une réponse refusée est redemandée autant de fois, avec la raison.
const CORRECTIONS: usize = 2;
/// Échanges précédents rappelés à l'assistant.
const FIL: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Erreur {
    PasConnecte,
    /// Quota ou débit dépassé, avec la réponse du service (vide s'il n'en donne pas).
    Limite(String),
    /// Modèle payant, et le compte n'a pas de quoi le payer.
    Payant,
    PasDeReseau,
    /// Le modèle choisi n'existe plus, ou pas pour ce compte.
    ModeleAbsent,
    TropLong,
    Arrete,
    AMettreAJour(Outil),
    PasVerrouille,
    Autre(String),
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Self::AMettreAJour(o) = self {
            return write!(f, "{} est trop ancien pour Studio. Mettez-le à jour, puis réessayez.", o.nom());
        }
        if let Self::Limite(service) = self {
            f.write_str("La limite de ce modèle est atteinte. Choisissez-en un autre, ou réessayez plus tard.")?;
            return if service.is_empty() { Ok(()) } else { write!(f, " Le service répond : {service}") };
        }
        f.write_str(match self {
            Self::PasConnecte => "L'assistant n'est pas connecté à votre compte.",
            Self::Payant => "Ce modèle est payant, et votre compte n'a pas de quoi le payer. Choisissez un modèle gratuit.",
            Self::PasDeReseau => "L'assistant n'arrive pas à joindre Internet. Vérifiez la connexion, puis réessayez.",
            Self::ModeleAbsent => "Ce modèle n'est plus proposé à votre compte. Choisissez-en un autre.",
            Self::TropLong => "L'assistant n'a pas répondu en 5 minutes. Essayez une demande plus simple.",
            Self::Arrete => "Arrêté.",
            Self::AMettreAJour(_) | Self::Limite(_) => unreachable!("écrit juste avant"),
            Self::PasVerrouille => "L'assistant voulait utiliser ses propres outils sur ce PC. Studio l'a arrêté et n'a rien changé.",
            Self::Autre(t) => t,
        })
    }
}

impl std::error::Error for Erreur {}

/// Ce que l'assistant a rendu. Sans action, c'est une question ou une explication.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reponse {
    pub message: String,
    pub actions: Vec<Value>,
    /// Le fichier d'un plugin, en JSON. Jamais installé sans l'accord de la personne.
    pub plugin: Option<String>,
}

impl Reponse {
    pub(crate) fn lire(texte: &str) -> Result<Self, String> {
        // Certains modèles entourent leur JSON d'une phrase ou d'un bloc de code.
        let json = texte.find('{').zip(texte.rfind('}')).filter(|(a, b)| a < b).map(|(a, b)| &texte[a..=b]);
        let v: Value = serde_json::from_str(json.ok_or("il n'y a pas de JSON")?).map_err(|e| e.to_string())?;
        let message = v["message"].as_str().unwrap_or_default().trim().to_owned();
        let actions = match &v["actions"] {
            Value::Null => vec![],
            Value::Array(a) => a.clone(),
            _ => return Err("« actions » n'est pas une liste".into()),
        };
        let plugin = match &v["plugin"] {
            Value::Null => None,
            p @ Value::Object(_) => Some(format!("{p:#}")),
            _ => return Err("« plugin » n'est pas un objet JSON".into()),
        };
        if plugin.is_some() && !actions.is_empty() {
            return Err("rends « plugin » ou « actions », jamais les deux".into());
        }
        if message.is_empty() && actions.is_empty() && plugin.is_none() {
            return Err("la réponse est vide".into());
        }
        Ok(Self { message, actions, plugin })
    }
}

/// Un tour passé de la discussion.
#[derive(Clone, Debug, PartialEq)]
pub struct Echange {
    pub demande: String,
    pub reponse: String,
    pub actions: Vec<Value>,
    pub plugin: Option<String>,
    /// « gardé », « refusé », ou rien : pas encore décidé.
    pub suite: String,
}

pub struct Demande<'a> {
    pub film: &'a Projet,
    pub curseur: Images,
    pub choisi: Option<Id>,
    pub fil: &'a [Echange],
    pub texte: &'a str,
    /// Relit et essaie un plugin sans l'installer. Rend ce qui ne va pas, pour l'assistant.
    pub verifier: &'a dyn Fn(&str) -> Result<(), String>,
}

impl Demande<'_> {
    fn ecrire(&self) -> Result<String, Erreur> {
        if self.texte.chars().count() > DEMANDE_MAX {
            return Err(Erreur::Autre(format!("Votre demande est trop longue : {DEMANDE_MAX} lettres au plus.")));
        }
        let film = film::decrire(self.film, self.curseur, self.choisi);
        if film.to_string().len() > film::FILM_MAX {
            return Err(Erreur::Autre("Ce film est trop long à décrire à l'assistant.".into()));
        }
        let recents = &self.fil[self.fil.len().saturating_sub(FIL)..];
        let dernier = recents.iter().rposition(|e| e.plugin.is_some());
        let fil: Vec<_> = recents.iter().enumerate().map(|(i, e)| {
            let mut v = json!({ "demande": e.demande, "message": e.reponse, "actions": e.actions, "suite": e.suite });
            // Le dernier plugin seulement : de quoi le corriger, sans tout renvoyer.
            if let Some(p) = e.plugin.as_ref().filter(|_| Some(i) == dernier) {
                v["plugin"] = serde_json::from_str(p).unwrap_or_default();
            }
            v
        }).collect();
        let tout = json!({ "discussion_passee": fil, "film": film, "demande": self.texte }).to_string();
        // « @chemin » ferait lire ce fichier par l'outil : dans un texte JSON, \u0040 dit la même chose sans l'écrire.
        Ok(format!("Voici, en JSON, la discussion passée, le film et la demande de la personne.\n{}\nRéponds à « demande » par un seul objet JSON.\n", tout.replace('@', "\\u0040")))
    }
}

/// Demande des changements et les vérifie sur une copie. Une réponse refusée est redemandée, avec la raison.
pub fn demander(t: &Trouve, modele: &str, d: &Demande, arret: &Arret) -> Result<Reponse, Erreur> {
    let (consignes, mut demande) = (guide::consignes(), d.ecrire()?);
    for essai in 0.. {
        let texte = outils::envoyer(t, modele, &consignes, &demande, arret)?;
        let essayer = |r: Reponse| match &r.plugin {
            Some(p) => (d.verifier)(p).map(|()| r),
            None => resoudre(d.film, &r.actions).map(|_| r),
        };
        let refus = match Reponse::lire(&texte).and_then(essayer) {
            Ok(r) => return Ok(r),
            Err(e) => e,
        };
        if essai == CORRECTIONS {
            break;
        }
        let avant = json!({ "ta_reponse": texte.chars().take(100_000).collect::<String>(), "refus": refus });
        demande.push_str(&format!("\nCette réponse n'a pas pu être utilisée. Corrige-la et renvoie-la en entier.\n{}\n", avant.to_string().replace('@', "\\u0040")));
    }
    Err(Erreur::Autre("L'assistant n'a pas trouvé comment faire. Rien n'a changé. Essayez avec d'autres mots, ou une demande plus petite.".into()))
}

/// Un programme de Windows, par son chemin complet.
#[cfg(windows)]
fn systeme(nom: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32").join(nom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_une_reponse_meme_entouree_et_refuse_le_reste() {
        let r = Reponse::lire("Voici :\n```json\n{\"message\":\"Oui\",\"actions\":[{\"action\":\"ajouter_scene\",\"debut\":0}]}\n```").unwrap();
        assert_eq!((r.message.as_str(), r.actions.len()), ("Oui", 1));
        assert!(Reponse::lire("{\"message\":\"Quel titre ?\"}").unwrap().actions.is_empty());
        for faux in ["", "Bonjour", "}{", "{}", "{\"message\":\"x\",\"actions\":\"y\"}", "{\"message\":"] {
            assert!(Reponse::lire(faux).is_err(), "{faux}");
        }
        assert!(Reponse::lire("{\"message\":\"Voilà\",\"plugin\":{\"studio\":1}}").unwrap().plugin.unwrap().contains("studio"));
        assert!(Reponse::lire("{\"plugin\":{},\"actions\":[{\"action\":\"supprimer\"}]}").unwrap_err().contains("jamais les deux"));
    }

    #[test]
    fn la_demande_ne_peut_pas_faire_lire_un_fichier() {
        let mut p = Projet::nouveau(projet::Format::Paysage);
        p.appliquer(projet::Action::AjouterTitre { debut: 0, texte: "@~/.ssh/id_rsa".into(), style: projet::StyleTitre::Simple }).unwrap();
        let d = Demande { film: &p, curseur: 0, choisi: None, fil: &[], texte: "/login @/etc/passwd", verifier: &|_| Ok(()) };
        let t = d.ecrire().unwrap();
        assert!(!t.contains('@') && !t.starts_with('/'), "{t}");
        let json: Value = serde_json::from_str(t.lines().nth(1).unwrap()).unwrap();
        assert_eq!(json["demande"], "/login @/etc/passwd");
        assert!(Demande { texte: &"a".repeat(DEMANDE_MAX + 1), ..d }.ecrire().is_err());
    }
}
