//! L'onglet Sons : les sons du film, les bruitages calculés et ceux à télécharger.

mod ecouter;
mod vue;

use crate::dossier;
use crate::etat::{Etat, Onglet, Page};
use crate::travaux::Fait;
use bruitages::{Bruitage, Reglages, en_ligne};
use ecouter::Matiere;
use projet::{Effet, Images, Moment};
use rune::TextEdit;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
pub use vue::{bouton_ecouter, bouton_effet, fond, panneau};

/// Barres dans la forme d'un son : autant que dans la liste en ligne.
const BARRES: usize = 40;

#[derive(Clone, Copy, PartialEq)]
pub enum Volet {
    Miens,
    Bruitages,
    EnLigne,
}

/// Ce qu'on peut écouter.
#[derive(Clone)]
pub enum Source {
    Calcul(&'static Bruitage, Reglages),
    Ligne(&'static en_ligne::Son),
    Fichier(PathBuf),
}

impl Source {
    fn cle(&self) -> String {
        match self {
            Self::Calcul(b, _) => b.cle.into(),
            Self::Ligne(s) => s.chemin.into(),
            Self::Fichier(f) => f.to_string_lossy().into_owned(),
        }
    }
}

struct Ecoute {
    numero: u32,
    cle: String,
    /// Le son se fabrique ou se télécharge.
    attend: bool,
    arret: Arc<AtomicBool>,
}

impl Drop for Ecoute {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
    }
}

/// Les sons de la catégorie montrée, téléchargés d'avance pour qu'un clic les fasse entendre tout de suite.
/// La lâcher arrête tout.
struct Reserve {
    usage: Option<&'static str>,
    tout: bool,
    arret: Arc<AtomicBool>,
}

impl Drop for Reserve {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
    }
}

/// Le début de la catégorie montrée, entière si elle est dépliée. Jamais les résultats d'une
/// recherche : ce qu'on tape ne part pas. Jamais toute la liste d'un coup.
fn a_preparer(usage: Option<&str>, tout: bool) -> Vec<&'static en_ligne::Son> {
    let n = if tout && usage.is_some() { usize::MAX } else { vue::DEBUT };
    en_ligne::chercher("", usage).into_iter().take(n).collect()
}

