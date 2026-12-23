//! L'état de l'interface et tout ce que les boutons font. Le film ne change que par des actions.

use crate::dossier;
use crate::fichiers::{Copie, Import, extensions, vignette};
use crate::lecture::{Fixe, Lecture};
use crate::mesures::{Charge, Compteurs};
use crate::dossier::Gouts;
use crate::theme::{Theme, temps};
use crate::travaux::{Demande, Fait, Travaux};
use film::{Ou, Suivi};
use projet::{Action, DUREE_MIN, Format, Genre, Historique, Id, Images, Morceaux, Piste, Projet, StyleTitre, Titre};
use partage::Verrou;
use rune::{FileDialogOptions, Live, LiveText, Pixels, TextEdit, Tx, Waker};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Durée la plus longue permise quand on étire une photo ou un titre : une heure.
const TRES_LONG: Images = 30 * 3600;
const AIMANT_PX: f32 = 8.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Montage,
    Motion,
    Ia,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Onglet {
    Medias,
    Titres,
    Elements,
    Sons,
    Plugins,
}

#[derive(Clone, PartialEq)]
pub enum Fenetre {
    Exporter,
    /// Export en cours.
    EnCours,
    Fini(PathBuf),
    /// Changer le nom du film.
    Renommer,
    /// Supprimer ce film.
    Jeter(String),
    /// Supprimer cette scène.
    JeterScene(Id),
    /// Changer le nom d'un calque ou d'une scène.
    Nommer(Id),
    Aide,
    /// Qui écoute les vidéos pour les sous-titres.
    Parole,
    Parametres,
    /// Versions gardées du film ouvert.
    Versions,
    /// Quel assistant pour la page IA.
    Ia,
    /// Les scènes toutes prêtes.
    Pretes,
    /// Les plugins installés.
    Plugins,
    /// Accepter ce plugin ?
    Plugin,
    /// Retirer ce plugin ?
    Catalogue,
    RetirerPlugin(String),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Prise {
    Milieu,
    Gauche,
    Droite,
}

/// Un clip tenu à la souris. Le film ne change qu'au relâchement.
#[derive(Clone, Copy)]
pub struct Glisse {
    pub id: Id,
    pub prise: Prise,
    pub ecart: i64,
}

#[derive(Default)]
pub struct Fichier {
    pub vignettes: Vec<Pixels>,
    pub volumes: Vec<f32>,
    pub copie: Copie,
    /// Déplacé ou effacé.
    pub absent: bool,
}

/// La lecture, mise en pause le temps d'un réglage. Elle repart quand plus rien ne bouge.
struct Reprise {
    quand: Option<f64>,
    fin_revue: Option<Images>,
    retour: Option<Images>,
}

/// Calme attendu, en secondes, avant de reprendre la lecture après un réglage.
const CALME: f64 = 0.4;


/// Un film montré sur l'accueil.
pub struct Miniature {
    pub image: Pixels,
    pub duree: Images,
}

pub struct Etat {
    /// L'écran d'accueil est affiché : aucun film n'est ouvert.
    pub accueil: bool,
    pub films: Vec<String>,
    pub miniatures: HashMap<String, Miniature>,
    /// Dernier changement de chaque film, en millisecondes depuis 1970.
    pub dates: HashMap<String, u64>,
    /// L'accueil montre tous les films, pas seulement les derniers.
    pub tous_les_films: bool,
    /// Format choisi pour le prochain film.
    pub format_neuf: Format,
    /// Dernier film supprimé : où il attend, et son nom.
    pub jete: Option<(PathBuf, String)>,
    pub gouts: Gouts,
    /// Largeurs montrées des colonnes de gauche et de droite : la fenêtre peut manquer de place.
    pub cotes: Cell<(f32, f32)>,
    /// Points gagnés quand `gouts.bas` augmente de 1, et valeur montrée.
    pub bas: Cell<(f32, f32)>,
    /// Valeur au moment où une séparation est attrapée.
    pub tenu: f32,
    /// Les curseurs de couleur libre sont ouverts, et leurs valeurs.
    pub palette: bool,
    pub tvc: [f32; 3],
    /// Moment de la timeline où l'élément tenu vient de se coller.
    pub guide: Option<Images>,
    /// Scène ouverte dans la page Motion.
    pub scene: Option<Id>,
    /// La page Motion montre aussi le film sous la scène.
    pub derriere: bool,
    pub fixe: Option<Fixe>,
    /// Où revenir quand l'animation revue est finie.
    retour: Option<Images>,
    pub film: Historique,
    pub nom: String,
    /// Tant qu'il est là, les autres programmes passent par Studio pour changer ce film.
    verrou: Option<Verrou>,
    pub theme: Theme,
    pub page: Page,
    pub motion: crate::motion::Motion,
    pub ecoute: crate::ecoute::Ecoute,
    pub sons: crate::sons::Sons,
    pub ia: crate::ia::Ia,
    pub vignettes: crate::scenes::Vignettes,
    pub plugins: crate::plugins::Plugins,
    pub sans_plugins: bool,
    pub onglet: Onglet,
    pub fenetre: Option<Fenetre>,
    pub maintien: crate::maintenir::Maintien,
    pub avance: bool,
    pub message: Option<String>,
    pub confort: crate::confort::Confort,

    pub image: Pixels,
    pub position: Images,
    pub joue: bool,
    pub lecture: Option<Lecture>,
    a_montrer: bool,
    pub compteurs: Arc<Compteurs>,
    pub charge: Arc<Mutex<Charge>>,
    /// Déplacements déjà mesurés à la fin d'un essai, et heure du prochain.
    pas_d_essai: (Images, f64),
    /// La carte son manque ou s'est perdue.
    pub sans_son: bool,
    reprise: Option<Reprise>,

    pub choix: Option<Id>,
    /// Les autres éléments choisis avec lui.
    pub aussi: Vec<Id>,
    /// Ce qui a été copié. Vidé quand on ouvre un autre film.
    pub presse: Option<Morceaux>,
    pub texte: TextEdit,
    pub glisse: Option<Glisse>,
    pub aimant: bool,
    /// Points d'écran par image du film.
    pub echelle: f32,
    /// Points cachés à gauche.
    pub defile: f32,
    /// Largeur visible des pistes, connue quand la vue se dessine.
    pub largeur: Cell<f32>,
    /// Bord gauche et haut de la timeline dans la fenêtre.
    pub gauche_frise: f32,
    pub haut_frise: f32,
    /// Fichier qu'on glisse vers la timeline.
    pub apporte: Option<crate::apporter::Apporte>,
    /// Ce que montre l'onglet Éléments.
    pub elements: crate::elements::Rayon,
    /// Clip dont on tire l'image dans l'aperçu, et sa place avant.
    pub cadrage: Option<(Id, (f32, f32))>,
    /// « Tout voir » est en place : il suit la largeur jusqu'au prochain zoom.
    pub tout: bool,
    /// Taille et échelle de la fenêtre, pour le diagnostic.
    pub ecran: RefCell<String>,
    /// La fermeture a déjà été refusée une fois, faute d'avoir pu enregistrer.
    pub prevenu: bool,
    pub export_prevenu: bool,
    pub tete: Live<[f32; 2]>,
    /// Place du pouce de la barre qui défile de haut en bas.
    pub pouce_haut: Live<[f32; 2]>,
    pub temps: LiveText,
    pub temps_court: LiveText,

