//! Annuler et rétablir : on garde des copies du projet, quelques kilo-octets chacune.

use crate::{Action, Id, Projet, Refus};

const MAX: usize = 200;

pub struct Historique {
    projet: Projet,
    avant: Vec<Projet>,
    apres: Vec<Projet>,
    /// Réglage en cours : ses petites étapes s'annulent en une fois.
    suite: Option<(Id, &'static str)>,
}

impl Historique {
    pub fn nouveau(projet: Projet) -> Self {
        Self { projet, avant: vec![], apres: vec![], suite: None }
    }

    pub fn projet(&self) -> &Projet {
        &self.projet
    }

    pub fn appliquer(&mut self, action: Action) -> Result<Option<Id>, Refus> {
        self.suite = None;
        self.faire(action, false)
    }

    /// Comme `appliquer`, pour un curseur qu'on glisse ou un texte qu'on tape : les étapes qui se
    /// suivent sur le même réglage du même élément s'annulent en une fois.
    pub fn ajuster(&mut self, id: Id, reglage: &'static str, action: Action) -> Result<Option<Id>, Refus> {
        let continue_ = self.suite == Some((id, reglage));
        let r = self.faire(action, continue_)?;
        self.suite = Some((id, reglage));
        Ok(r)
    }

    /// Fin d'un réglage : le suivant s'annulera à part.
    pub fn finir(&mut self) {
        self.suite = None;
    }

    fn faire(&mut self, action: Action, continue_: bool) -> Result<Option<Id>, Refus> {
        let copie = self.projet.clone();
        let r = self.projet.appliquer(action)?;
        if copie != self.projet {
            if !continue_ || self.avant.is_empty() {
                if self.avant.len() == MAX {
                    self.avant.remove(0);
                }
                self.avant.push(copie);
            }
            self.apres.clear();
        }
        Ok(r)
    }

    pub fn annuler(&mut self) -> bool {
        self.suite = None;
        Self::echanger(&mut self.projet, &mut self.avant, &mut self.apres)
    }

    pub fn retablir(&mut self) -> bool {
        self.suite = None;
        Self::echanger(&mut self.projet, &mut self.apres, &mut self.avant)
    }

    fn echanger(projet: &mut Projet, de: &mut Vec<Projet>, vers: &mut Vec<Projet>) -> bool {
        let Some(p) = de.pop() else { return false };
        vers.push(std::mem::replace(projet, p));
        true
    }

    pub fn peut_annuler(&self) -> bool {
        !self.avant.is_empty()
    }

    pub fn peut_retablir(&self) -> bool {
        !self.apres.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Format, Genre};

    #[test]
    fn annuler_retablir_puis_nouvelle_action() {
        let mut h = Historique::nouveau(Projet::nouveau(Format::Paysage));
        assert!(!h.annuler());
        h.appliquer(Action::AjouterTitre { debut: 0, texte: "a".into(), style: crate::StyleTitre::Simple }).unwrap();
        let plein = h.projet().clone();
        assert!(h.annuler());
        assert!(h.projet().titres.is_empty());
        assert!(h.retablir());
        assert_eq!(*h.projet(), plein);

        h.annuler();
        h.appliquer(Action::ChangerFormat { format: Format::Portrait }).unwrap();
        assert!(!h.peut_retablir(), "une nouvelle action oublie la suite annulée");
        h.appliquer(Action::ChangerFormat { format: Format::Portrait }).unwrap();
        assert_eq!(h.avant.len(), 1, "une action sans effet ne compte pas");
    }

    #[test]
    fn le_fichier_relit_ce_qu_il_ecrit_et_refuse_le_reste() {
        let mut p = Projet::nouveau(Format::Portrait);
        p.appliquer(Action::Importer { chemin: "é.mp4".into(), genre: Genre::Video, duree: 50, a_du_son: false, bruitage: None }).unwrap();
        p.appliquer(Action::AjouterTitre { debut: 5, texte: "Été".into(), style: crate::StyleTitre::Simple }).unwrap();
        let json = p.ecrire();
        assert_eq!(Projet::lire(&json).unwrap(), p);
        assert!(Projet::lire(&json[..json.len() / 2]).is_err());
        assert!(Projet::lire(&json.replace("\"version\": 1", "\"version\": 9")).unwrap_err().contains("plus récente"));
        assert!(Projet::lire(&json.replace("\"duree\": 50", "\"duree\": 49")).is_ok(), "clip et fichier changent ensemble");
        assert!(Projet::lire(&json.replacen("\"duree\": 50", "\"duree\": 49", 1)).is_err());
    }

    #[test]
    fn un_curseur_glisse_s_annule_en_une_fois() {
        let mut h = Historique::nouveau(Projet::nouveau(Format::Paysage));
        let id = h.appliquer(Action::AjouterTitre { debut: 0, texte: "a".into(), style: crate::StyleTitre::Simple }).unwrap().unwrap();
        for debut in 1..5 {
            h.ajuster(id, "début", Action::Deplacer { id, debut }).unwrap();
        }
        assert_eq!(h.projet().titres[0].debut, 4);
        h.annuler();
        assert_eq!(h.projet().titres[0].debut, 0);
        h.annuler();
        assert!(h.projet().titres.is_empty());
    }
}
