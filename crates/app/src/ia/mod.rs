//! Le Studio IA : la discussion, l'assistant installé sur ce PC, et ce qu'il propose. Le film ne change
//! que par « Garder », en une seule fois.

pub mod demo;
mod vue;

pub use vue::{droite, fenetre, gauche};

use crate::etat::{Etat, Fenetre, Page};
use crate::travaux::Fait;
use ia::{Arret, Demande, Echange, Erreur, Outil, Reponse, Trouve};
use projet::{Action, Projet};
use rune::{TextEdit, Tx};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Ce qui revient des fils de travail.
pub enum Nouvelle {
    Trouves(Vec<Trouve>),
    /// Numéro de la demande, et la réponse.
    Reponse(u32, Result<Reponse, Erreur>),
    Installe(Outil, Result<Vec<Trouve>, Erreur>),
}

/// Des changements vérifiés sur une copie, que la personne n'a pas encore gardés.
struct Proposition {
    demandes: Vec<Value>,
    actions: Vec<Action>,
    apres: Projet,
    phrases: Vec<String>,
    /// L'image montre le film changé.
    montree: bool,
}

/// Un travail en fond, qu'on peut arrêter.
struct Travail {
    arret: Arc<Arret>,
    debut: Instant,
    /// Dernière seconde montrée.
    seconde: u64,
}

impl Travail {
    fn nouveau() -> Self {
        Self { arret: Arc::default(), debut: Instant::now(), seconde: 0 }
    }