    pub fichiers: HashMap<PathBuf, Fichier>,
    copies: Arc<Mutex<HashMap<PathBuf, PathBuf>>>,
    pub travaux: Option<Travaux>,
    pub reveil: Waker,
    pub imports: Vec<Import>,
    pub numero_import: u32,
    pub suivi: Arc<Suivi>,
    enregistrer_a: Option<f64>,
    pub a_enregistrer: bool,
    pub essai: Option<(f64, PathBuf)>,
    /// Nouvelle version, installée quand on ferme Studio.
    pub maj: Option<maj::Prete>,
    /// Sous Linux : version à télécharger soi-même.
    pub version_disponible: Option<String>,
    /// Export en 720p.
    pub leger: bool,
    /// Image du film où la lecture doit s'arrêter.
    fin_revue: Option<Images>,
}

impl Etat {
    pub fn nouveau(compteurs: Arc<Compteurs>) -> Self {
        Self {
            accueil: false,
            films: vec![],
            miniatures: HashMap::new(),
            dates: HashMap::new(),
            tous_les_films: false,
            format_neuf: Format::Paysage,
            jete: None,
            gouts: Gouts::NORMAUX,
            cotes: Cell::new((Gouts::NORMAUX.gauche, Gouts::NORMAUX.droite)),
            bas: Cell::new((200.0, 1.0)),
            tenu: 0.0,
            palette: false,
            tvc: [0.0; 3],
            guide: None,
            scene: None,
            derriere: false,
            fixe: None,
            retour: None,
            film: Historique::nouveau(Projet::nouveau(Format::Paysage)),
            nom: "Film 1".into(),
            verrou: None,
            theme: Theme::nouveau(true),
            page: Page::Montage,
            motion: Default::default(),
            ecoute: crate::ecoute::Ecoute::nouveau(),
            sons: crate::sons::Sons::nouveau(),
            ia: crate::ia::Ia::nouveau(),
            vignettes: Default::default(),
            plugins: Default::default(),
            sans_plugins: false,
            onglet: Onglet::Medias,
            fenetre: None,
            maintien: Default::default(),
            avance: false,
            message: None,
            confort: Default::default(),
            image: Pixels::from_rgba(1, 1, vec![0, 0, 0, 255]),
            position: 0,
            joue: false,
            lecture: None,
            a_montrer: false,
            compteurs,
            charge: Arc::default(),
            pas_d_essai: (0, 0.0),
            sans_son: false,
            reprise: None,
            choix: None,
            aussi: vec![],
            presse: None,
            texte: TextEdit::default(),
            glisse: None,
            aimant: true,
            echelle: 0.5,
            defile: 0.0,
            largeur: Cell::new(1190.0),
            gauche_frise: 0.0,
            haut_frise: f32::MAX,
            apporte: None,
            elements: Default::default(),
            cadrage: None,
            tout: true,
            ecran: RefCell::default(),
            prevenu: false,
            export_prevenu: false,
            tete: Live::new([0.0, 0.0]),
            pouce_haut: Live::new([0.0, 0.0]),
            temps: LiveText::new(temps(0, true)),
            temps_court: LiveText::new(temps(0, false)),
            fichiers: HashMap::new(),
            copies: Arc::default(),
            travaux: None,
            reveil: Arc::new(|| {}),
            imports: vec![],
            numero_import: 0,
            suivi: Arc::default(),
            enregistrer_a: None,
            a_enregistrer: false,
            essai: None,
            maj: None,
            version_disponible: None,
            leger: false,
            fin_revue: None,
        }
    }

    /// La fenêtre est prête : lance le travail de fond et reprend le dernier film.
    pub fn demarrer(&mut self, reveil: Waker) {
        self.reveil = reveil.clone();
        let travaux = Travaux::demarrer(reveil.clone());
        crate::mesures::surveiller(self.compteurs.clone(), self.charge.clone(), travaux.occupes.clone());
        self.travaux = Some(travaux);
        self.fixe = Some(Fixe::demarrer(self.image.clone(), self.compteurs.clone(), reveil));
        if self.essai.is_some() {
            self.preparer_fichiers();
            self.voir_tout();
            self.jouer(true);
            return;
        }
        // Les mises à jour ne remplacent que la version Windows du zip.
        if let Some(t) = &self.travaux {
            t.chercher_maj();
        }
        // Une scène de démonstration est déjà en place : la garder pour la capture.
        if !std::env::args().any(|a| a == "--scene") {
            self.reprendre_les_gouts();
            self.aller_a_l_accueil();
            let maj = dossier::maj_en_cours();
            if let Ok(version) = std::fs::read_to_string(&maj) {
                let _ = std::fs::remove_file(maj);
                self.dire(format!("La version {version} n'a pas pu s'installer. Studio marche toujours, et réessaiera quand vous le fermerez."));
            }
        }
    }

    /// Ferme le film et montre la liste.
    pub fn aller_a_l_accueil(&mut self) {
        if !self.enregistrer() {
            return;
        }
        self.jouer(false);
        self.verrou = None;
        if let Some(t) = &self.travaux {
            t.surveiller(None);
        }
        self.sons.arreter();
        // Une réponse arrivée après réécrirait un film fermé, ou jeté.
        self.ia.abandonner();
        (self.accueil, self.fenetre, self.choix) = (true, None, None);
        self.lister_les_films();
        self.preparer_vignettes();
    }

    pub fn lister_les_films(&mut self) {
        self.films = dossier::films();
        let date = |n: &String| Some(std::fs::metadata(dossier::chemin(n)).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64);
        self.dates = self.films.iter().filter_map(|n| Some((n.clone(), date(n)?))).collect();
        if let Some(t) = &self.travaux {
            for n in &self.films {
                t.demander(Demande::Miniature(n.clone()));
            }
        }
    }

    pub fn jeter(&mut self, nom: &str) {
        self.fenetre = None;
        match dossier::jeter(nom) {
            Ok(f) => (self.jete, self.message) = (Some((f, nom.to_owned())), None),
            Err(e) => self.dire(format!("« {nom} » n'a pas été supprimé. {e}")),
        }
        self.lister_les_films();
    }

    pub fn reprendre(&mut self) {
        let Some((f, nom)) = self.jete.take() else { return };
        if let Err(e) = dossier::reprendre(&f, &nom) {
            self.dire(format!("« {nom} » n'a pas pu revenir. {e}"));
            self.jete = Some((f, nom));
        } else {
            self.annoncer(format!("« {nom} » est revenu."));
        }
        self.lister_les_films();
    }

    /// Change le nom du film ouvert. Jamais par-dessus un autre.
    pub fn renommer(&mut self) {
        let neuf = self.texte.text.trim().to_owned();
        if neuf == self.nom {
            self.fenetre = None;
            return;
        }
        // Ces signes sont interdits dans un nom de fichier sous Windows.
        let interdit = |c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c);
        if neuf.is_empty() || neuf.chars().count() > 80 || neuf.contains(interdit) || neuf.ends_with('.') {
            self.confort.erreur = Some("Choisissez un nom simple, sans / \\ : * ? \" < > |".into());
            return;
        }
        if partage::versions::nom_pris(&neuf) {
            self.confort.erreur = Some("Un autre film porte déjà ce nom.".into());
            return;
        }
        self.a_enregistrer = true;
        if !self.enregistrer() {
            return;
        }
        let avant = dossier::chemin(&self.nom);
        self.verrou = None;
        match partage::versions::renommer(&self.nom, &neuf) {
            Ok(()) => {
                let _ = std::fs::remove_file(avant.with_extension("verrou"));
                self.imports.iter_mut().filter(|i| i.film == self.nom).for_each(|i| i.film.clone_from(&neuf));
                (self.nom, self.fenetre, self.message) = (neuf, None, None);
            }
            Err(e) => {
                dossier::noter(&format!("film non renommé : {e}"));
                self.confort.erreur = Some("Le film n'a pas pu changer de nom. Essayez-en un autre.".into());
            }
        }
        self.verrouiller();
    }

    pub fn projet(&self) -> &Projet {
        self.film.projet()
    }

    // ---- films enregistrés