/// Ce qui revient des fils de fond.
pub enum Recu {
    /// La préparation d'avance s'est arrêtée.
    Prepares,
    Formes(Vec<(&'static str, Vec<f32>)>),
    /// Prêt à être joué, avec sa forme s'il vient d'être calculé.
    Pret(u32, Result<(Matiere, Option<Vec<f32>>), String>),
    Fini(u32, Result<(), String>),
    /// Film qui l'attend, fichier et durée, moment où le poser.
    APoser(String, Result<(PathBuf, Images), String>, Images),
}

pub struct Sons {
    pub volet: Volet,
    /// Le son ouvert dans la liste : sa clé, ou son chemin dans le recueil.
    pub choisi: Option<&'static str>,
    pub reglages: Reglages,
    pub avance: bool,
    pub recherche: TextEdit,
    pub usage: Option<&'static str>,
    /// Le choix des catégories est déplié.
    pub categories: bool,
    /// Toute la liste en ligne est montrée, pas seulement le début.
    pub tout: bool,
    formes: HashMap<&'static str, Vec<f32>>,
    /// Forme du son choisi, avec ses réglages.
    forme: Vec<f32>,
    ecoute: Option<Ecoute>,
    numero: u32,
    ajoute: bool,
    reserve: Option<Reserve>,
    /// Pour les captures : rien n'est téléchargé.
    sans_reserve: bool,
}

impl Sons {
    pub fn nouveau() -> Self {
        Self {
            volet: Volet::Miens,
            choisi: None,
            reglages: Reglages::default(),
            avance: false,
            recherche: TextEdit::default(),
            usage: None,
            categories: false,
            tout: false,
            formes: HashMap::new(),
            forme: vec![],
            ecoute: None,
            numero: 0,
            ajoute: false,
            reserve: None,
            sans_reserve: false,
        }
    }

    /// Arrête ce qu'on écoute. La préparation d'avance continue.
    pub fn arreter(&mut self) {
        self.ecoute = None;
    }

    pub fn arreter_la_reserve(&mut self) {
        self.reserve = None;
    }

    /// `Some(true)` : ce son se prépare. `Some(false)` : on l'entend.
    fn etat(&self, cle: &str) -> Option<bool> {
        self.ecoute.as_ref().filter(|e| e.cle == cle).map(|e| e.attend)
    }
}

fn formes() -> Vec<(&'static str, Vec<f32>)> {
    bruitages::TOUS.iter().map(|b| (b.cle, bruitages::forme(&b.fabriquer(Reglages::default()), BARRES))).collect()
}

impl Etat {
    pub fn ouvrir_volet(&mut self, v: Volet) {
        self.sons.arreter();
        (self.sons.volet, self.sons.choisi) = (v, None);
        if v == Volet::Bruitages && self.sons.formes.is_empty()
            && let Some(t) = &self.travaux
        {
            t.a_part(|| Fait::Sons(Recu::Formes(formes())));
        }
    }

    /// Lance ou arrête la préparation selon ce qui est à l'écran. Après un échec, sans internet par
    /// exemple, elle ne repart qu'au changement de catégorie ou au retour sur la liste.
    pub fn suivre_la_reserve(&mut self) {
        let vue = !self.accueil && self.page == Page::Montage && self.onglet == Onglet::Sons && self.sons.volet == Volet::EnLigne;
        let voulu = (vue && !self.sons.sans_reserve).then_some((self.sons.usage, self.sons.tout));
        if voulu == self.sons.reserve.as_ref().map(|r| (r.usage, r.tout)) {
            return;
        }
        self.sons.reserve = None;
        let (Some((usage, tout)), Some(t)) = (voulu, &self.travaux) else { return };
        let arret = Arc::new(AtomicBool::new(false));
        // Deux à la fois : le double de la vitesse, sans charger un petit PC.
        for premier in 0..2 {
            let stop = arret.clone();
            t.a_part(move || {
                let dossier = bruitages::dossier();
                for s in a_preparer(usage, tout).into_iter().skip(premier).step_by(2) {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Err(e) = en_ligne::obtenir(s, &dossier, &stop) {
                        if !stop.swap(true, Ordering::Relaxed) {
                            dossier::noter(&format!("sons préparés d'avance : {e}"));
                        }
                        break;
                    }
                }
                Fait::Sons(Recu::Prepares)
            });
        }
        self.sons.reserve = Some(Reserve { usage, tout, arret });
    }

    /// Ouvre un son dans la liste et le fait entendre. Un second clic l'arrête.
    fn choisir_son(&mut self, source: Source, cle: &'static str) {
        if self.sons.choisi != Some(cle) {
            (self.sons.choisi, self.sons.reglages, self.sons.forme) = (Some(cle), Reglages::default(), vec![]);
        }
        self.ecouter(source);
    }

    pub fn ecouter(&mut self, source: Source) {
        if self.sons.etat(&source.cle()).is_some() {
            self.sons.arreter();
        } else {
            self.faire_entendre(source);
        }
    }

    fn faire_entendre(&mut self, source: Source) {
        self.jouer(false);
        self.sons.arreter();
        self.sons.numero += 1;
        let (numero, arret) = (self.sons.numero, Arc::new(AtomicBool::new(false)));
        let Some(t) = &self.travaux else { return };
        self.sons.ecoute = Some(Ecoute { numero, cle: source.cle(), attend: true, arret: arret.clone() });
        t.a_part(move || {
            Fait::Sons(Recu::Pret(numero, match source {
                Source::Calcul(b, r) => {
                    let son = b.fabriquer(r);
                    let forme = bruitages::forme(&son, BARRES);
                    Ok((Matiere::Calcule(son), Some(forme)))
                }
                Source::Ligne(s) => en_ligne::obtenir(s, &bruitages::dossier(), &arret).map(|f| (Matiere::Fichier(f), None)),
                Source::Fichier(f) => Ok((Matiere::Fichier(f), None)),
            }))
        });
    }

    /// Change les réglages du bruitage choisi ; il se rejoue quand la souris lâche le curseur.
    fn regler_bruitage(&mut self, r: Reglages, fini: bool) {
        self.sons.reglages = r;
        if let Some(b) = self.sons.choisi.and_then(bruitages::trouver).filter(|_| fini) {
            self.faire_entendre(Source::Calcul(b, r));
        }
    }

    /// Prépare le son en fond, puis le pose à `debut` sur la piste Sons.
    fn ajouter_son(&mut self, source: Source, debut: Images) {
        let film = self.nom.clone();
        let Some(t) = &self.travaux else { return };
        self.sons.ajoute = true;
        t.a_part(move || {
            let dossier = bruitages::dossier();
            let r = match source {
                Source::Calcul(b, r) => b.ranger(r, &dossier).map_err(|e| format!("Le son n'a pas pu être rangé : faites de la place sur le disque. ({e})")),
                Source::Ligne(s) => en_ligne::obtenir(s, &dossier, &AtomicBool::new(false)).map(|f| (f, s.images())),
                Source::Fichier(_) => Err("Ce son est déjà dans le film.".into()),
            };
            Fait::Sons(Recu::APoser(film, r, debut))
        });
    }

    pub fn son_recu(&mut self, r: Recu) {
        match r {
            Recu::Prepares => {}
            Recu::Formes(v) => self.sons.formes.extend(v),
            Recu::Pret(numero, r) => {
                let Some(e) = self.sons.ecoute.as_mut().filter(|e| e.numero == numero) else { return };
                match r {
                    Ok((matiere, forme)) => {
                        e.attend = false;
                        let arret = e.arret.clone();
                        if let Some(f) = forme {
                            self.sons.forme = f;
                        }
                        if let Some(t) = &self.travaux {
                            t.a_part(move || Fait::Sons(Recu::Fini(numero, ecouter::jouer(matiere, &arret))));
                        }
                    }
                    Err(e) => self.son_rate(&e),
                }
            }
            Recu::Fini(numero, r) => {
                if self.sons.ecoute.as_ref().is_some_and(|e| e.numero == numero) {
                    self.sons.arreter();
                    if let Err(e) = r {
                        self.son_rate(&e);
                    }
                }
            }
            Recu::APoser(film, r, debut) => {
                self.sons.ajoute = false;
                match r {
                    Err(e) => self.son_rate(&e),
                    Ok(_) if self.accueil || film != self.nom => self.dire(format!("Le son était pour « {film} ». Rouvrez-le et ajoutez-le de nouveau.")),
                    Ok((f, duree)) => {
                        let id = self.poser_son(f, duree, debut);
                        if self.page == Page::Montage {
                            self.choisir(id);
                        } else if id.is_some() {
                            // Le bouton « Film derrière » n'existe pas pour une scène rangée dans Médias.
                            let entendu = self.derriere || self.scene.is_some_and(|x| self.projet().est_rangee(x));
                            self.annoncer(if entendu { "Le son est posé dans le montage, sur la piste Sons." } else { "Le son est posé dans le montage. Allumez « Film derrière » pour l'entendre ici." });
                        }
                    }
                }
            }
        }
    }

    /// Le détail va au journal ; la personne lit une phrase qui dit quoi faire.
    fn son_rate(&mut self, e: &str) {
        self.sons.arreter();
        dossier::noter(&format!("son : {e}"));
        self.dire(e.split(" (").next().unwrap_or(e));
    }

    /// Le bruitage conseillé pour l'effet ouvert sur la page Motion, le moment où le poser, et sa durée s'il suit l'effet.
    fn son_de_l_effet(&self) -> Option<(&'static Bruitage, Images, Option<Images>)> {
        let c = self.calque_choisi()?;
        let passage = match self.motion.moment {
            Moment::Entree => c.entree?,
            Moment::Sortie => c.sortie?,
            Moment::Continu => return None,
        };
        // Comme à l'image : un passage ne dépasse jamais la moitié du calque.
        let duree = passage.duree.min(c.duree / 2).max(1);
        let debut = match self.motion.moment {
            Moment::Sortie => c.debut + c.duree - duree,
            // Ce qui tombe fait du bruit en arrivant, pas en partant.
            _ if passage.effet == Effet::Tombe => c.debut + duree * 2 / 3,
            _ => c.debut,
        };
        let (cle, suit) = conseil(passage.effet);
        Some((bruitages::trouver(cle)?, debut, suit.then_some(duree)))
    }

    fn ajouter_son_a_l_effet(&mut self) {
        if let Some((b, debut, duree)) = self.son_de_l_effet() {
            let mut r = Reglages::default();
            if let Some(d) = duree {
                // Au dixième près : deux effets presque pareils se partagent le même fichier.
                let normale = b.fabriquer(r).len() / bruitages::PAR_IMAGE;
                r.duree = (d as f32 / normale as f32 * 10.0).round() / 10.0;
            }
            self.ajouter_son(Source::Calcul(b, r), debut);
        }
    }
}

/// Le bruitage d'un effet, et s'il doit durer autant que lui.
fn conseil(e: Effet) -> (&'static str, bool) {
    match e {
        Effet::Rebondit | Effet::Zoom | Effet::Grandit | Effet::LettresGrandissent => ("pop", false),
        Effet::Balance | Effet::Etire | Effet::Gelatine => ("ressort", false),
        Effet::Tombe => ("toc", false),
        Effet::Fondu => ("scintillement", false),
        Effet::Lettres | Effet::Mots | Effet::Machine | Effet::Curseur | Effet::Compteur => ("machine-a-ecrire", true),
        _ => ("souffle-court", true),
    }
}

/// Pour les captures : les formes tout de suite, sans fil de fond.
pub fn demo(s: &mut Etat, volet: Volet, choisi: &'static str) {
    (s.onglet, s.sons.sans_reserve) = (Onglet::Sons, true);
    (s.sons.volet, s.sons.choisi) = (volet, Some(choisi));
    s.sons.formes.extend(formes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::{Action, Format, Forme, Piste};

    #[test]
    fn un_son_se_pose_a_la_tete_de_lecture_et_s_annule() {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.nom = "Essai".into();
        s.agir(Action::ChangerFormat { format: Format::Portrait });
        let pret = || Ok((PathBuf::from("Pop.wav"), 4));
        s.son_recu(Recu::APoser("Essai".into(), pret(), 50));
        s.son_recu(Recu::APoser("Essai".into(), pret(), 90));
        let p = s.projet();
        assert_eq!(p.medias.len(), 1, "le même fichier ne s'ajoute pas deux fois");
        assert_eq!(p.musiques.iter().map(|m| (m.piste, m.debut, m.duree)).collect::<Vec<_>>(), [(Piste::Sons, 50, 4), (Piste::Sons, 90, 4)]);
        assert_eq!(s.choix, Some(p.musiques[1].id));
        s.annuler();
        s.annuler();
        assert!(s.projet().musiques.is_empty() && s.projet().format == Format::Portrait);

        s.son_recu(Recu::APoser("Un autre".into(), pret(), 0));
        assert!(s.projet().musiques.is_empty() && s.message.is_some(), "jamais dans le mauvais film");
        s.son_recu(Recu::APoser("Essai".into(), Err("Pas de connexion. (curl 6)".into()), 0));
        assert_eq!(s.message.as_deref(), Some("Pas de connexion."));
    }

    #[test]
    fn le_son_d_un_effet_tombe_au_bon_moment() {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        let id = s.agir(Action::AjouterCalque { debut: 30, forme: Forme::Rond, scene: None, media: None });
        s.choisir(id);
        let id = id.unwrap();
        let mut avec = |moment, effet| {
            s.agir(Action::AnimerCalque { id, moment, effet: Some(effet), duree: Some(12) });
            s.motion.moment = moment;
            s.son_de_l_effet().map(|(b, debut, _)| (b.cle, debut))
        };
        assert_eq!(avec(Moment::Entree, Effet::Gauche), Some(("souffle-court", 30)));
        assert_eq!(avec(Moment::Entree, Effet::Rebondit), Some(("pop", 30)));
        let (cle, debut) = avec(Moment::Sortie, Effet::Droite).unwrap();
        let c = &s.projet().calques[0];
        assert_eq!((cle, debut), ("souffle-court", c.debut + c.duree - 12));
        s.motion.moment = Moment::Continu;
        assert!(s.son_de_l_effet().is_none());
        for e in Moment::Entree.effets() {
            assert!(bruitages::trouver(conseil(*e).0).is_some(), "{e:?}");
        }
    }

    #[test]
    fn on_ne_prepare_que_la_categorie_montree() {
        assert_eq!(a_preparer(None, true).len(), vue::DEBUT, "jamais les 320");
        let impacts = a_preparer(Some("Impacts"), true);
        assert!(!impacts.is_empty() && impacts.iter().all(|s| s.usage == "Impacts"));
        assert!(a_preparer(Some("Impacts"), false).len() <= vue::DEBUT);
    }

    #[test]
    fn une_ecoute_remplacee_ne_repond_plus() {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        let arret = Arc::new(AtomicBool::new(false));
        s.sons.ecoute = Some(Ecoute { numero: 1, cle: "pop".into(), attend: false, arret: arret.clone() });
        s.sons.ecoute = Some(Ecoute { numero: 2, cle: "clic".into(), attend: false, arret: Arc::default() });
        assert!(arret.load(Ordering::Relaxed), "l'ancienne se tait");
        s.son_recu(Recu::Fini(1, Err("vieux".into())));
        assert!(s.sons.etat("clic") == Some(false) && s.message.is_none());
        s.son_recu(Recu::Fini(2, Ok(())));
        assert!(s.sons.ecoute.is_none());
    }
}
