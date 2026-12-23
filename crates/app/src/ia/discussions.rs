//! Les discussions d'un film, gardées à côté de lui sur ce PC : ce qui a été dit, jamais un compte ni une clé.

use crate::etat::Etat;
use ia::Echange;
use partage::versions;
use serde_json::{Value, json};

/// Les plus vieilles s'en vont.
const MAX: usize = 30;

#[derive(Clone, Debug, PartialEq)]
pub struct Discussion {
    /// Millisecondes depuis 1970.
    pub quand: u64,
    pub fil: Vec<Echange>,
}

fn en_json(d: &Discussion) -> Value {
    let fil: Vec<_> = d.fil.iter().map(|e| json!({ "demande": e.demande, "reponse": e.reponse, "actions": e.actions, "plugin": e.plugin, "suite": e.suite })).collect();
    json!({ "quand": d.quand, "fil": fil })
}

fn depuis_json(v: &Value) -> Option<Discussion> {
    let texte = |e: &Value, cle: &str| e[cle].as_str().unwrap_or_default().to_owned();
    let fil: Vec<_> = v["fil"].as_array()?.iter().map(|e| Echange {
        demande: texte(e, "demande"),
        reponse: texte(e, "reponse"),
        actions: e["actions"].as_array().cloned().unwrap_or_default(),
        plugin: e["plugin"].as_str().map(str::to_owned),
        suite: texte(e, "suite"),
    }).collect();
    (!fil.is_empty()).then_some(Discussion { quand: v["quand"].as_u64()?, fil })
}

/// La dernière à la fin. Un fichier abîmé ne doit pas empêcher d'ouvrir le film.
pub fn lire(film: &str) -> Vec<Discussion> {
    let v: Value = std::fs::read(versions::discussions(film)).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    v.as_array().into_iter().flatten().filter_map(depuis_json).collect()
}

impl Etat {
    /// Après chaque échange et chaque choix. La discussion qui vient de changer passe à la fin.
    pub fn garder_la_discussion(&mut self) {
        if self.ia.fil.is_empty() {
            return;
        }
        let maintenant = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64);
        let d = &mut self.ia.discussions;
        d.retain(|x| Some(x.quand) != self.ia.ouverte);
        let quand = maintenant.max(d.iter().map(|x| x.quand + 1).max().unwrap_or(0));
        d.push(Discussion { quand, fil: self.ia.fil.clone() });
        d.drain(..d.len().saturating_sub(MAX));
        self.ia.ouverte = Some(quand);
        let tout = Value::Array(d.iter().map(en_json).collect()).to_string();
        if let Err(e) = versions::garder_discussions(&self.nom, tout.as_bytes()) {
            crate::dossier::noter(&format!("discussion non gardée : {e}"));
        }
        // Un film tout neuf n'est pas encore sur le disque : sa discussion y serait seule.
        self.a_enregistrer = true;
    }

    pub fn nouvelle_discussion(&mut self) {
        self.reprendre_la_discussion(None);
        self.ia.champ.focused = true;
    }

    /// Le film ne change pas : seule la proposition pas encore gardée s'en va.
    pub fn reprendre_la_discussion(&mut self, quand: Option<u64>) {
        self.arreter_ia();
        self.ranger_proposition();
        let i = &mut self.ia;
        i.fil = i.discussions.iter().find(|d| Some(d.quand) == quand).map_or_else(Vec::new, |d| d.fil.clone());
        (i.ouverte, i.erreur, i.voir_discussions) = (quand, None, false);
        (i.deconnecte, i.changer_de_modele) = (false, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::Page;
    use ia::Reponse;
    use projet::Format;
    use std::sync::Arc;

    #[test]
    fn chaque_film_retrouve_ses_discussions() {
        let _films = crate::etat::tests::FILMS.lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(crate::etat::tests::dossier_d_essai().join("films")).unwrap();
        let mut s = Etat::nouveau(Arc::default());
        s.nouveau_film(Format::Paysage, Page::Ia);
        let film = s.nom.clone();
        let dire = |s: &mut Etat, t: &str| s.proposer(t.into(), Reponse { message: format!("Réponse à {t}"), actions: vec![], plugin: Some(plugins::EXEMPLES[0].into()) });
        dire(&mut s, "un");
        dire(&mut s, "deux");
        s.nouvelle_discussion();
        assert!(s.ia.fil.is_empty() && s.ia.discussions.len() == 1);
        dire(&mut s, "trois");
        let premiere = s.ia.discussions[0].clone();
        assert_eq!((premiere.fil.len(), s.ia.discussions.len()), (2, 2));
        assert!(s.enregistrer(), "le film neuf existe maintenant sur le disque");

        s.nouveau_film(Format::Paysage, Page::Ia);
        assert!(s.nom != film && s.ia.fil.is_empty() && s.ia.discussions.is_empty());
        s.ouvrir(&film);
        assert_eq!(s.ia.fil[0].demande, "trois", "la dernière s'ouvre");
        s.reprendre_la_discussion(Some(premiere.quand));
        assert_eq!(s.ia.fil, premiere.fil);
        dire(&mut s, "quatre");
        assert_eq!(s.ia.discussions.iter().map(|d| d.fil.len()).collect::<Vec<_>>(), [1, 3], "elle repasse en dernier");
        assert_eq!(lire(&film), s.ia.discussions);
        std::fs::remove_file(partage::chemin(&film)).unwrap();
        std::fs::remove_dir_all(versions::discussions(&film).parent().unwrap()).unwrap();
    }
}