    pub fn ouvrir(&mut self, nom: &str) {
        if !self.enregistrer() {
            return;
        }
        let avant = std::mem::replace(&mut self.nom, nom.to_owned());
        // Le verrou d'abord : personne ne change le film entre la lecture et l'ouverture.
        self.verrouiller();
        match dossier::ouvrir(nom) {
            Ok(p) => {
                self.page = if p.clips.is_empty() && !p.scenes_de_medias().is_empty() { Page::Motion } else { Page::Montage };
                self.remplacer(p);
                self.prevenir_les_plugins(plugins::Evenement::FilmOuvert);
            }
            Err(e) => {
                dossier::noter(&format!("film illisible : {e}"));
                self.dire(e);
                self.nom = avant;
                self.verrou = None;
                if !self.accueil {
                    self.verrouiller();
                } else if let Some(t) = &self.travaux {
                    t.surveiller(None);
                }
            }
        }
    }

    pub fn nouveau_film(&mut self, format: Format, page: Page) {
        if !self.enregistrer() {
            return;
        }
        self.nom = dossier::nom_libre();
        self.verrouiller();
        self.page = page;
        self.remplacer(Projet::nouveau(format));
    }

    fn remplacer(&mut self, p: Projet) {
        self.jouer(false);
        self.film = Historique::nouveau(p);
        (self.choix, self.position, self.fenetre, self.accueil) = (None, 0, None, false);
        (self.motion, self.presse, self.aussi) = Default::default();
        self.ia.oublier(&self.nom);
        self.vignettes.oublier();
        self.plugins_au_nouveau_film();
        self.scene = self.projet().scenes_de_medias().first().map(|s| s.id);
        self.preparer_fichiers();
        self.voir_tout();
        self.montrer();
        self.preparer_vignettes();
    }

