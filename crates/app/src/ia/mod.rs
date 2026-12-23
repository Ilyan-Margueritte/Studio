//! Le Studio IA : la discussion, l'assistant installé sur ce PC, et ce qu'il propose. Le film ne change
//! que par « Garder », en une seule fois.

pub mod demo;
mod discussions;
mod page;
mod vue;

pub use page::{a_droite, largeur, page};
pub use vue::{fenetre, titre};

use crate::etat::{Etat, Fenetre, Page};
use crate::travaux::Fait;
use discussions::Discussion;
use ia::{Arret, Demande, Echange, Erreur, Modele, Outil, Reponse, Trouve};
use projet::{Action, Projet};
use rune::{TextEdit, Tx};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Ce qui revient des fils de travail.
pub enum Nouvelle {
    Trouves(Vec<Trouve>),
    /// Numéro de la demande, et la réponse.
    Reponse(u32, Result<Reponse, Erreur>),
    Installe(Outil, Result<Vec<Trouve>, Erreur>),
    Modeles(Outil, Result<Vec<Modele>, Erreur>),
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
    /// Le modèle de l'assistant utilisé.
    Modele,
}

pub struct Ia {
    /// `None` : pas encore cherché.
    trouves: Option<Vec<Trouve>>,
    recherche: Option<Travail>,
    outil: Option<Outil>,
    /// Un choix par assistant : l'un ne connaît pas les modèles de l'autre.
    modeles: HashMap<&'static str, String>,
    /// Ce que l'assistant dit pouvoir utiliser.
    liste: Option<(Outil, Result<Vec<Modele>, Erreur>)>,
    lecture: Option<(Outil, Travail)>,
    /// Le nom tapé à la main, et la recherche dans la liste entière.
    modele: TextEdit,
    cherche: TextEdit,
    champ: TextEdit,
    fil: Vec<Echange>,
    /// Celles de ce film, la dernière à la fin. `ouverte` : la date de celle qu'on lit.
    discussions: Vec<Discussion>,
    ouverte: Option<u64>,
    voir_discussions: bool,
    /// Écrite avant que l'assistant soit trouvé : elle part toute seule ensuite.
    a_envoyer: Option<String>,
    numero: u32,
    /// La demande partie, tant que la réponse n'est pas là.
    attente: Option<(String, Travail)>,
    proposition: Option<Proposition>,
    erreur: Option<String>,
    deconnecte: bool,
    /// Un autre modèle réglerait le problème.
    changer_de_modele: bool,
    etape: Etape,
    installation: Option<Travail>,
    ligne: Arc<Mutex<String>>,
    erreur_outil: Option<String>,
    /// À taper soi-même, si aucune fenêtre n'a pu s'ouvrir.
    a_taper: Option<String>,
    avance: bool,
}

