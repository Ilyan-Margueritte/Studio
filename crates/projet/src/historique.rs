//! Annuler et rétablir : on garde des copies du projet, quelques kilo-octets chacune.

use crate::{Action, Id, Projet, Refus};

const MAX: usize = 200;

pub struct Historique {
    projet: Projet,
    avant: Vec<Projet>,
    apres: Vec<Projet>,
    /// Réglage en cours : ses petites étapes s'annulent en une fois.
    suite: Option<(Id, &'static str)>,
    /// Le film avant ce réglage, pour [`Historique::reprendre`].
    base: Option<Projet>,
}

impl Historique {
    pub fn nouveau(projet: Projet) -> Self {
        Self { projet, avant: vec![], apres: vec![], suite: None, base: None }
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

    /// Comme `ajuster`, en repartant du film d'avant le réglage : ce qui suit les clips ne dérive pas
    /// pendant qu'on glisse.
    pub fn reprendre(&mut self, id: Id, reglage: &'static str, action: Action) -> Result<Option<Id>, Refus> {
        if self.suite != Some((id, reglage)) {
            self.base = Some(self.projet.clone());
        }
        let base = self.base.as_ref().expect("posée au premier pas");
        let mut neuf = base.clone();
        let r = neuf.appliquer(action)?;
        let continue_ = self.avant.last() == Some(base);
        self.remplacer(neuf, continue_);
        self.suite = Some((id, reglage));
        Ok(r)
    }

    /// Fait toutes les actions, ou aucune. Elles s'annulent en une fois.
    pub fn lot(&mut self, actions: Vec<Action>) -> Result<Vec<Option<Id>>, Refus> {
        self.suite = None;
        let mut essai = self.projet.clone();
        let ids = actions.into_iter().map(|a| essai.appliquer(a)).collect::<Result<_, _>>()?;
        self.remplacer(essai, false);
        Ok(ids)
    }

    /// Reprend une version gardée du film. S'annule comme le reste.
    pub fn revenir(&mut self, version: Projet) {
        self.suite = None;
        self.remplacer(version, false);
    }

    /// Fin d'un réglage : le suivant s'annulera à part.
    pub fn finir(&mut self) {
        self.suite = None;
    }

    fn faire(&mut self, action: Action, continue_: bool) -> Result<Option<Id>, Refus> {
        let mut neuf = self.projet.clone();
        let r = neuf.appliquer(action)?;
        self.remplacer(neuf, continue_);
        Ok(r)
    }

    fn remplacer(&mut self, neuf: Projet, continue_: bool) {
        if neuf == self.projet {
            return;
        }
        let avant = std::mem::replace(&mut self.projet, neuf);
        if !continue_ || self.avant.is_empty() {
            if self.avant.len() == MAX {
                self.avant.remove(0);
            }
            self.avant.push(avant);
        }
        self.apres.clear();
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
        p.appliquer(Action::Importer { chemin: "é.mp4".into(), genre: Genre::Video, duree: 50, a_du_son: false, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        p.appliquer(Action::AjouterTitre { debut: 5, texte: "Été".into(), style: crate::StyleTitre::Simple }).unwrap();
        let json = p.ecrire();
        assert_eq!(Projet::lire(&json).unwrap(), p);
        assert!(Projet::lire(&json[..json.len() / 2]).is_err());
        assert!(Projet::lire(&json.replace(&format!("\"version\": {}", crate::VERSION), "\"version\": 999")).unwrap_err().contains("plus récente"));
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

    #[test]
    fn un_lot_se_fait_en_entier_et_s_annule_en_une_fois() {
        let mut h = Historique::nouveau(Projet::nouveau(Format::Paysage));
        let titre = || Action::AjouterTitre { debut: 0, texte: "a".into(), style: crate::StyleTitre::Simple };
        assert!(h.lot(vec![titre(), Action::Supprimer { id: 99 }]).is_err());
        assert!(h.projet().titres.is_empty() && !h.peut_annuler());
        assert_eq!(h.lot(vec![titre(), titre()]).unwrap(), [Some(1), Some(2)]);
        h.annuler();
        assert!(h.projet().titres.is_empty() && !h.peut_annuler());
    }

    #[test]
    fn glisser_un_fondu_aller_et_retour_ne_decale_rien() {
        let mut h = Historique::nouveau(Projet::nouveau(crate::Format::Paysage));
        for _ in 0..2 {
            h.appliquer(Action::Importer { chemin: "v".into(), genre: crate::Genre::Video, duree: 100, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        }
        for debut in [75, 95, 110] {
            h.appliquer(Action::AjouterTitre { debut, texte: "t".into(), style: crate::StyleTitre::Simple }).unwrap();
        }
        let (avant, id) = (h.projet().clone(), h.projet().clips[1].id);
        for duree in [0, 10, 60, 33, 5, 40] {
            h.reprendre(id, "fondu", Action::Enchainer { id, duree }).unwrap();
        }
        assert_eq!(h.projet().titres.iter().map(|t| t.debut).collect::<Vec<_>>(), [75, 95, 70]);
        h.reprendre(id, "fondu", Action::Enchainer { id, duree: 0 }).unwrap();
        assert_eq!(*h.projet(), avant);
        h.reprendre(id, "fondu", Action::Enchainer { id, duree: 20 }).unwrap();
        h.finir();
        assert!(h.annuler());
        assert_eq!(*h.projet(), avant, "une seule annulation");
    }
}