    fn verrouiller(&mut self) {
        self.verrou = None;
        let f = dossier::chemin(&self.nom);
        // Un autre programme ne garde un film que le temps d'une écriture.
        for _ in 0..20 {
            match Verrou::prendre(&f) {
                Ok(Some(v)) => {
                    self.verrou = Some(v);
                    break;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(e) => {
                    dossier::noter(&format!("verrou du film : {e}"));
                    break;
                }
            }
        }
        if let Some(t) = &self.travaux {
            t.surveiller(self.verrou.is_some().then_some(f));
        }
    }

    /// Fait ce qu'un autre programme demande sur le film ouvert.
    fn servir(&mut self, d: partage::Demande) {
        if d.film != dossier::chemin(&self.nom) {
            return d.repondre(Err("Ce film vient d'être fermé dans Studio. Recommencez.".into()));
        }
        let premier = self.projet().duree() == 0;
        let ids = match self.film.lot(d.actions.clone()) {
            Ok(ids) => ids,
            Err(e) => return d.repondre(Err(e.to_string())),
        };
        self.film_change();
        // Le champ de texte suit, sinon la prochaine lettre tapée effacerait ce changement.
        if self.texte_choisi().is_some_and(|t| t != self.texte.text) {
            self.choisir(self.choix);
        }
        self.preparer_fichiers();
        if premier {
            self.voir_tout();
        }
        if self.enregistrer() {
            self.annoncer("Votre assistant a modifié le film. « Annuler » revient en arrière.");
            d.repondre(Ok(ids));
        } else {
            d.repondre(Err("Le film a changé dans Studio, mais le disque est plein : il n'est pas encore enregistré.".into()));
        }
    }

    fn texte_choisi(&self) -> Option<&str> {
        self.titre_choisi().map(|t| t.texte.as_str()).or_else(|| self.calque_choisi().map(|c| c.texte.as_str()))
    }

    /// Rend `false` si le film n'est pas à l'abri sur le disque.
    pub fn enregistrer(&mut self) -> bool {
        if !self.a_enregistrer || self.essai.is_some() {
            return true;
        }
        if let Err(e) = dossier::enregistrer(&self.nom, self.projet()) {
            dossier::noter(&format!("film non enregistré : {e}"));
            self.dire("Le film n'a pas pu être enregistré. Faites de la place sur le disque : Studio réessaie tout seul.");
            return false;
        }
        (self.a_enregistrer, self.enregistrer_a, self.prevenu) = (false, None, false);
        true
    }

    /// Faux une fois par travail non enregistré : la fermeture attend, et la personne est prévenue.
    pub fn peut_fermer(&mut self) -> bool {
        if self.enregistrer() || std::mem::replace(&mut self.prevenu, true) {
            return true;
        }
        self.dire("Le film n'est pas enregistré : le disque est plein ou bloqué. Fermez encore une fois pour quitter sans enregistrer.");
        false
    }

    pub fn dire(&mut self, m: impl Into<String>) {
        self.confort.annonce = None;
        self.message = Some(m.into());
    }

    // ---- actions

    pub fn agir(&mut self, a: Action) -> Option<Id> {
        let r = self.film.appliquer(a);
        self.apres(r, false)
    }

    /// Réglage continu : curseur glissé, texte tapé.
    pub fn ajuster(&mut self, id: Id, quoi: &'static str, a: Action) {
        let r = self.film.ajuster(id, quoi, a);
        self.apres(r, true);
    }

    pub fn apres<T: Default>(&mut self, r: Result<T, projet::Refus>, continu: bool) -> T {
        match r {
            Ok(id) => {
                self.message = None;
                if continu {
                    self.suspendre();
                }
                self.film_change();
                id
            }
            Err(e) => {
                self.dire(e.to_string());
                self.recadrer();
                T::default()
            }
        }
    }

    /// Tous les changements de l'IA, en une seule étape.
    pub fn lot_ia(&mut self, actions: Vec<Action>) {
        self.agir_tous(actions);
        self.choisir(self.choix);
    }

    /// Un réglage continu, ou la tête qu'on déplace : rouvrir les vidéos à chaque pas couperait tout.
    fn suspendre(&mut self) {
        if self.joue {
            let r = Reprise { quand: None, fin_revue: self.fin_revue, retour: self.retour };
            self.jouer(false);
            self.reprise = Some(r);
        } else if let Some(r) = &mut self.reprise {
            r.quand = None;
        }
    }

    /// Le film joue, ou va repartir dans un instant après un réglage.
    pub fn en_lecture(&self) -> bool {
        self.joue || self.reprise.is_some()
    }

    fn reprendre_la_lecture(&mut self, r: Reprise) {
        self.jouer(true);
        if self.joue && r.retour.is_some() {
            (self.fin_revue, self.retour) = (r.fin_revue, r.retour);
        }
    }

    pub fn film_change(&mut self) {
        self.proposition_a_revoir();
        self.panneaux_a_revoir();
        self.a_enregistrer = true;
        self.enregistrer_a = None;
        // Ce travail-là n'a pas encore été annoncé comme perdu.
        self.prevenu = false;
        if self.scene.is_some_and(|x| !self.existe(x)) {
            self.scene = self.projet().scene_a(self.position).or(self.projet().scenes_de_medias().last().map(|s| s.id));
            if self.page == Page::Motion {
                self.voir_tout();
            }
        }
        let (debut, fin) = self.limites();
        self.position = self.position.clamp(debut, fin.max(debut));
        if self.choix.is_some_and(|c| !self.existe(c) || self.hors_du_montage(c)) {
            self.choix = None;
        }
        let disparu = match &self.fenetre {
            Some(Fenetre::JeterScene(id) | Fenetre::Nommer(id)) => !self.existe(*id),
            _ => false,
        };
        if disparu {
            self.fenetre = None;
        }
        self.oublier_les_disparus();
        self.recadrer();
        self.preparer_vignettes();
        if self.joue {
            self.jouer(true);
        } else {
            self.montrer();
        }
    }

    pub fn existe(&self, id: Id) -> bool {
        let p = self.projet();
        p.clips.iter().any(|c| c.id == id) || p.titres.iter().any(|t| t.id == id) || p.musiques.iter().any(|m| m.id == id) || p.calques.iter().any(|c| c.id == id) || p.scenes.iter().any(|s| s.id == id)
    }

    pub fn annuler(&mut self) {
        if self.film.annuler() {
            self.message = None;
            self.film_change();
            if self.page == Page::Motion && self.scene.is_none() {
                // La seule scène du film vient de revenir.
                self.scene = self.projet().scenes_de_medias().first().map(|s| s.id);
                self.voir_tout();
            }
            self.choisir(self.choix);
            self.preparer_fichiers();
        }
    }

    pub fn retablir(&mut self) {
        if self.film.retablir() {
            self.film_change();
            self.preparer_fichiers();
            self.choisir(self.choix);
        }
    }

    pub fn regler(&mut self, id: Id, quoi: &'static str, a: Action, fini: bool) {
        self.ajuster(id, quoi, a);
        if fini {
            self.film.finir();
        }
    }

    /// Joue ce morceau, puis revient à `retour`.
    pub fn revoir(&mut self, debut: Images, duree: Images, retour: Images) {
        self.position = debut;
        self.amener(debut);
        self.jouer(true);
        (self.fin_revue, self.retour) = (Some(debut + duree), Some(retour));
    }

    /// Tout ce qui précède est déjà à l'écran et enregistré : sert aux captures.
    pub fn figer(&mut self) {
        (self.a_montrer, self.a_enregistrer) = (false, false);
    }

    pub fn enregistre(&self) -> bool {
        !self.a_enregistrer
    }

    pub fn choisir(&mut self, id: Option<Id>) {
        if id != self.choix {
            (self.motion.cle, self.motion.teinte) = (None, None);
            self.aussi.clear();
        }
        self.choix = id.filter(|i| self.existe(*i) && !self.hors_du_montage(*i));
        if let Some(t) = self.texte_choisi() {
            self.texte = TextEdit::new(t.to_owned());
        }
    }

    pub fn titre_choisi(&self) -> Option<&Titre> {
        self.projet().titres.iter().find(|t| Some(t.id) == self.choix)
    }

    pub fn modifier_titre(&mut self, quoi: &'static str, f: impl FnOnce(&mut Titre)) {
        let Some(mut titre) = self.titre_choisi().cloned() else { return };
        f(&mut titre);
        self.ajuster(titre.id, quoi, Action::ModifierTitre { titre });
    }

    pub fn couper(&mut self) {
        let id = self.choix.filter(|id| self.projet().musiques.iter().any(|m| m.id == *id));
        self.agir(Action::Couper { image: self.position, id });
    }

    pub fn supprimer(&mut self) {
        let ids: Vec<_> = self.choisis().collect();
        if ids.is_empty() {
            return self.dire("Cliquez d'abord sur le clip à supprimer.");
        }
        let scene = |id: Id| self.projet().scenes.iter().any(|x| x.id == id);
        // Un élément, lui, n'est pas dans Médias : il s'enlève pour de bon.
        let une = ids.iter().any(|id| scene(*id) && self.projet().element(*id).is_none());
        // Une scène ne se perd pas : elle quitte seulement le montage.
        let actions = ids.into_iter().map(|id| if scene(id) { Action::RangerScene { id } } else { Action::Supprimer { id } }).collect();
        self.agir_tous(actions);
        if une && self.message.is_none() {
            self.annoncer("La scène reste dans Médias.");
        }
    }

    pub fn dupliquer(&mut self) {
        let Some(id) = self.choix else { return };
        if !self.aussi.is_empty() {
            return self.dupliquer_tous();
        }
        if self.projet().scenes.iter().any(|s| s.id == id) && self.projet().element(id).is_none() {
            return self.poser_scene(id);
        }
        let neuf = self.agir(Action::Dupliquer { id });
        self.choisir(neuf);
    }

    pub fn ajouter_titre(&mut self, style: StyleTitre) {
        self.ajouter_titre_a(style, self.position);
    }

    pub fn ajouter_titre_a(&mut self, style: StyleTitre, debut: Images) {
        if self.projet().duree() == 0 {
            return self.dire("Importez d'abord une vidéo ou une image.");
        }
        let id = self.agir(Action::AjouterTitre { debut, texte: "Votre titre".into(), style });
        self.choisir(id);
        self.texte.focused = true;
        // Montre le titre une fois son arrivée finie.
        self.aller(debut + 24);
    }

    // ---- fichiers

    pub fn demander_fichiers(&mut self, piste: Piste, tx: &mut Tx) {
        let filtres = match piste {
            Piste::Video => vec![("Vidéos, images et sons".to_owned(), [Genre::Video, Genre::Image, Genre::Son].map(extensions).concat())],
            Piste::Motion => vec![("Photos".to_owned(), extensions(Genre::Image))],
            _ => vec![("Sons".to_owned(), extensions(Genre::Son))],
        };
        let o = FileDialogOptions { title: "Importer".into(), filters: filtres, ..Default::default() };
        tx.open_files(o, move |s: &mut Self, r, _| match r {
            Ok(Some(f)) => s.importer_sur(&f, piste),
            Ok(None) => {}
            Err(e) => {
                dossier::noter(&format!("fenêtre d'import : {e}"));
                s.dire("La fenêtre n'a pas pu s'ouvrir. Glissez vos fichiers directement dans Studio.");
            }
        });
    }

    pub fn importer(&mut self, fichiers: &[PathBuf]) {
        self.importer_sur(fichiers, Piste::Video);
    }

    pub fn poser(&mut self, media: Id, piste: Piste) {
        let debut = if piste == Piste::Video { 0 } else { self.position };
        let id = self.agir(Action::Poser { media, debut, piste });
        self.montrer_l_arrivee(id);
    }

    fn recevoir(&mut self, f: Fait) {
        match f {
            Fait::Importe(n, f, r) => self.import_recu(n, f, r),
            Fait::Range(film, f, r) => self.import_range(film, &f, r),
            Fait::Retrouve(film, r) => self.fichiers_retrouves(&film, r),
            Fait::Present(f, la) => self.fichier_present(f, la),
            Fait::Vignette(f, rang, v) => self.vignette_recue(f, rang, v),
            Fait::CopieAFaire(f) => self.fichiers.entry(f).or_default().copie = Copie::EnCours(0.0),
            Fait::Vignettes(f, v) => {
                self.fichiers.entry(f).or_default().vignettes = v.into_iter().map(vignette).collect();
            }
            Fait::Volumes(f, v) => self.fichiers.entry(f).or_default().volumes = v,
            Fait::Copie(f, copie) => {
                self.fichiers.entry(f.clone()).or_default().copie = if copie.is_some() { Copie::Prete } else { Copie::Ratee };
                if let Some(c) = copie {
                    self.copies.lock().expect("jamais empoisonné").insert(f, c);
                }
            }
            Fait::Miniature(nom, duree, (l, h), rgba) => {
                self.miniatures.insert(nom, Miniature { image: Pixels::from_rgba(l, h, rgba), duree });
            }
            Fait::Demande(d) => self.servir(d),
            Fait::Paroles(film, r) => self.paroles_recues(&film, r),
            Fait::Modele(r) => self.modele_recu(r),
            Fait::Place(octets) => self.confort.place = Some(octets),
            Fait::Sons(r) => self.son_recu(r),
            Fait::Ia(n) => self.ia_recue(n),
            Fait::Plugin(id, d, film, r) => self.plugin_a_repondu(id, d, film, r),
            Fait::Catalogue(n) => self.catalogue_recu(n),
            Fait::Scene(sujet, e, taille, rgba) => self.vignette_de_scene(sujet, e, taille, rgba),
            Fait::MiseAJour(p) => {
                self.annoncer(format!("La version {} est prête. Elle s'installera quand vous fermerez Studio.", p.version));
                self.maj = Some(p);
            }
            Fait::VersionDisponible(v) => {
                self.annoncer(format!("La version {v} de Studio existe. Pour la télécharger, ouvrez les paramètres."));
                self.version_disponible = Some(v);
            }
            Fait::Exporte(f, r) => {
                self.fenetre = match r {
                    Ok(true) => Some(Fenetre::Fini(f)),
                    Ok(false) => None,
                    Err(e) => {
                        dossier::noter(&format!("export raté : {e}"));
                        self.dire(e);
                        None
                    }
                };
            }
        }
    }

    /// Pose un son prêt sur la piste Sons. Un fichier déjà dans le film n'y entre pas deux fois.
    pub fn poser_son(&mut self, chemin: PathBuf, duree: Images, debut: Images) -> Option<Id> {
        let premier = self.projet().duree() == 0;
        let deja = self.projet().medias.iter().find(|m| m.chemin == chemin).map(|m| m.id);
        let id = self.agir(match deja {
            Some(media) => Action::Poser { media, debut, piste: Piste::Sons },
            None => bruitages::poser(chemin, duree, debut),
        });
        self.preparer_fichiers();
        if premier {
            self.voir_tout();
        }
        id
    }

    // ---- lecture

    /// L'aperçu lit la copie légère dès qu'elle est prête.
    fn ou(&self) -> Ou {
        let copies = self.copies.clone();
        Arc::new(move |m| copies.lock().expect("jamais empoisonné").get(&m.chemin).unwrap_or(&m.chemin).clone())
    }

    pub fn jouer(&mut self, oui: bool) {
        (self.lecture, self.fin_revue, self.retour, self.reprise) = (None, None, None, None);
        let (debut, fin) = self.limites();
        let commence = !self.joue;
        self.joue = oui && fin > debut;
        if self.joue {
            self.sons.arreter();
            if self.position + 1 >= fin || self.position < debut {
                self.position = debut;
            }
            if commence {
                self.amener(self.position);
            }
            if let Some(f) = &self.fixe {
                f.taire();
            }
            let (i, c) = (self.image.clone(), self.compteurs.clone());
            self.lecture = Some(Lecture::lancer(self.a_l_ecran(), self.ou(), self.position, i, c, self.reveil.clone()));
            if self.page == Page::Motion {
                self.fin_revue = Some(fin - 1);
            }
        }
    }

    /// Ce que l'aperçu montre : tout le film, ou la scène seule.
    pub fn a_l_ecran(&self) -> Arc<Projet> {
        if self.page == Page::Motion
            && let Some(seule) = crate::scenes::seule(self.vu(), self.scene)
        {
            return seule;
        }
        let mut p = self.vu().clone();
        if self.page == Page::Motion {
            p.coupees.retain(|c| *c != Piste::Motion);
            if !self.derriere {
                p.coupees.extend([Piste::Titres, Piste::Video, Piste::Sons, Piste::Musique]);
                p.calques.retain(|c| Some(c.scene) == self.scene);
            }
        }
        Arc::new(p)
    }

    pub fn montrer(&mut self) {
        self.a_montrer = true;
    }

    /// Début et fin de ce que la page montre : le film, ou la scène ouverte.
    pub fn limites(&self) -> (Images, Images) {
        match self.scene.filter(|_| self.page == Page::Motion) {
            Some(s) => {
                let (d, l) = self.projet().bornes(s);
                (d, d + l)
            }
            None => (0, self.vu().duree()),
        }
    }

    /// Place la tête de lecture, et la garde en vue.
    pub fn aller(&mut self, image: Images) {
        self.placer(image);
        self.amener(self.position);
    }

    fn placer(&mut self, image: Images) {
        let (debut, fin) = self.limites();
        self.suspendre();
        self.position = image.clamp(debut, fin.saturating_sub(1).max(debut));
        self.montrer();
    }

    // ---- timeline

    /// Moment du film au bord gauche de la timeline, sans défiler.
    fn origine(&self) -> Images {
        self.scene.filter(|_| self.page == Page::Motion).map_or(0, |s| self.projet().bornes(s).0)
    }

    pub fn x(&self, t: Images) -> f32 {
        (t as f32 - self.origine() as f32) * self.echelle - self.defile
    }

    pub fn image_a(&self, x: f32) -> Images {
        self.origine() + ((x + self.defile) / self.echelle).round().max(0.0) as Images
    }

    /// Début et durée d'un élément, en tenant compte de ce qu'on est en train de glisser.
    pub fn place(&self, id: Id, debut: Images, duree: Images) -> (Images, Images) {
        let Some(g) = self.glisse.filter(|g| g.id == id || g.prise == Prise::Milieu && self.est_choisi(id)) else { return (debut, duree) };
        let plus = |a: Images, e: i64| (i64::from(a) + e).max(0) as Images;
        match g.prise {
            Prise::Milieu => (plus(debut, g.ecart), duree),
            Prise::Gauche => (plus(debut, g.ecart), plus(duree, -g.ecart)),
            Prise::Droite => (debut, plus(duree, g.ecart)),
        }
    }

    /// Là où finit, pour l'instant, ce que la souris tient.
    pub fn fin_tenue(&self) -> Option<Images> {
        let id = self.glisse?.id;
        let (d, l) = self.mesures(id).map(|(d, l, ..)| self.place(id, d, l))?;
        Some(d + l)
    }

    /// (début, durée, déjà caché à gauche, durée totale du fichier, suit la file des clips), en images du film.
    pub fn mesures(&self, id: Id) -> Option<(Images, Images, Images, Images, bool)> {
        let p = self.projet();
        let total = |m: Id| p.media(m).map_or(0, |m| if m.genre == Genre::Image { TRES_LONG } else { m.duree });
        p.clips_places().find(|(_, c)| c.id == id).map(|(d, c)| {
            let cache = c.du_film(c.depuis.into()) as Images;
            let reste = p.media(c.media).filter(|m| m.genre != Genre::Image).map_or(TRES_LONG, |m| cache + c.duree_max(m));
            (d, c.duree, cache, reste, true)
        })
            .or_else(|| p.titres.iter().find(|t| t.id == id).map(|t| (t.debut, t.duree, t.debut, TRES_LONG, false)))
            .or_else(|| p.calques.iter().find(|c| c.id == id).map(|c| (c.debut, c.duree, c.debut, TRES_LONG, false)))
            .or_else(|| p.scenes.iter().find(|s| s.id == id).map(|s| {
                let (d, l) = p.bornes(s.id);
                (d, l, d, TRES_LONG, false)
            }))
            .or_else(|| p.musiques.iter().find(|m| m.id == id).map(|m| (m.debut, m.duree, m.depuis, total(m.media), false)))
    }

    /// Première image du fichier montrée par ce morceau, si son début bouge de `ecart` images du film.
    pub fn depuis_decale(&self, id: Id, ecart: i64) -> Images {
        let p = self.projet();
        let clip = p.clips.iter().find(|c| c.id == id).map(|c| c.depuis_decale(ecart));
        let son = || p.musiques.iter().find(|m| m.id == id).map(|m| (i64::from(m.depuis) + ecart).max(0) as Images);
        clip.or_else(son).unwrap_or(0)
    }

    /// Moments où on peut se coller dans la timeline ouverte : bords et losanges, sauf ceux de `sauf`.
    pub fn reperes(&self, sauf: Option<Id>) -> Vec<Images> {
        let p = self.projet();
        let bouts = |d: Images, l: Images| [d, d + l];
        // Ce qui bouge ensemble ne se colle pas à soi-même.
        let autre = |id: Id| Some(id) != sauf && (sauf.is_none() || !self.est_choisi(id));
        let mut r = vec![0];
        // On ne se colle pas à ce qu'on ne voit pas : film caché, ou scène qui n'est pas dans le montage.
        let seule = self.page == Page::Motion && (!self.derriere || self.scene.is_some_and(|s| p.est_rangee(s)));
        r.extend(p.clips_places().filter(|(_, c)| !seule && autre(c.id)).flat_map(|(d, c)| bouts(d, c.duree)));
        if self.page == Page::Motion {
            let (d, f) = self.limites();
            r.extend([d, f]);
            for c in p.calques.iter().filter(|c| Some(c.scene) == self.scene && autre(c.id)) {
                r.extend(bouts(c.debut, c.duree));
                r.extend(c.moments().map(|t| c.debut + t));
            }
        } else {
            r.extend(p.scenes_posees().filter(|s| autre(s.id)).flat_map(|s| { let (d, l) = p.bornes(s.id); bouts(d, l) }));
            r.extend(p.titres.iter().filter(|t| autre(t.id)).flat_map(|t| bouts(t.debut, t.duree)));
            r.extend(p.musiques.iter().filter(|m| autre(m.id)).flat_map(|m| bouts(m.debut, m.duree)));
        }
        r
    }

    /// Le repère tout près de cette image, si l'aimant est activé.
    pub fn repere_pres(&self, t: Images, reperes: impl IntoIterator<Item = Images>) -> Option<Images> {
        let loin = |r: &Images| r.abs_diff(t);
        reperes.into_iter().min_by_key(loin).filter(|r| self.aimant && loin(r) as f32 * self.echelle < AIMANT_PX)
    }

    /// Tire la tête de lecture : elle se colle aussi.
    pub fn tirer_la_tete(&mut self, x: f32) {
        let t = self.image_a(x.clamp(0.0, self.largeur.get()));
        self.placer(self.repere_pres(t, self.reperes(None)).unwrap_or(t));
    }

    /// Souris déplacée de `points` depuis la prise.
    pub fn glisser(&mut self, points: f32) {
        let Some(g) = self.glisse else { return };
        let Some((debut, duree, depuis, total, file)) = self.mesures(g.id) else { return };
        let mut e = (points / self.echelle).round() as i64;
        self.guide = None;
        // Dans la file des clips, déplacer change l'ordre : rien à coller.
        if self.aimant && !(file && g.prise == Prise::Milieu) {
            let bord = i64::from(if g.prise == Prise::Droite { debut + duree } else { debut });
            let bords: &[i64] = if g.prise == Prise::Milieu { &[bord, bord + i64::from(duree)] } else { &[bord] };
            let proche = self.reperes(Some(g.id)).into_iter().chain([self.position])
                .flat_map(|r| bords.iter().map(move |b| (i64::from(r) - b, r)))
                .filter(|x| x.0 != 0)
                .min_by_key(|x| (x.0 - e).abs());
            if let Some((x, r)) = proche.filter(|x| (x.0 - e).abs() as f32 * self.echelle < AIMANT_PX) {
                (e, self.guide) = (x, Some(r));
            }
        }
        let i = i64::from;
        let ecart = match g.prise {
            Prise::Milieu => e.max(-i(self.premier_tenu(g.id).unwrap_or(debut))),
            // Un clip suit la file : son début dans le film ne limite pas ce qu'on peut lui rendre.
            Prise::Gauche => e.clamp(-if file { i(depuis) } else { i(depuis).min(i(debut)) }, i(duree) - i(DUREE_MIN)),
            Prise::Droite if total == TRES_LONG => e.clamp(i(DUREE_MIN) - i(duree), i(TRES_LONG) - i(duree)),
            Prise::Droite => e.clamp(i(DUREE_MIN) - i(duree), (i(total) - i(depuis) - i(duree)).max(0)),
        };
        if ecart != e {
            self.guide = None;
        }
        self.glisse = Some(Glisse { ecart, ..g });
        if file && g.prise != Prise::Milieu {
            // L'aperçu montre le bord qu'on tire.
            self.montrer();
        }
    }

    pub fn lacher(&mut self, annule: bool) {
        self.guide = None;
        let Some(g) = self.glisse else { return };
        let m = self.mesures(g.id);
        let place = m.map(|(d, l, ..)| self.place(g.id, d, l));
        self.glisse = None;
        if g.prise != Prise::Milieu {
            self.montrer();
        }
        let (Some((.., file)), Some((debut, duree))) = (m, place) else { return };
        if annule || g.ecart == 0 {
            return self.recadrer();
        }
        let id = g.id;
        if g.prise == Prise::Milieu {
            return self.deplacer_tenus(g);
        }
        if self.titre_choisi().is_some() {
            self.modifier_titre("place", |t| (t.debut, t.duree) = (debut, duree));
            self.film.finir();
            return;
        }
        if self.calque_choisi().is_some_and(|c| c.id == id) {
            // Tiré par un bord, ses losanges gardent leur moment dans le film : leur numéro change.
            self.modifier_calque("place", |c| c.rogner(debut, duree));
            (self.motion.cle, self.motion.teinte) = (None, None);
            self.film.finir();
            return;
        }
        match g.prise {
            _ if self.projet().scenes.iter().any(|s| s.id == id) => {
                self.agir(Action::EtirerScene { id, duree });
            }
            Prise::Milieu => {}
            Prise::Droite => _ = self.agir(Action::Rogner { id, depuis: self.depuis_decale(id, 0), duree }),
            Prise::Gauche => {
                let depuis = self.depuis_decale(id, g.ecart);
                self.ajuster(id, "bord", Action::Rogner { id, depuis, duree });
                if !file {
                    self.ajuster(id, "bord", Action::Deplacer { id, debut });
                }
                self.film.finir();
            }
        }
    }

    // ---- export

    pub fn choisir_sortie(&mut self, tx: &mut Tx) {
        let manque = self.projet().medias_utiles().find(|m| !m.chemin.is_file()).map(|m| (nom(&m.chemin), m.genre == Genre::Son));
        if let Some((n, son)) = manque {
            self.fenetre = None;
            // Là où se trouve le bouton « Retrouver ».
            self.ouvrir_page(Page::Montage);
            self.onglet = if son { Onglet::Sons } else { Onglet::Medias };
            self.preparer_fichiers();
            return self.dire(format!("Il manque le fichier {n}. À gauche, cliquez sur « Retrouver », ou supprimez ses morceaux du film."));
        }
        let o = FileDialogOptions {
            title: "Enregistrer la vidéo".into(),
            directory: self.gouts.videos.clone().filter(|d| d.is_dir()),
            file_name: Some(format!("{}.mp4", self.nom)),
            filters: vec![("Vidéo MP4".into(), vec!["mp4".into()])],
            ..Default::default()
        };
        tx.save_file(o, |s: &mut Self, r, _| match r {
            Ok(Some(f)) => s.exporter(f.with_extension("mp4")),
            Ok(None) => {}
            Err(e) => {
                dossier::noter(&format!("fenêtre d'export : {e}"));
                s.confort.erreur = Some("La fenêtre d'enregistrement n'a pas pu s'ouvrir. Réessayez.".into());
            }
        });
    }

    fn exporter(&mut self, sortie: PathBuf) {
        // Écrire par-dessus un fichier du film le détruirait.
        if film::sert_dans_le_film(self.projet(), &sortie) {
            self.confort.erreur = Some("Choisissez un autre nom : ce fichier sert dans votre film.".into());
            return;
        }
        self.jouer(false);
        self.suivi = Arc::default();
        self.export_prevenu = false;
        self.ouvrir_fenetre(Fenetre::EnCours);
        if let Some(t) = &self.travaux {
            let (l, h) = self.projet().format.taille_export();
            let taille = if self.leger { (l * 2 / 3, h * 2 / 3) } else { (l, h) };
            t.exporter(self.projet().clone(), taille, sortie, self.suivi.clone());
        }
    }

    pub fn installer_maj(&mut self) {
        let (Some(p), Some(programme)) = (self.maj.take(), dossier::programme()) else { return };
        // Ce mot reste si l'installation échoue ou si le PC s'éteint : le prochain démarrage le dira.
        let en_cours = dossier::maj_en_cours();
        let _ = std::fs::write(&en_cours, &p.version);
        match maj::installer(&p, &programme) {
            Ok(()) => {
                let _ = std::fs::remove_file(en_cours);
                dossier::noter(&format!("version {} installée", p.version));
            }
            Err(e) => dossier::noter(&format!("mise à jour non installée : {e}")),
        }
    }

    pub fn arreter_export(&mut self) {
        self.suivi.annuler.store(true, Ordering::Relaxed);
    }

    pub fn diagnostic(&mut self, tx: &mut Tx) {
        let performances = {
            let mut charge = self.charge.lock().expect("jamais empoisonné");
            charge.relever(false);
            format!("{}\nFenêtre : {}\n{:#}", charge.pc(), self.ecran.borrow(), self.compteurs.rapport(&charge, None))
        };
        let r = dossier::diagnostic(&performances);
        match r.map(|f| tx.reveal_path(&f)) {
            Ok(Ok(())) => self.annoncer("Le fichier « diagnostic-studio » est prêt. Rien n'a été envoyé : joignez-le à un message."),
            _ => self.dire(format!("Le diagnostic est dans le dossier {}", dossier::donnees().display())),
        }
        self.fenetre = None;
    }

    // ---- à chaque image de la fenêtre

    /// Rend vrai si la vue doit être refaite. Pendant la lecture, seules l'image, la tête et le
    /// temps bougent : la vue reste telle quelle.
    pub fn battre(&mut self, t: f64, tx: &mut Tx) -> bool {
        let mut change = false;
        while let Some(f) = self.travaux.as_ref().and_then(Travaux::fait) {
            self.recevoir(f);
            change = true;
        }
        change |= crate::maintenir::battre(self, t, tx);
        change |= crate::motion::apercu::battre(self, t, tx);
        if self.compteurs.son_en_panne() != self.sans_son {
            self.sans_son = !self.sans_son;
            change = true;
        }
        if let Some(r) = &mut self.reprise {
            let quand = *r.quand.get_or_insert(t + CALME);
            if t < quand {
                tx.wake_after(Duration::from_secs_f64(quand - t));
            } else if let Some(r) = self.reprise.take() {
                self.reprendre_la_lecture(r);
                change = true;
            }
        }
        if self.joue
            && let Some((p, finie)) = self.lecture.as_ref().map(|l| (l.position(), l.finie()))
        {
            // Qui regarde ailleurs pendant la lecture n'est pas ramené de force.
            let suivie = self.tete_visible();
            self.position = p;
            if suivie && self.amener(p) {
                change = true;
            }
            if finie || self.fin_revue.is_some_and(|f| p >= f) {
                let retour = self.retour;
                self.jouer(false);
                if let Some(r) = retour {
                    self.aller(r);
                }
                change = true;
            }
        }
        if self.a_montrer && !self.joue
            && let Some(f) = &self.fixe
        {
            self.a_montrer = false;
            let (film, image) = self.image_du_bord().unwrap_or_else(|| (self.a_l_ecran(), self.position));
            f.montrer(film, self.ou(), image);
        }
        let ici = self.position.saturating_sub(self.limites().0);
        let x = self.x(self.position);
        self.tete.snap([if x < -1.0 { -9999.0 } else { x }, 0.0]);
        self.temps.set_instant(temps(ici, true));
        self.temps_court.set_instant(temps(ici, false));

        // Une seconde sans changement, et le film est enregistré.
        if self.a_enregistrer {
            let quand = *self.enregistrer_a.get_or_insert(t + 1.0);
            if t >= quand {
                if !self.enregistrer() {
                    self.enregistrer_a = Some(t + 10.0);
                    tx.wake_after(Duration::from_secs(10));
                }
                change = true;
            } else {
                tx.wake_after(Duration::from_secs_f64(quand - t));
            }
        }
        if self.fenetre == Some(Fenetre::EnCours) || self.fenetre == Some(Fenetre::Parole) && self.ecoute.occupe() {
            tx.wake_after(Duration::from_millis(250));
            change = true;
        }
        change |= self.battre_confort(t, tx);
        change |= self.ia.battre(tx);
        self.suivre_la_reserve();
        self.plugins_battre(t, tx);
        self.mesurer(t, tx);
        change
    }

    fn mesurer(&mut self, t: f64, tx: &mut Tx) {
        if self.essai.is_none() {
            return;
        }
        tx.wake_after(Duration::from_millis(250));
        if self.essai.as_ref().is_none_or(|(duree, _)| t < *duree) {
            return;
        }
        // La lecture est mesurée. Reste à se déplacer à l'arrêt : pas à pas, en arrière, puis de saut en saut.
        self.jouer(false);
        let (n, quand) = self.pas_d_essai;
        if n < 24 {
            if t >= quand {
                self.pas_d_essai = (n + 1, t + 0.25);
                self.aller(match n {
                    0..8 => 60 + n,
                    8..16 => 60 - (n - 8),
                    _ => n * 7919 % self.projet().duree().max(1),
                });
            }
            return;
        }
        if let Some((_, rapport)) = self.essai.take() {
            let r = self.compteurs.rapport(&self.charge.lock().expect("jamais empoisonné"), self.message.as_deref());
            if let Err(e) = std::fs::write(rapport, format!("{r:#}")) {
                eprintln!("rapport non écrit : {e}");
            }
            tx.quit();
        }
    }
}

pub fn nom(f: &Path) -> String {
    f.file_stem().map_or_else(|| "Sans nom".into(), |n| n.to_string_lossy().into_owned())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// À appeler avant tout `Etat::nouveau` : les essais ne touchent jamais aux vrais films.
    /// Pris par les essais qui créent ou comptent des films : ils partagent le même dossier.
    pub static FILMS: Mutex<()> = Mutex::new(());

    pub fn dossier_d_essai() -> PathBuf {
        static D: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        D.get_or_init(|| {
            let d = std::env::temp_dir().join(format!("studio-etat-{}", std::process::id()));
            std::fs::create_dir_all(d.join("films")).unwrap();
            // SAFETY: une seule fois, et avant que quiconque lise l'environnement.
            unsafe { std::env::set_var("STUDIO_DONNEES", &d) };
            d
        }).clone()
    }

    impl Etat {
        fn renommer_en(&mut self, nom: &str) {
            self.texte = TextEdit::new(nom.to_owned());
            self.renommer();
        }
    }

    #[test]
    fn un_film_abime_ou_un_disque_en_panne_ne_perd_rien() {
        let _films = FILMS.lock().unwrap_or_else(|e| e.into_inner());
        let d = dossier_d_essai();
        let abime = d.join("films/Film 1.json");
        std::fs::write(&abime, "{ coupé en plein mil").unwrap();
        let mut s = Etat::nouveau(Arc::default());
        s.demarrer(Arc::new(|| {}));
        assert!(s.accueil && s.films == ["Film 1"]);
        s.ouvrir("Film 1");
        assert!(s.accueil && s.message.is_some(), "le problème est dit");
        s.nouveau_film(Format::Paysage, Page::Montage);
        assert!(!s.accueil && s.nom == "Film 2");
        s.agir(Action::ChangerFormat { format: Format::Portrait });
        assert!(s.enregistrer() && s.enregistre());
        assert_eq!(std::fs::read_to_string(&abime).unwrap(), "{ coupé en plein mil");
        assert_eq!(dossier::ouvrir("Film 2").unwrap().format, Format::Portrait);

        // Pendant que Studio tient le film, un autre programme passe par lui.
        let film = dossier::chemin("Film 2");
        assert!(Verrou::prendre(&film).unwrap().is_none());
        let agent = std::thread::spawn({
            let film = film.clone();
            move || partage::agir(&film, vec![Action::AjouterCalque { debut: 0, forme: projet::Forme::Texte, scene: None, media: None }], Duration::from_secs(20))
        });
        let demande = loop {
            match s.travaux.as_ref().unwrap().fait() {
                Some(Fait::Demande(d)) => break d,
                _ => std::thread::sleep(Duration::from_millis(10)),
            }
        };
        s.servir(demande);
        assert_eq!(agent.join().unwrap().unwrap(), [Some(1)]);
        assert_eq!(dossier::ouvrir("Film 2").unwrap().calques.len(), 1, "déjà enregistré");
        s.annuler();
        assert!(s.projet().calques.is_empty());

        // Un dossier à la place du fichier de passage : l'écriture échoue, comme sur un disque plein.
        let panne = film.with_extension("nouveau");
        std::fs::create_dir(&panne).unwrap();
        s.agir(Action::ChangerFormat { format: Format::Paysage });
        assert!(!s.enregistrer() && !s.enregistre(), "il reste à enregistrer");
        s.nouveau_film(Format::Paysage, Page::Montage);
        assert_eq!(s.nom, "Film 2", "on ne quitte pas un film non enregistré");
        assert!(!s.peut_fermer() && s.peut_fermer(), "prévenu, puis on peut quitter");
        s.agir(Action::ChangerFormat { format: Format::Portrait });
        assert!(!s.peut_fermer(), "un nouveau travail : prévenu à nouveau");
        std::fs::remove_dir(&panne).unwrap();
        assert!(s.peut_fermer());
        std::fs::create_dir(&panne).unwrap();
        s.agir(Action::ChangerFormat { format: Format::Paysage });
        assert!(!s.peut_fermer(), "le disque se remplit une seconde fois");
        std::fs::remove_dir(&panne).unwrap();
        assert!(s.enregistrer());

        // Un autre nom : jamais celui d'un autre film, ni un nom interdit.
        for (nom, bon) in [("Film 1", false), ("a/b", false), (" ", false), ("Vacances d'été", true)] {
            s.renommer_en(nom);
            assert_eq!(s.nom == nom, bon, "{nom}");
        }
        assert!(!film.exists() && dossier::ouvrir("Vacances d'été").is_ok());
        assert!(Verrou::prendre(&dossier::chemin("Vacances d'été")).unwrap().is_none(), "toujours tenu");

        // Une version gardée suit le film. Y revenir garde d'abord l'état d'avant, et s'annule.
        s.garder_version();
        assert_eq!(s.confort.versions.len(), 1, "{:?}", s.confort.erreur);
        s.agir(Action::ChangerFormat { format: Format::Portrait });
        s.revenir_a(&s.confort.versions[0].clone());
        assert!(s.projet().format == Format::Paysage && s.enregistre() && s.confort.versions.len() == 2);
        assert_eq!(s.confort.versions[0].lire().unwrap().format, Format::Portrait);
        s.annuler();
        assert!(s.projet().format == Format::Portrait);
        s.revenir_a(&s.confort.versions[1].clone());
        assert_eq!(s.confort.versions.len(), 2, "le même état n'est pas gardé deux fois");
        // Une version illisible, ou le disque plein : le film ouvert ne bouge pas.
        let abimee = partage::versions::Version { fichier: abime.clone(), quand: 0, nom: String::new() };
        s.revenir_a(&abimee);
        assert!(s.confort.erreur.take().is_some() && s.projet().format == Format::Paysage);
        s.rouvrir(&s.confort.versions[0].clone());
        assert_eq!((s.nom.as_str(), s.projet().format), ("Vacances d'été (copie)", Format::Portrait));
        s.ouvrir("Vacances d'été");
        s.renommer_en("Vacances");
        assert_eq!((s.nom.as_str(), partage::versions::liste("Vacances").len()), ("Vacances", 2));
        s.renommer_en("Vacances d'été");

        s.jeter("Vacances d'été");
        assert!(s.message.is_some() && dossier::chemin("Vacances d'été").exists(), "un film ouvert ne se supprime pas");
        s.aller_a_l_accueil();
        s.jeter("Vacances d'été");
        assert!(!s.films.contains(&"Vacances d'été".into()) && s.jete.is_some());
        assert!(partage::versions::liste("Vacances d'été").is_empty());
        s.reprendre();
        assert_eq!(partage::versions::liste("Vacances d'été").len(), 2);
        s.dupliquer_film("Vacances d'été");
        assert!(s.films.contains(&"Vacances d'été (copie 2)".into()), "{:?}", s.films);
        assert!(s.films.contains(&"Vacances d'été".into()) && dossier::ouvrir("Vacances d'été").is_ok());
        let g = Gouts { gauche: 333.0, droite: 300.0, bas: 1.5, sombre: false, comme_le_pc: true, vertical: true, leger: true, videos: Some(d.join("mes vidéos")), calme: true, aimant: false };
        g.garder();
        assert_eq!(Gouts::lire(), g);
        // Un fichier d'avant les paramètres garde ce qu'il sait, le reste est normal.
        std::fs::write(d.join("gouts.json"), r#"{"gauche":300,"sombre":false}"#).unwrap();
        assert_eq!(Gouts::lire(), Gouts { gauche: 300.0, sombre: false, ..Gouts::NORMAUX });

        // Un réglage pendant la lecture la met en pause, puis elle repart.
        s.ouvrir("Vacances d'été");
        let id = s.agir(Action::AjouterTitre { debut: 0, texte: "a".into(), style: StyleTitre::Simple }).unwrap();
        s.jouer(true);
        s.ajuster(id, "début", Action::Deplacer { id, debut: 5 });
        assert!(!s.joue && s.reprise.is_some() && s.en_lecture());
        // Pendant cette courte pause, Espace arrête pour de bon.
        s.jouer(!s.en_lecture());
        assert!(!s.en_lecture());
        s.jouer(true);
        s.ajuster(id, "début", Action::Deplacer { id, debut: 6 });
        let r = s.reprise.take().unwrap();
        s.reprendre_la_lecture(r);
        assert!(s.joue && s.reprise.is_none());
        s.jouer(false);

        // Un import lent arrive dans le film et sur la piste d'où il est parti.
        s.importer_sur(&["vagues.wav".into()], Piste::Sons);
        let n = s.numero_import;
        s.aller_a_l_accueil();
        let son = Action::Importer { chemin: "vagues.wav".into(), genre: Genre::Son, duree: 60, a_du_son: true, bruitage: None, proportion: 0.0, calque: None };
        s.import_recu(n, "vagues.wav".into(), Ok(son));
        loop {
            match s.travaux.as_ref().unwrap().fait() {
                Some(Fait::Range(film, _, r)) => break assert_eq!((film.as_str(), r), ("Vacances d'été", Ok(()))),
                _ => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        let p = dossier::ouvrir("Vacances d'été").unwrap();
        assert_eq!((p.musiques.len(), p.musiques[0].piste), (1, Piste::Sons));

        assert!(Verrou::prendre(&dossier::chemin("Vacances d'été")).unwrap().is_some(), "rendu");
        drop(s);
        // Sous Windows, le dossier peut être lu à cet instant : il est temporaire de toute façon.
        let _ = std::fs::remove_dir_all(d);
    }
}