/// Avant, un seul modèle était gardé pour les deux assistants : il allait avec celui d'alors.
fn lire_modeles(r: &Value) -> HashMap<&'static str, String> {
    Outil::TOUS.into_iter().filter_map(|o| {
        let ancien = r.get("modele").filter(|_| r["outil"] == o.cle());
        let m = r["modeles"].get(o.cle()).or(ancien)?.as_str()?.trim();
        (!m.is_empty()).then(|| (o.cle(), m.to_owned()))
    }).collect()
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
            modeles: lire_modeles(&r),
            liste: None,
            lecture: None,
            modele: TextEdit::default(),
            cherche: TextEdit::default(),
            champ: TextEdit::default(),
            fil: vec![],
            discussions: vec![],
            ouverte: None,
            voir_discussions: false,
            a_envoyer: None,
            numero: 0,
            attente: None,
            proposition: None,
            erreur: None,
            deconnecte: false,
            changer_de_modele: false,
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
        let r = json!({ "outil": self.outil.map(Outil::cle), "modeles": self.modeles });
        if let Err(e) = std::fs::write(reglages(), r.to_string()) {
            crate::dossier::noter(&format!("réglages de l'IA : {e}"));
        }
    }

    /// Le modèle choisi pour l'assistant utilisé. Vide : l'assistant décide.
    fn modele_choisi(&self) -> &str {
        let Some(t) = self.actif() else { return "" };
        let m = self.modeles.get(t.outil.cle()).map_or("", String::as_str);
        // Un ancien choix payant d'opencode ne compte plus, une fois la liste lue.
        match &self.liste {
            Some((o, Ok(l))) if *o == t.outil && t.outil == Outil::OpenCode && l.iter().all(|x| x.id != m) => "",
            _ => m,
        }
    }

    fn travaux(&self) -> impl Iterator<Item = &Travail> {
        self.attente.as_ref().map(|a| &a.1).into_iter().chain(self.lecture.as_ref().map(|l| &l.1)).chain(&self.installation).chain(&self.recherche)
    }

    /// Studio se ferme : aucun programme ne doit rester derrière.
    pub fn quitter(&self) {
        self.travaux().for_each(|t| t.arret.arreter());
    }

    /// Le film se ferme : aucune réponse ne doit plus le changer.
    pub fn abandonner(&mut self) {
        if let Some((_, t)) = self.attente.take() {
            t.arreter();
        }
        self.numero += 1;
        self.a_envoyer = None;
    }

    /// Un autre film s'ouvre : on reprend sa dernière discussion.
    pub fn oublier(&mut self, film: &str) {
        self.abandonner();
        self.discussions = discussions::lire(film);
        (self.ouverte, self.fil) = self.discussions.last().map_or_else(Default::default, |d| (Some(d.quand), d.fil.clone()));
        (self.proposition, self.erreur) = (None, None);
        (self.deconnecte, self.changer_de_modele, self.voir_discussions) = (false, false, false);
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
        // Film vide : on peut écrire tout de suite.
        self.ia.champ.focused |= self.projet().duree() == 0;
        if self.ia.trouves.is_none() {
            self.chercher_assistants();
        }
        self.lire_les_modeles();
    }

    /// Demande sa liste à l'assistant utilisé, une seule fois.
    fn lire_les_modeles(&mut self) {
        let (Some(t), Some(actif)) = (&self.travaux, self.ia.actif().cloned()) else { return };
        let o = actif.outil;
        if self.ia.lecture.as_ref().is_some_and(|l| l.0 == o) || matches!(&self.ia.liste, Some((x, Ok(_))) if *x == o) {
            return;
        }
        let travail = Travail::nouveau();
        let arret = travail.arret.clone();
        t.a_part(move || Fait::Ia(Nouvelle::Modeles(o, ia::modeles(&actif, &arret))));
        self.ia.lecture = Some((o, travail));
    }

    pub fn ouvrir_les_modeles(&mut self) {
        self.lire_les_modeles();
        self.ia.modele = TextEdit::new(self.ia.modele_choisi());
        (self.ia.cherche, self.ia.avance) = (TextEdit::default(), false);
        self.ia.etape = Etape::Modele;
        self.ouvrir_fenetre(Fenetre::Ia);
    }

    fn choisir_modele(&mut self, id: &str) {
        let Some(o) = self.ia.actif().map(|t| t.outil) else { return };
        self.ia.modeles.insert(o.cle(), id.trim().to_owned());
        (self.ia.erreur, self.ia.changer_de_modele) = (None, false);
        self.ia.garder_reglages();
    }

    fn utiliser_assistant(&mut self, o: Outil) {
        self.ia.outil = Some(o);
        self.ia.garder_reglages();
        self.lire_les_modeles();
    }

    pub fn ouvrir_les_assistants(&mut self) {
        if self.ia.installation.is_none() {
            self.ia.etape = Etape::Choix;
        }
        (self.ia.erreur_outil, self.ia.a_taper) = (None, None);
        self.ouvrir_fenetre(Fenetre::Ia);
    }

    fn envoyer(&mut self) {
        if self.demander_a_l_ia(self.ia.champ.text.trim().to_owned()) {
            self.ia.champ = TextEdit::default();
            self.ia.champ.focused = true;
        }
    }

    /// Rend vrai si la demande est partie, ou partira dès que l'assistant sera trouvé.
    fn demander_a_l_ia(&mut self, texte: String) -> bool {
        if texte.is_empty() || self.ia.attente.is_some() || self.ia.a_envoyer.is_some() {
            return false;
        }
        self.ia.voir_discussions = false;
        let Some(outil) = self.ia.actif().cloned() else {
            let cherche = self.ia.recherche.is_some();
            if cherche {
                self.ia.a_envoyer = Some(texte);
            }
            return cherche;
        };
        let Some(t) = &self.travaux else { return false };
        let travail = Travail::nouveau();
        self.ia.numero += 1;
        let (numero, arret, modele) = (self.ia.numero, travail.arret.clone(), self.ia.modele_choisi().to_owned());
        let (film, curseur, choisi, fil, demande) = (self.projet().clone(), self.position, self.choix, self.ia.fil.clone(), texte.clone());
        // Sans liste déjà lue, elle est demandée ici : opencode ne doit jamais choisir lui-même.
        let connus = self.ia.liste.as_ref().filter(|l| l.0 == outil.outil).and_then(|l| l.1.clone().ok());
        t.a_part(move || {
            let mut modele = modele;
            if outil.outil == Outil::OpenCode {
                match connus.map_or_else(|| ia::modeles(&outil, &arret), Ok) {
                    Ok(liste) => modele = ia::modele_gratuit(&liste, &modele),
                    Err(e) => return Fait::Ia(Nouvelle::Reponse(numero, Err(e))),
                }
            }
            let d = Demande { film: &film, curseur, choisi, fil: &fil, texte: &demande, verifier: &|p| plugins::verifier(p.as_bytes(), &film).map(drop) };
            Fait::Ia(Nouvelle::Reponse(numero, ia::demander(&outil, &modele, &d, &arret)))
        });
        self.ia.attente = Some((texte, travail));
        (self.ia.erreur, self.ia.deconnecte, self.ia.changer_de_modele) = (None, false, false);
        // L'assistant voit le film tel qu'il est : l'image aussi.
        self.ranger_proposition();
        true
    }

    fn arreter_ia(&mut self) {
        let Some((demande, t)) = self.ia.attente.take() else { return };
        t.arreter();
        self.ia.numero += 1;
        // Pour la corriger sans la retaper.
        if self.ia.champ.text.is_empty() {
            self.ia.champ = TextEdit::new(demande);
        }
        self.remettre_la_proposition();
    }

    /// La demande suivante n'a rien donné : la proposition d'avant, jamais refusée, revient.
    fn remettre_la_proposition(&mut self) {
        let Some(e) = self.ia.fil.last().filter(|e| e.suite.is_empty() && !e.actions.is_empty()) else { return };
        let demandes = e.actions.clone();
        self.montrer_les_changements(demandes);
    }

    pub fn ia_recue(&mut self, n: Nouvelle) {
        match n {
            Nouvelle::Trouves(t) => {
                self.ia.recherche = None;
                self.ia.deconnecte = false;
                self.ia.trouves = Some(t);
                self.lire_les_modeles();
                if let Some(d) = self.ia.a_envoyer.take()
                    && !self.demander_a_l_ia(d.clone())
                {
                    self.ia.champ = TextEdit::new(d);
                }
            }
            Nouvelle::Modeles(o, r) => {
                if self.ia.lecture.as_ref().is_some_and(|l| l.0 == o) {
                    self.ia.lecture = None;
                }
                if self.ia.actif().is_some_and(|t| t.outil == o) {
                    self.ia.liste = Some((o, r));
                }
            }
            Nouvelle::Installe(o, r) => {
                let arrete = self.ia.installation.take().is_some_and(|t| t.arret.demande());
                self.ia.etape = Etape::Choix;
                match r {
                    Ok(t) if t.iter().any(|t| t.outil == o) => {
                        self.ia.trouves = Some(t);
                        self.utiliser_assistant(o);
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
                        // Le genre d'erreur seulement : le reste peut parler du film.
                        crate::dossier::noter(&format!("assistant : {}", format!("{e:?}").split('(').next().unwrap_or_default()));
                        self.ia.deconnecte = e == Erreur::PasConnecte;
                        self.ia.changer_de_modele = matches!(e, Erreur::Limite(_) | Erreur::Payant | Erreur::ModeleAbsent);
                        self.ia.erreur = Some(e.to_string());
                        if self.ia.champ.text.is_empty() {
                            self.ia.champ = TextEdit::new(demande);
                        }
                        self.remettre_la_proposition();
                    }
                }
            }
        }
    }

    pub fn proposer(&mut self, demande: String, r: Reponse) {
        self.ranger_proposition();
        self.ia.fil.push(Echange { demande, reponse: r.message, actions: r.actions.clone(), plugin: r.plugin.clone(), suite: String::new() });
        self.garder_la_discussion();
        if let Some(p) = r.plugin {
            if self.page == Page::Ia && self.fenetre.is_none() {
                self.montrer_le_plugin(&p);
            } else {
                self.annoncer("Le Studio IA a préparé un plugin. Ouvrez la page IA pour le voir.");
            }
            return;
        }
        if r.actions.is_empty() {
            return;
        }
        // Le film a pu changer pendant que l'assistant réfléchissait.
        if !self.montrer_les_changements(r.actions) {
            self.ia.erreur = Some("Le film a changé pendant la réponse : elle ne va plus. Redemandez.".into());
        }
    }

    /// Prépare la proposition et la montre. Faux si ces changements ne vont plus au film.
    fn montrer_les_changements(&mut self, demandes: Vec<Value>) -> bool {
        let Ok((actions, apres)) = ia::resoudre(self.projet(), &demandes) else { return false };
        let ou = ia::moment(self.projet(), &apres);
        let phrases = ia::resume(self.projet(), &apres, &actions);
        self.ia.proposition = Some(Proposition { demandes, actions, apres, phrases, montree: true });
        if self.page == Page::Ia {
            self.choisir(None);
            self.preparer_vignettes();
        } else {
            self.dire("Le Studio IA a une proposition. Ouvrez la page IA pour la voir.");
            return true;
        }
        if self.joue {
            self.jouer(true);
        } else {
            self.aller(ou);
        }
        true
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
            self.preparer_vignettes();
        }
    }

    fn ranger_proposition(&mut self) {
        if self.ia.proposition.take().is_some() {
            if self.joue { self.jouer(true) } else { self.aller(self.position) }
            self.preparer_vignettes();
        }
    }

    fn decider(&mut self, suite: &str) {
        if let Some(e) = self.ia.fil.last_mut() {
            e.suite = suite.to_owned();
            self.garder_la_discussion();
        }
    }

    /// Ce qu'il fait et ne peut pas faire. Rien n'est installé avant l'accord.
    fn montrer_le_plugin(&mut self, fichier: &str) {
        match plugins::Plugin::lire(fichier.as_bytes()) {
            Ok(p) => {
                self.jouer(false);
                self.plugins.examine = Some((p, fichier.as_bytes().to_vec()));
                self.ouvrir_fenetre(Fenetre::Plugin);
            }
            Err(e) => self.ia.erreur = Some(e),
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
        // Ses discussions ne se mêlent pas à celles des essais qui créent des films.
        s.nom = "Essai de la page IA".into();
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

    #[test]
    fn une_autre_version_qui_echoue_rend_la_premiere() {
        let mut s = etat();
        s.proposer("un titre".into(), reponse());
        s.ranger_proposition();
        s.ia.attente = Some(("autre".into(), Travail::nouveau()));
        s.ia_recue(Nouvelle::Reponse(s.ia.numero, Err(Erreur::Limite(String::new()))));
        assert!(s.ia.changer_de_modele && s.vu().titres.len() == 1 && s.ia.fil.len() == 1);
        s.refuser();
        s.ia.attente = Some(("autre".into(), Travail::nouveau()));
        s.arreter_ia();
        assert!(s.ia.proposition.is_none(), "refusée : elle ne revient pas");
    }

    #[test]
    fn une_reponse_ne_reecrit_pas_un_film_ferme() {
        let _films = crate::etat::tests::FILMS.lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(crate::etat::tests::dossier_d_essai().join("films")).unwrap();
        let mut s = etat();
        s.nouveau_film(Format::Paysage, Page::Ia);
        let film = s.nom.clone();
        s.ia.attente = Some(("un titre".into(), Travail::nouveau()));
        let numero = s.ia.numero;
        s.aller_a_l_accueil();
        s.ia_recue(Nouvelle::Reponse(numero, Ok(reponse())));
        assert!(s.ia.fil.is_empty() && !s.a_enregistrer && !partage::versions::discussions(&film).exists());
    }

    #[test]
    fn chaque_assistant_garde_son_modele() {
        let ancien = lire_modeles(&json!({"outil": Outil::OpenCode.cle(), "modele": "opencode/x"}));
        assert_eq!((ancien.len(), ancien[Outil::OpenCode.cle()].as_str()), (1, "opencode/x"));
        let neuf = lire_modeles(&json!({"outil": Outil::OpenCode.cle(), "modeles": {Outil::ClaudeCode.cle(): "sonnet"}}));
        assert_eq!((neuf.len(), neuf[Outil::ClaudeCode.cle()].as_str()), (1, "sonnet"));
    }

    #[test]
    fn une_demande_attend_que_l_assistant_soit_trouve() {
        let mut s = etat();
        s.ia.recherche = Some(Travail::nouveau());
        s.ia.trouves = None;
        s.ia.champ = TextEdit::new("une intro");
        s.envoyer();
        assert!(s.ia.a_envoyer.as_deref() == Some("une intro") && s.ia.champ.text.is_empty());
        s.ia_recue(Nouvelle::Trouves(vec![]));
        assert!(s.ia.a_envoyer.is_none() && s.ia.champ.text == "une intro", "personne pour y répondre : elle revient");
    }

    #[test]
    fn un_plugin_se_montre_avant_de_s_installer() {
        let mut s = etat();
        let fichier = plugins::EXEMPLES[1].to_owned();
        s.proposer("un générique".into(), Reponse { message: "Voilà".into(), actions: vec![], plugin: Some(fichier) });
        assert!(matches!(s.fenetre, Some(Fenetre::Plugin)) && s.plugins.examine.is_some() && s.plugins.magasin.liste().is_empty());
        assert!(s.ia.proposition.is_none() && s.ia.fil[0].plugin.is_some());
    }
}