    /// Arrêter un programme prend un instant : jamais sur le fil de l'interface.
    fn arreter(&self) {
        let a = self.arret.clone();
        std::thread::spawn(move || a.arreter());
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Etape {
    Choix,
    /// Dit ce qui va être installé, et attend le clic.
    Prevenir(Outil),
    Installe(Outil),
}

pub struct Ia {
    /// `None` : pas encore cherché.
    trouves: Option<Vec<Trouve>>,
    recherche: Option<Travail>,
    outil: Option<Outil>,
    modele: TextEdit,
    champ: TextEdit,
    fil: Vec<Echange>,
    numero: u32,
    /// La demande partie, tant que la réponse n'est pas là.
    attente: Option<(String, Travail)>,
    proposition: Option<Proposition>,
    erreur: Option<String>,
    deconnecte: bool,
    etape: Etape,
    installation: Option<Travail>,
    ligne: Arc<Mutex<String>>,
    erreur_outil: Option<String>,
    /// À taper soi-même, si aucune fenêtre n'a pu s'ouvrir.
    a_taper: Option<String>,
    avance: bool,
}

fn reglages() -> PathBuf {
    partage::donnees().join("ia.json")
}

impl Ia {
    pub fn nouveau() -> Self {
        let r: Value = std::fs::read(reglages()).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
        Self {
            trouves: None,
            recherche: None,
            outil: Outil::TOUS.into_iter().find(|o| r["outil"] == o.cle()),
            modele: TextEdit::new(r["modele"].as_str().unwrap_or_default()),
            champ: TextEdit::default(),
            fil: vec![],
            numero: 0,
            attente: None,
            proposition: None,
            erreur: None,
            deconnecte: false,
            etape: Etape::Choix,
            installation: None,
            ligne: Arc::default(),
            erreur_outil: None,
            a_taper: None,
            avance: false,
        }
    }

    /// Celui qu'on a choisi, sinon le premier qui est connecté.
    fn actif(&self) -> Option<&Trouve> {
        let t = self.trouves.as_ref()?;
        t.iter().find(|t| Some(t.outil) == self.outil)
            .or_else(|| t.iter().find(|t| t.connecte != Some(false)))
            .or(t.first())
    }

    fn trouve(&self, o: Outil) -> Option<&Trouve> {
        self.trouves.iter().flatten().find(|t| t.outil == o)
    }

    fn garder_reglages(&self) {
        let r = json!({ "outil": self.outil.map(Outil::cle), "modele": self.modele.text.trim() });
        if let Err(e) = std::fs::write(reglages(), r.to_string()) {
            crate::dossier::noter(&format!("réglages de l'IA : {e}"));
        }
    }

    fn travaux(&self) -> impl Iterator<Item = &Travail> {
        self.attente.as_ref().map(|a| &a.1).into_iter().chain(&self.installation).chain(&self.recherche)
    }

    /// Studio se ferme : aucun programme ne doit rester derrière.
    pub fn quitter(&self) {
        self.travaux().for_each(|t| t.arret.arreter());
    }

    /// Un autre film s'ouvre : la discussion parlait du précédent.
    pub fn oublier(&mut self) {
        if let Some((_, t)) = self.attente.take() {
            t.arreter();
        }
        self.numero += 1;
        self.fil.clear();
        (self.proposition, self.erreur) = (None, None);
        self.champ = TextEdit::default();
    }

    /// Fait avancer les secondes affichées, une fois par seconde seulement.
    pub fn battre(&mut self, tx: &mut Tx) -> bool {
        let mut change = false;
        for t in self.attente.as_mut().map(|a| &mut a.1).into_iter().chain(&mut self.installation) {
            let s = t.debut.elapsed().as_secs();
            change |= std::mem::replace(&mut t.seconde, s) != s;
            tx.wake_after(Duration::from_secs(1));
        }
        change
    }
}

impl Etat {
    /// Le film montré à l'image : celui que l'IA propose, sur sa page seulement.
    pub fn vu(&self) -> &Projet {
        match &self.ia.proposition {
            Some(p) if self.page == Page::Ia && p.montree => &p.apres,
            _ => self.projet(),
        }
    }

    /// Cherche les assistants, la première fois qu'on ouvre la page puis à la demande.
    pub fn chercher_assistants(&mut self) {
        if self.ia.recherche.is_some() {
            return;
        }
        let Some(t) = &self.travaux else { return };
        let travail = Travail::nouveau();
        let arret = travail.arret.clone();
        t.a_part(move || Fait::Ia(Nouvelle::Trouves(ia::chercher(&arret))));
        self.ia.recherche = Some(travail);
        (self.ia.erreur_outil, self.ia.a_taper) = (None, None);
    }

    pub fn ouvrir_ia(&mut self) {
        if self.ia.trouves.is_none() {
            self.chercher_assistants();
        }
    }

    pub fn ouvrir_les_assistants(&mut self) {
        if self.ia.installation.is_none() {
            self.ia.etape = Etape::Choix;
        }
        (self.ia.erreur_outil, self.ia.a_taper) = (None, None);
        self.ouvrir_fenetre(Fenetre::Ia);
    }

    fn envoyer(&mut self) {
        let texte = self.ia.champ.text.trim().to_owned();
        if texte.is_empty() || self.ia.attente.is_some() {
            return;
        }
        let (Some(outil), Some(t)) = (self.ia.actif().cloned(), &self.travaux) else { return };
        let travail = Travail::nouveau();
        self.ia.numero += 1;
        let (numero, arret, modele) = (self.ia.numero, travail.arret.clone(), self.ia.modele.text.trim().to_owned());
        let (film, curseur, choisi, fil, demande) = (self.projet().clone(), self.position, self.choix, self.ia.fil.clone(), texte.clone());
        t.a_part(move || {
            let d = Demande { film: &film, curseur, choisi, fil: &fil, texte: &demande, verifier: &|p| plugins::verifier(p.as_bytes(), &film).map(drop) };
            Fait::Ia(Nouvelle::Reponse(numero, ia::demander(&outil, &modele, &d, &arret)))
        });
        self.ia.attente = Some((texte, travail));
        self.ia.champ = TextEdit::default();
        self.ia.champ.focused = true;
        (self.ia.erreur, self.ia.deconnecte) = (None, false);
        // L'assistant voit le film tel qu'il est : l'image aussi.
        self.ranger_proposition();
    }

    fn arreter_ia(&mut self) {
        let Some((demande, t)) = self.ia.attente.take() else { return };
        t.arreter();
        self.ia.numero += 1;
        // Pour la corriger sans la retaper.
        if self.ia.champ.text.is_empty() {
            self.ia.champ = TextEdit::new(demande);
        }
    }

    pub fn ia_recue(&mut self, n: Nouvelle) {
        match n {
            Nouvelle::Trouves(t) => {
                self.ia.recherche = None;
                self.ia.deconnecte = false;
                self.ia.trouves = Some(t);
            }
            Nouvelle::Installe(o, r) => {
                let arrete = self.ia.installation.take().is_some_and(|t| t.arret.demande());
                self.ia.etape = Etape::Choix;
                match r {
                    Ok(t) if t.iter().any(|t| t.outil == o) => {
                        self.ia.outil = Some(o);
                        self.ia.trouves = Some(t);
                        self.ia.garder_reglages();
                    }
                    _ if arrete => {}
                    r => {
                        self.ia.etape = Etape::Prevenir(o);
                        self.ia.erreur_outil = Some(match r {
                            Ok(_) => format!("L'installation est finie, mais {} ne démarre pas sur ce PC.", o.nom()),
                            Err(e) => e.to_string(),
                        });
                        crate::dossier::noter(&format!("installation de {} : échec", o.nom()));
                    }
                }
            }
            // Réponse d'une demande arrêtée, ou d'un film refermé.
            Nouvelle::Reponse(numero, _) if numero != self.ia.numero => {}
            Nouvelle::Reponse(_, r) => {
                let Some((demande, _)) = self.ia.attente.take() else { return };
                match r {
                    Ok(r) => self.proposer(demande, r),
                    Err(e) => {
                        self.ia.deconnecte = e == Erreur::PasConnecte;
                        self.ia.erreur = Some(e.to_string());
                        if self.ia.champ.text.is_empty() {
                            self.ia.champ = TextEdit::new(demande);
                        }
                    }
                }
            }
        }
    }

    pub fn proposer(&mut self, demande: String, r: Reponse) {
        self.ranger_proposition();
        self.ia.fil.push(Echange { demande, reponse: r.message, actions: r.actions.clone(), plugin: r.plugin, suite: "" });
        if r.actions.is_empty() {
            return;
        }
        // Le film a pu changer pendant que l'assistant réfléchissait.
        let Ok((actions, apres)) = ia::resoudre(self.projet(), &r.actions) else {
            self.ia.erreur = Some("Le film a changé pendant la réponse : elle ne va plus. Redemandez.".into());
            return;
        };
        let ou = ia::moment(self.projet(), &apres);
        let phrases = ia::resume(self.projet(), &apres, &actions);
        self.ia.proposition = Some(Proposition { demandes: r.actions, actions, apres, phrases, montree: true });
        if self.page != Page::Ia {
            return self.dire("Le Studio IA a une proposition. Ouvrez la page IA pour la voir.");
        }
        if self.joue {
            self.jouer(true);
        } else {
            self.aller(ou);
        }
    }

    /// Le film vient de changer autrement : la proposition se refait par-dessus, ou s'en va.
    pub fn proposition_a_revoir(&mut self) {
        let Some(p) = &self.ia.proposition else { return };
        match ia::resoudre(self.projet(), &p.demandes) {
            Ok((actions, apres)) => {
                let phrases = ia::resume(self.projet(), &apres, &actions);
                if let Some(p) = &mut self.ia.proposition {
                    (p.actions, p.apres, p.phrases) = (actions, apres, phrases);
                }
            }
            Err(_) => {
                self.ia.proposition = None;
                self.ia.erreur = Some("Le film a changé : la proposition n'allait plus. Redemandez-la.".into());
            }
        }
    }

    fn montrer_proposition(&mut self, oui: bool) {
        if let Some(p) = &mut self.ia.proposition {
            p.montree = oui;
            if self.joue { self.jouer(true) } else { self.aller(self.position) }
        }
    }

    fn ranger_proposition(&mut self) {
        if self.ia.proposition.take().is_some() {
            if self.joue { self.jouer(true) } else { self.aller(self.position) }
        }
    }

    fn decider(&mut self, suite: &'static str) {
        if let Some(e) = self.ia.fil.last_mut() {
            e.suite = suite;
        }
    }

    fn refuser(&mut self) {
        self.ranger_proposition();
        self.decider("refusé");
    }

    fn garder(&mut self) {
        let Some(p) = self.ia.proposition.take() else { return };
        let premier = self.projet().duree() == 0;
        self.lot_ia(p.actions);
        if premier {
            self.voir_tout();
        }
        if self.message.is_none() {
            self.decider("gardé");
            self.annoncer("C'est fait. « Annuler » enlève tout d'un coup.");
        }
    }

    fn installer_assistant(&mut self, o: Outil) {
        if self.ia.installation.is_some() {
            return;
        }
        let Some(t) = &self.travaux else { return };
        let travail = Travail::nouveau();
        let (arret, ligne) = (travail.arret.clone(), self.ia.ligne.clone());
        ligne.lock().expect("jamais empoisonné").clear();
        t.a_part(move || {
            let r = ia::installer(o, &arret, |l| *ligne.lock().expect("jamais empoisonné") = l.to_owned());
            Fait::Ia(Nouvelle::Installe(o, r.map(|()| ia::chercher(&arret))))
        });
        self.ia.installation = Some(travail);
        (self.ia.etape, self.ia.erreur_outil) = (Etape::Installe(o), None);
    }

    fn connecter_assistant(&mut self, o: Outil) {
        let Some(t) = self.ia.trouve(o) else { return };
        self.ia.a_taper = ia::connecter(t).err();
        self.ia.erreur_outil = Some(if self.ia.a_taper.is_some() {
            "Aucune fenêtre de commande n'a pu s'ouvrir. Copiez cette commande dans un terminal, puis cliquez sur « Réessayer ».".into()
        } else {
            format!("Terminez la connexion dans la fenêtre de {}, puis cliquez sur « Réessayer ».", o.nom())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::{Format, Genre};

    fn etat() -> Etat {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.agir(Action::Importer { chemin: "a.mp4".into(), genre: Genre::Video, duree: 300, a_du_son: true, bruitage: None, proportion: 0.0, calque: None });
        s.ouvrir_page(Page::Ia);
        s
    }

    fn reponse() -> Reponse {
        Reponse { message: "Voilà".into(), actions: vec![
            json!({"action": "ajouter_titre", "debut": 0, "texte": "Salut", "style": "grand"}),
            json!({"action": "modifier_titre", "titre": {"id": -1, "duree": 60}}),
        ], plugin: None }
    }

    #[test]
    fn on_voit_avant_de_garder_et_annuler_enleve_tout() {
        let mut s = etat();
        let avant = s.projet().clone();
        s.proposer("un titre".into(), reponse());
        assert!(s.projet() == &avant && s.vu().titres[0].duree == 60, "vu, pas encore fait");
        s.montrer_proposition(false);
        assert!(s.vu() == &avant);
        s.montrer_proposition(true);
        s.ouvrir_page(Page::Montage);
        assert!(s.vu() == &avant, "les autres pages montrent le vrai film");
        s.ouvrir_page(Page::Ia);
        s.refuser();
        assert!(s.vu() == &avant && s.ia.fil[0].suite == "refusé");

        s.proposer("un titre".into(), reponse());
        let apres = s.vu().clone();
        s.garder();
        assert!(s.projet() == &apres && s.ia.proposition.is_none() && s.ia.fil[1].suite == "gardé");
        s.annuler();
        assert!(s.projet() == &avant, "deux actions, une seule annulation");
    }

    #[test]
    fn une_proposition_suit_le_film_ou_disparait() {
        let mut s = etat();
        s.proposer("un titre".into(), reponse());
        s.agir(Action::ChangerFormat { format: Format::Portrait });
        assert!(s.vu().format == Format::Portrait && s.vu().titres.len() == 1, "refaite par-dessus");
        let id = s.projet().clips[0].id;
        s.refuser();
        s.proposer("raccourcis".into(), Reponse { message: String::new(), actions: vec![json!({"action": "rogner", "id": id, "depuis": 0, "duree": 90})], plugin: None });
        s.agir(Action::Supprimer { id });
        assert!(s.ia.proposition.is_none() && s.ia.erreur.is_some());
        // Une question n'est pas une proposition, et une réponse en retard est perdue.
        s.proposer("fais mieux".into(), Reponse { message: "Quel titre ?".into(), actions: vec![], plugin: None });
        assert!(s.ia.proposition.is_none() && s.ia.fil.len() == 3);
        s.ia.attente = Some(("x".into(), Travail::nouveau()));
        s.ia_recue(Nouvelle::Reponse(s.ia.numero + 1, Ok(reponse())));
        assert!(s.ia.attente.is_some() && s.ia.proposition.is_none());
        s.arreter_ia();
        assert!(s.ia.attente.is_none() && s.ia.champ.text == "x", "la demande revient dans le champ");
    }
}
