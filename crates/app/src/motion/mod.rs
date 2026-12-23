//! La page Motion : une scène à la fois, faite de calques dont les réglages changent avec le temps.

pub mod apercu;
mod calques;
mod fiche;
mod matiere;
mod panneaux;

pub use calques::calques;
pub use fiche::fiche;
pub use panneaux::{gauche, onglets, tuile_effet};

use crate::etat::{Etat, Fenetre, Page};
use crate::theme::{Theme, aimanter, mot};
use projet::{Action, Calque, Effet, Format, Forme, Id, Images, Moment, Passage, Piste, Propriete, Vue};
use rendu::Moteur;
use rune::{Color, Cursor, Cx, Drag, El, Phase, Shape, Tx, el, row};
use std::cell::{Cell, RefCell};

const POIGNEE: f32 = 12.0;
/// Distance entre le bord du calque et la poignée qui tourne.
const TIGE: f32 = 28.0;
/// À cette distance d'un point d'ancrage, en points, un calque s'y colle.
const COLLE: f32 = 8.0;
/// Images montrées avant et après un effet qu'on revoit.
const AUTOUR: Images = 12;

pub struct Motion {
    /// Image clé choisie : son réglage, et son moment depuis le début du calque.
    pub cle: Option<(Propriete, Images)>,
    /// Où la souris emmène cette image clé.
    vers: Option<Images>,
    geste: Option<Geste>,
    /// Où le calque tenu vient de se coller, en part de la largeur et de la hauteur.
    guides: [Option<f64>; 2],
    /// Losange de couleur choisi, et son moment quand on l'attrape.
    pub teinte: Option<usize>,
    teinte_de: Images,
    pub moment: Moment,
    /// La fiche montre l'onglet Animation, sinon les réglages.
    pub animation: bool,
    pub apercu: apercu::Apercu,
    /// Le PC demande moins d'animations.
    pub calme: Cell<bool>,
    /// Le nom qu'on tape dans la petite fenêtre.
    pub nom: rune::TextEdit,
    /// Ce que change la palette de la fiche.
    pub cible: matiere::Cible,
    /// Montre toutes les animations d'un titre.
    pub tous: bool,
    /// Poignée de la courbe tenue à la souris : la première ou la seconde.
    seconde: Option<bool>,
    /// Où était la tête de lecture du montage en le quittant.
    pub montage: Images,
    /// Mesure les textes, pour le cadre de sélection. Créé au premier besoin.
    moteur: RefCell<Option<(Format, Moteur)>>,
}

impl Default for Motion {
    fn default() -> Self {
        Self { cle: None, vers: None, geste: None, guides: [None; 2], teinte: None, teinte_de: 0, moment: Moment::Entree, animation: false, apercu: Default::default(), calme: Cell::new(false), nom: Default::default(), cible: Default::default(), tous: false, seconde: None, montage: 0, moteur: RefCell::default() }
    }
}

/// Ce que la souris tient sur l'image, avec les valeurs de départ.
#[derive(Clone, Copy)]
enum Quoi {
    Deplacer { x: f64, y: f64 },
    /// Taille, et distance au centre.
    Agrandir { taille: f64, distance: f32 },
    /// Largeur, et distance au centre le long du calque.
    Elargir { large: f64, distance: f32 },
    /// Taille, largeur, et distance au centre en travers du calque.
    Allonger { taille: f64, large: f64, distance: f32 },
    Tourner { rotation: f64, angle: f32 },
}

#[derive(Clone, Copy)]
struct Geste {
    quoi: Quoi,
    bouge: bool,
    /// Moitiés de la largeur et de la hauteur du calque, en points, au départ.
    demi: [f32; 2],
}

/// La souris sur l'image, dans une zone de `w` sur `h` points.
#[derive(Clone, Copy)]
pub struct Souris {
    pub phase: Phase,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub dx: f32,
    pub dy: f32,
    pub annule: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Poignee {
    Coin,
    Cote,
    Hauteur,
    Tourne,
}

fn nom(p: Propriete) -> &'static str {
    match p {
        Propriete::X => "Position X",
        Propriete::Y => "Position Y",
        Propriete::Taille => "Taille",
        Propriete::Largeur => "Étirement",
        Propriete::Rotation => "Rotation",
        Propriete::Opacite => "Opacité",
        Propriete::Profondeur => "Distance",
    }
}

pub fn nom_calque(c: &Calque) -> &str {
    if !c.nom.is_empty() {
        return &c.nom;
    }
    match c.forme {
        Forme::Texte => c.texte.lines().next().filter(|t| !t.trim().is_empty()).unwrap_or("Texte"),
        Forme::Rond => "Rond",
        Forme::Carre => "Carré",
        Forme::Fond => "Fond",
        Forme::Triangle => "Triangle",
        Forme::Etoile => "Étoile",
        Forme::Fleche => "Flèche",
        Forme::Image => "Photo",
        Forme::Trait => "Trait",
        Forme::Anneau => "Anneau",
        Forme::Cadre => "Cadre",
        Forme::Coeur => "Cœur",
        Forme::Bulle => "Bulle",
        Forme::Hexagone => "Hexagone",
        Forme::Sourire => "Sourire",
        Forme::Feu => "Flamme",
        Forme::Eclair => "Éclair",
        Forme::Soleil => "Soleil",
        Forme::Couronne => "Couronne",
        Forme::Cloche => "Cloche",
        Forme::Coche => "Coche",
        Forme::Croix => "Croix",
        Forme::Etincelles => "Étincelles",
        Forme::Lueur => "Lueur",
        Forme::Camera => "Caméra",
    }
}

/// Sans image clé, le réglage vaut pour tout le calque ; sinon, on en pose une à ce moment.
fn mettre(c: &mut Calque, p: Propriete, t: Images, v: f64) {
    let l = p.limites();
    let v = v.clamp(*l.start(), *l.end());
    if c.valeur(p).cles.is_empty() { c.valeur_mut(p).base = v } else { c.poser_cle(p, t, v) }
}

fn cle_a(c: &Calque, p: Propriete, t: Images) -> Option<usize> {
    c.valeur(p).cles.iter().position(|k| k.t == f64::from(t))
}

fn oter_cle(c: &mut Calque, p: Propriete, t: Images) {
    let Some(i) = cle_a(c, p, t) else { return };
    let v = c.valeur_mut(p);
    let ote = v.cles.remove(i);
    // La dernière partie laisse sa valeur : le calque ne saute pas.
    if v.cles.is_empty() {
        v.base = ote.valeur;
    }
}

fn oter_couleur(c: &mut Calque, i: usize) {
    let otee = c.couleurs.remove(i);
    if c.couleurs.is_empty() {
        c.couleur = otee.couleur;
    }
}

impl Etat {
    pub fn ouvrir_page(&mut self, p: Page) {
        if p != self.page {
            self.jouer(false);
            // Rien ne reste choisi sur la page qu'on ne voit plus.
            self.choisir(None);
            self.noter_le_montage();
            if self.page == Page::Motion && self.scene.is_some_and(|s| self.projet().est_rangee(s)) {
                self.position = self.motion.montage;
            }
            self.page = p;
            if p == Page::Motion {
                // La scène sous la tête de lecture, sinon la dernière ouverte.
                self.scene = self.projet().scene_a(self.position).or(self.scene).or(self.projet().scenes_de_medias().first().map(|s| s.id));
            }
            if p == Page::Ia {
                self.ouvrir_ia();
            }
            self.voir_tout();
            self.aller(self.position);
            self.preparer_vignettes();
        }
    }

    fn noter_le_montage(&mut self) {
        if self.page != Page::Motion {
            self.motion.montage = self.position;
        }
    }

    pub fn ouvrir_scene(&mut self, id: Id) {
        self.jouer(false);
        self.choisir(None);
        self.noter_le_montage();
        (self.page, self.scene) = (Page::Motion, Some(id));
        self.voir_tout();
        // Une scène qui n'est pas dans le montage : au milieu, tout est en place.
        let (debut, fin) = self.limites();
        self.aller(if self.projet().est_rangee(id) { (debut + fin) / 2 } else { self.position });
    }

    /// Une scène porte tous ses calques : on demande avant.
    pub fn demander_supprimer_scene(&mut self, id: Id) {
        self.jouer(false);
        self.fenetre = Some(Fenetre::JeterScene(id));
    }

    pub fn supprimer_scene(&mut self, id: Id) {
        self.jouer(false);
        self.choisir(None);
        // Celle d'à côté prend sa place.
        let p = self.projet();
        let copies: Vec<_> = p.copies(id).map(|s| s.id).collect();
        let toutes: Vec<_> = p.scenes_de_medias().iter().map(|s| s.id).collect();
        let i = toutes.iter().position(|s| copies.contains(s)).unwrap_or(0);
        let voisine = toutes.get(i + 1).or(i.checked_sub(1).and_then(|i| toutes.get(i))).copied();
        self.agir_tous(copies.into_iter().map(|id| Action::Supprimer { id }).collect());
        match voisine {
            _ if self.page != Page::Motion => {}
            Some(v) => self.ouvrir_scene(v),
            None => self.voir_tout(),
        }
        self.annoncer("La scène est supprimée. « Annuler » la remet.");
    }

    pub fn dupliquer_scene(&mut self) {
        let Some(id) = self.scene else { return };
        let r = self.film.ajuster(id, "copie", Action::Dupliquer { id });
        if let Some(neuve) = self.apres(r, false) {
            // Sa copie arrive dans Médias, pas dans le montage.
            if !self.projet().est_rangee(neuve) {
                self.ajuster(id, "copie", Action::RangerScene { id: neuve });
            }
            self.film.finir();
            self.ouvrir_scene(neuve);
        }
    }

    pub fn nouvelle_scene(&mut self) {
        // Elle va dans Médias ; on la pose dans le montage quand elle est prête.
        if let Some(id) = self.agir(Action::CreerScene { nom: String::new(), calques: vec![], debut: None }) {
            self.ouvrir_scene(id);
        }
    }

    /// Ouvre la scène du calque choisi.
    pub fn suivre_la_scene(&mut self) {
        let avant = self.scene;
        self.scene = self.calque_choisi().map(|c| c.scene).or(avant);
        if avant != self.scene {
            self.voir_tout();
            self.aller(self.position);
        }
    }

    pub fn calque_choisi(&self) -> Option<&Calque> {
        let calque = self.projet().calques.iter().find(|c| Some(c.id) == self.choix);
        // Dans le montage, on choisit un élément par sa scène : c'est elle que montre la timeline.
        calque.or_else(|| self.projet().element(self.choix.filter(|_| self.page == Page::Montage)?))
    }

    /// Ce qu'on voit en ce moment et que la souris peut prendre sur l'image : les calques de la scène ouverte,
    /// ou les éléments posés sur le film.
    pub fn attrapables(&self) -> impl Iterator<Item = &Calque> {
        let p = self.projet();
        p.calques.iter().filter(move |c| {
            c.visible && c.forme != Forme::Camera && (c.debut..c.debut + c.duree).contains(&self.position)
                && if self.page == Page::Montage { p.active(Piste::Motion) && p.element(c.scene).is_some() } else { Some(c.scene) == self.scene }
        })
    }

    /// Le calque choisi, si son cadre a sa place sur l'image.
    fn calque_encadre(&self) -> Option<&Calque> {
        self.calque_choisi().filter(|c| c.forme != Forme::Camera && (self.page != Page::Montage || self.attrapables().any(|a| a.id == c.id)))
    }

    pub fn modifier_calque(&mut self, quoi: &'static str, f: impl FnOnce(&mut Calque)) {
        let Some(mut calque) = self.calque_choisi().cloned() else { return };
        f(&mut calque);
        self.ajuster(calque.id, quoi, Action::ModifierCalque { calque });
    }

    pub(crate) fn ajouter_calque(&mut self, forme: Forme) {
        if forme == Forme::Camera && let Some(id) = self.scene.and_then(|s| self.projet().calques.iter().find(|c| c.scene == s && c.forme == forme)).map(|c| c.id) {
            return self.choisir(Some(id));
        }
        if self.scene.is_none() {
            // La scène et son premier calque s'annulent ensemble.
            let r = self.film.ajuster(0, "première scène", Action::CreerScene { nom: String::new(), calques: vec![], debut: None });
            (self.scene, self.position) = (self.apres(r, false), 0);
        }
        // Une caméra filme toute sa scène.
        let bornes = self.scene.map(|s| self.projet().bornes(s)).filter(|b| forme == Forme::Camera && b.1 > 0);
        let ajout = Action::AjouterCalque { debut: bornes.map_or(self.position, |b| b.0), forme, scene: self.scene, media: None };
        let r = self.film.ajuster(0, "première scène", ajout);
        let id = self.apres(r, false);
        if let Some(mut calque) = self.projet().calques.iter().find(|c| Some(c.id) == id).cloned() {
            calque.duree = bornes.map_or(calque.duree, |b| b.1);
            matiere::habiller(&mut calque);
            let mut suite = if forme == Forme::Camera { matiere::etager(self.projet(), calque.scene) } else { vec![] };
            suite.push(calque);
            for calque in suite {
                let r = self.film.ajuster(0, "première scène", Action::ModifierCalque { calque });
                self.apres(r, false);
            }
        }
        self.film.finir();
        self.choisir(id);
        self.texte.focused = forme == Forme::Texte;
        self.motion.animation = false;
        self.suivre_la_scene();
    }

    /// Un second clic sur l'effet en place l'enlève.
    pub fn basculer_effet(&mut self, e: Effet) {
        let neuf = (self.effet_en_place() != Some(e)).then_some(e);
        self.animer(neuf);
    }

    /// Pousse les calques choisis d'un pas. `x` et `y` : -1, 0 ou 1.
    pub fn pousser(&mut self, x: f64, y: f64, grand: bool) {
        self.jouer(false);
        let (l, h) = self.projet().format.taille_apercu();
        // Cinq points dans une vidéo de 1920, ou cinquante.
        let pas = if grand { 0.025 } else { 0.0025 };
        let pousses: Vec<_> = self.projet().calques.iter().filter(|c| self.est_choisi(c.id)).map(|c| {
            let (t, mut neuf) = (self.moment(c), c.clone());
            for (p, sens) in [(Propriete::X, x), (Propriete::Y, y * f64::from(l) / f64::from(h))] {
                if sens != 0.0 {
                    mettre(&mut neuf, p, t, c.valeur(p).a(t) + sens * pas);
                }
            }
            neuf
        }).collect();
        match <[Calque; 1]>::try_from(pousses) {
            Ok([calque]) => self.ajuster(calque.id, "fleches", Action::ModifierCalque { calque }),
            Err(tous) => self.agir_tous(tous.into_iter().map(|calque| Action::ModifierCalque { calque }).collect()),
        }
    }

    /// Met ou enlève un effet, puis le montre.
    fn animer(&mut self, effet: Option<Effet>) {
        let moment = self.motion.moment;
        let Some(id) = self.calque_choisi().map(|c| c.id) else { return };
        self.agir(Action::AnimerCalque { id, moment, effet, duree: None });
        if effet.is_some() {
            self.revoir_effet();
        }
    }

    fn revoir_effet(&mut self) {
        let moment = self.motion.moment;
        let Some(c) = self.calque_choisi() else { return };
        let long = |p: Option<Passage>| p.map_or(0, |p| p.duree.min(c.duree / 2));
        let (entree, sortie, fin) = (long(c.entree), long(c.sortie), c.debut + c.duree);
        // On revient là où le calque est bien en place.
        let pose = self.position.clamp(c.debut + entree, (fin - sortie).saturating_sub(1).max(c.debut + entree));
        let (debut, duree) = match moment {
            Moment::Entree => (c.debut, entree + AUTOUR),
            Moment::Sortie => ((fin - sortie).saturating_sub(AUTOUR).max(c.debut), sortie + AUTOUR),
            Moment::Continu => (c.debut + entree, 75),
        };
        self.revoir(debut, duree.min(fin - 1 - debut), pose);
    }

    /// Le calque couvre toute l'image en ce moment.
    fn plein(&self, c: &Calque) -> bool {
        let [gauche, haut, droite, bas] = self.boite(c);
        matches!(c.forme, Forme::Fond | Forme::Image) && gauche.max(haut) < 0.001 && droite.min(bas) > 0.999
    }

    /// Le passage réglé dans l'onglet ouvert.
    fn passage(&self) -> Option<Passage> {
        let c = self.calque_choisi()?;
        match self.motion.moment {
            Moment::Entree => c.entree,
            Moment::Sortie => c.sortie,
            Moment::Continu => None,
        }
    }

    pub fn enlever_cle(&mut self) {
        if let Some(i) = self.motion.teinte.take() {
            self.modifier_calque("losange", |c| {
                if i < c.couleurs.len() {
                    oter_couleur(c, i);
                }
            });
            self.film.finir();
            return;
        }
        if let Some((p, t)) = self.motion.cle.take() {
            self.modifier_calque("losange", |c| oter_cle(c, p, t));
            self.film.finir();
        }
    }

    /// Moment du calque sous la tête de lecture, ou le plus proche.
    fn moment(&self, c: &Calque) -> Images {
        self.position.clamp(c.debut, c.debut + c.duree - 1) - c.debut
    }

    /// Une entrée ou une sortie joue à la tête de lecture : le calque n'est pas à sa place.
    fn effet_en_cours(&self, c: &Calque) -> bool {
        let (t, long) = (self.moment(c), |p: Option<Passage>| p.map_or(0, |p| p.duree.min(c.duree / 2)));
        t < long(c.entree) || t >= c.duree - long(c.sortie) && c.sortie.is_some()
    }

    fn cadre(&self, c: &Calque) -> [(f64, f64); 4] {
        let f = self.projet().format;
        let mut m = self.motion.moteur.borrow_mut();
        if m.as_ref().is_none_or(|(g, _)| *g != f) {
            let (l, h) = f.taille_apercu();
            *m = Some((f, Moteur::nouveau(l as u16, h as u16)));
        }
        m.as_mut().expect("créé juste au-dessus").1.cadre(self.projet(), c, self.moment(c))
    }

    /// Place de l'image du film dans une zone : (gauche, haut, largeur, hauteur).
    pub fn cadre_image(&self, l: f32, h: f32) -> (f32, f32, f32, f32) {
        let (fl, fh) = self.projet().format.taille_apercu();
        let e = (l / fl as f32).min(h / fh as f32);
        let (il, ih) = (fl as f32 * e, fh as f32 * e);
        ((l - il) / 2.0, (h - ih) / 2.0, il, ih)
    }

    /// Coins et centre d'un calque, dans une zone de `l` sur `h` points.
    fn coins(&self, c: &Calque, l: f32, h: f32) -> ([[f32; 2]; 4], [f32; 2]) {
        let (ix, iy, il, ih) = self.cadre_image(l, h);
        let (x, y) = self.vue(c).ecran(self.milieu(c));
        let coins = self.cadre(c).map(|(x, y)| [ix + x as f32 * il, iy + y as f32 * ih]);
        (coins, [ix + x as f32 * il, iy + y as f32 * ih])
    }

    /// Le milieu d'un calque dans sa scène, sans la caméra.
    fn milieu(&self, c: &Calque) -> (f64, f64) {
        let t = self.moment(c);
        (c.x.a(t), c.y.a(t))
    }

    /// Ce que la caméra fait à ce calque en ce moment.
    fn vue(&self, c: &Calque) -> Vue {
        self.projet().vue(c, c.debut + self.moment(c))
    }

    /// Gauche, haut, droite et bas d'un calque, en part de l'image.
    fn boite(&self, c: &Calque) -> [f64; 4] {
        self.cadre(c).into_iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, (x, y)| [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)])
    }

    /// Les autres calques qu'on voit en ce moment dans la scène.
    fn voisins(&self, id: Id) -> impl Iterator<Item = &Calque> {
        self.attrapables().filter(move |c| c.id != id)
    }

    /// Points d'ancrage en largeur et en hauteur : bords et milieux de l'image et des autres calques.
    fn ancres(&self, id: Id) -> [Vec<f64>; 2] {
        let mut a = [vec![0.5, 0.0, 1.0], vec![0.5, 0.0, 1.0]];
        for b in self.voisins(id).map(|c| self.boite(c)) {
            for i in 0..2 {
                a[i].extend([(b[i] + b[i + 2]) / 2.0, b[i], b[i + 2]]);
            }
        }
        a
    }

    fn poignee_sous(&self, d: Souris) -> Option<(Poignee, [f32; 2])> {
        let c = self.calque_encadre()?;
        let (q, centre) = self.coins(c, d.w, d.h);
        // Dans le calque, la zone est plus petite : on peut encore l'attraper pour le déplacer.
        let portee = if dans(&q, d.x, d.y) { 9.0 } else { 16.0 };
        poignees(&q, centre, d.w, d.h).into_iter()
            .map(|(p, [x, y])| (p, (x - d.x).hypot(y - d.y)))
            .filter(|(_, loin)| *loin < portee)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(p, _)| (p, centre))
    }

    pub fn tirer(&mut self, d: Souris) {
        if self.cadrage.is_some() && d.phase != Phase::Down {
            return self.tirer_l_image(d.phase, (d.dx, d.dy), (d.w, d.h), d.annule);
        }
        match d.phase {
            Phase::Down => {
                let montage = self.page == Page::Montage;
                let tenue = self.poignee_sous(d);
                let dessus = self.attrapables().filter(|c| dans(&self.coins(c, d.w, d.h).0, d.x, d.y)).last()
                    .map(|c| if montage { c.scene } else { c.id });
                if montage && tenue.is_none() && dessus.is_none() {
                    // À côté des éléments : on lâche celui qu'on tenait, ou on déplace l'image du clip choisi.
                    if self.calque_choisi().is_some() {
                        self.choisir(None);
                    }
                    return self.tirer_l_image(d.phase, (0.0, 0.0), (d.w, d.h), false);
                }
                self.jouer(false);
                if tenue.is_none() {
                    if dessus != self.choix {
                        self.choisir(dessus);
                    }
                }
                self.motion.geste = self.calque_choisi().map(|c| {
                    let t = self.moment(c);
                    let q = self.coins(c, d.w, d.h).0;
                    let cote = |a: usize, b: usize| (q[a][0] - q[b][0]).hypot(q[a][1] - q[b][1]) / 2.0;
                    let demi = [cote(0, 1), cote(1, 2)];
                    let (taille, large, rotation) = (c.taille.a(t), c.largeur.a(t), c.rotation.a(t));
                    let quoi = match tenue {
                        None => Quoi::Deplacer { x: c.x.a(t), y: c.y.a(t) },
                        Some((p, centre)) => {
                            let ([u, v], loin) = (local(d, centre, rotation), (d.x - centre[0]).hypot(d.y - centre[1]));
                            match p {
                                Poignee::Coin => Quoi::Agrandir { taille, distance: loin.max(1.0) },
                                Poignee::Cote => Quoi::Elargir { large, distance: u.abs().max(1.0) },
                                Poignee::Hauteur => Quoi::Allonger { taille, large, distance: v.abs().max(1.0) },
                                Poignee::Tourne => Quoi::Tourner { rotation, angle: (d.y - centre[1]).atan2(d.x - centre[0]) },
                            }
                        }
                    };
                    Geste { quoi, bouge: false, demi }
                });
            }
            Phase::Move => {
                let Some(mut g) = self.motion.geste.filter(|g| g.bouge || d.dx.hypot(d.dy) > 4.0) else { return };
                g.bouge = true;
                self.motion.geste = Some(g);
                let Some(c) = self.calque_choisi() else { return };
                let (t, centre) = (self.moment(c), self.coins(c, d.w, d.h).1);
                let [u, v] = local(d, centre, c.rotation.a(t));
                let (ix, iy, il, ih) = self.cadre_image(d.w, d.h);
                let ancres = if self.aimant { self.ancres(c.id) } else { [vec![], vec![]] };
                let (vue, boite) = (self.vue(c), self.boite(c));
                // La souris se compte à l'écran, le calque se range dans sa scène.
                let ici = <[f64; 2]>::from(vue.ecran(self.milieu(c)));
                // Un calque penché n'a pas de bord à coller.
                let droit = c.rotation.a(t).rem_euclid(360.0) == 0.0;
                // Fait tomber un bord sur un point d'ancrage : la nouvelle échelle, et où il s'est collé.
                let etirer = |axe: usize, sens: f32, fois: f32| {
                    let (debut, cote) = [(ix, il), (iy, ih)][axe];
                    let bord = centre[axe] + sens.signum() * g.demi[axe] * fois;
                    let proche = ancres[axe].iter().map(|a| (*a, debut + *a as f32 * cote)).min_by(|a, b| (a.1 - bord).abs().total_cmp(&(b.1 - bord).abs()));
                    match proche.filter(|p| droit && (p.1 - bord).abs() < COLLE && (p.1 - centre[axe]).abs() > 2.0 && g.demi[axe] > 1.0) {
                        Some((a, x)) => ((x - centre[axe]).abs() / g.demi[axe], Some(a)),
                        None => (fois, None),
                    }
                };
                match g.quoi {
                    Quoi::Deplacer { x, y } => {
                        let depart = vue.ecran((x, y));
                        let vise: [_; 2] = std::array::from_fn(|i| {
                            let (depart, tire, cote) = [(depart.0, d.dx, il), (depart.1, d.dy, ih)][i];
                            let v = depart + f64::from(tire / cote);
                            // Son milieu d'abord, puis ses deux bords.
                            let points = [0.0, boite[i] - ici[i], boite[i + 2] - ici[i]];
                            points.iter().flat_map(|p| ancres[i].iter().map(move |a| (a - p, Some(*a))))
                                .min_by(|a, b| (a.0 - v).abs().total_cmp(&(b.0 - v).abs()))
                                .filter(|p| (p.0 - v).abs() * f64::from(cote) < f64::from(COLLE))
                                .unwrap_or((v, None))
                        });
                        self.motion.guides = vise.map(|v| v.1);
                        let (x, y) = vue.scene((vise[0].0, vise[1].0));
                        self.modifier_calque("souris", |c| {
                            mettre(c, Propriete::X, t, x);
                            mettre(c, Propriete::Y, t, y);
                        });
                    }
                    Quoi::Agrandir { taille, distance } => {
                        let fois = (d.x - centre[0]).hypot(d.y - centre[1]) / distance;
                        let (a, b) = (etirer(0, u, fois), etirer(1, v, fois));
                        // Un seul des deux bords se colle : le plus proche.
                        let en_large = a.1.is_some() && (b.1.is_none() || (a.0 - fois).abs() <= (b.0 - fois).abs());
                        let fois = f64::from(if en_large { a.0 } else { b.0 });
                        self.motion.guides = if en_large { [a.1, None] } else { [None, b.1] };
                        self.modifier_calque("coin", |c| mettre(c, Propriete::Taille, t, (taille * fois).max(0.02)));
                    }
                    Quoi::Elargir { large, distance } => {
                        let (fois, guide) = etirer(0, u, u.abs() / distance);
                        self.motion.guides = [guide, None];
                        self.modifier_calque("largeur", |c| mettre(c, Propriete::Largeur, t, large * f64::from(fois)));
                    }
                    Quoi::Allonger { taille, large, distance } => {
                        // La taille est une hauteur : l'étirement compense pour garder la largeur.
                        let (fois, guide) = etirer(1, v, v.abs() / distance);
                        self.motion.guides = [None, guide];
                        let fois = f64::from(fois).clamp(0.02 / taille.max(0.02), 5.0 / taille.max(0.02));
                        self.modifier_calque("hauteur", |c| {
                            mettre(c, Propriete::Taille, t, taille * fois);
                            mettre(c, Propriete::Largeur, t, large / fois);
                        });
                    }
                    Quoi::Tourner { rotation, angle } => {
                        let tourne = ((d.y - centre[1]).atan2(d.x - centre[0]) - angle).to_degrees();
                        let tourne = (tourne + 540.0).rem_euclid(360.0) - 180.0;
                        self.modifier_calque("tourner", |c| mettre(c, Propriete::Rotation, t, aimanter(rotation + f64::from(tourne)).round()));
                    }
                }
            }
            Phase::Up => {
                self.motion.guides = [None; 2];
                let bouge = self.motion.geste.take().is_some_and(|g| g.bouge);
                self.film.finir();
                if bouge && d.annule {
                    self.annuler();
                }
            }
        }
    }

    fn tirer_cle(&mut self, d: &mut Drag, tx: &mut Tx, id: Id, p: Propriete, t: Images) {
        self.defiler_au_bord(d, tx);
        match d.phase {
            Phase::Down => {
                let Some(debut) = self.calque_choisi().filter(|c| c.id == id).map(|c| c.debut) else { return };
                (self.motion.cle, self.motion.teinte, self.motion.animation) = (Some((p, t)), None, true);
                self.motion.vers = Some(t);
                self.jouer(false);
                self.aller(debut + t);
                d.data = self.defile;
            }
            Phase::Move if d.dx.abs() > 4.0 || self.motion.vers != Some(t) => {
                let Some(c) = self.calque_choisi() else { return };
                let Some(i) = cle_a(c, p, t) else { return };
                let cles = &c.valeur(p).cles;
                // Elle reste entre ses voisines.
                let bas = i.checked_sub(1).map_or(0, |i| cles[i].t as Images + 1);
                let haut = cles.get(i + 1).map_or(c.duree - 1, |k| k.t as Images - 1).max(bas);
                let vise = (t as f32 + (d.dx + self.defile - d.data) / self.echelle).round().max(0.0) as Images;
                let debut = c.debut;
                let ailleurs = self.reperes(None).into_iter().filter(|r| *r != debut + t && *r >= debut);
                let colle = self.repere_pres(debut + vise, ailleurs).map(|r| r - debut).filter(|r| (bas..=haut).contains(r));
                self.guide = colle.map(|c| debut + c);
                self.motion.vers = Some(colle.unwrap_or(vise.clamp(bas, haut)));
            }
            Phase::Move => {}
            Phase::Up => {
                self.guide = None;
                let Some(vers) = self.motion.vers.take().filter(|v| *v != t && !d.cancelled()) else { return };
                self.modifier_calque("losange", |c| {
                    if let Some(i) = cle_a(c, p, t) {
                        c.valeur_mut(p).cles[i].t = f64::from(vers);
                    }
                });
                self.film.finir();
                self.motion.cle = Some((p, vers));
                if let Some(debut) = self.calque_choisi().map(|c| c.debut) {
                    self.aller(debut + vers);
                }
            }
        }
    }
}

impl Etat {
    /// Le losange de couleur `i` suit la souris, entre ses voisins.
    fn tirer_teinte(&mut self, d: &mut Drag, tx: &mut Tx, i: usize) {
        self.defiler_au_bord(d, tx);
        let Some(c) = self.calque_choisi() else { return };
        let Some(ici) = c.couleurs.get(i).map(|k| k.t) else { return };
        let debut = c.debut;
        match d.phase {
            Phase::Down => {
                (self.motion.cle, self.motion.teinte, self.motion.teinte_de, self.motion.animation) = (None, Some(i), ici, false);
                self.jouer(false);
                self.aller(debut + ici);
                d.data = self.defile;
            }
            Phase::Move if d.dx.abs() > 4.0 || ici != self.motion.teinte_de => {
                let bas = i.checked_sub(1).map_or(0, |i| c.couleurs[i].t + 1);
                let haut = c.couleurs.get(i + 1).map_or(c.duree - 1, |k| k.t - 1).max(bas);
                let vise = (self.motion.teinte_de as f32 + (d.dx + self.defile - d.data) / self.echelle).round().max(0.0) as Images;
                let ailleurs = self.reperes(None).into_iter().filter(|r| *r != debut + ici && *r >= debut);
                let colle = self.repere_pres(debut + vise, ailleurs).map(|r| r - debut).filter(|r| (bas..=haut).contains(r));
                self.guide = colle.map(|c| debut + c);
                let t = colle.unwrap_or(vise.clamp(bas, haut));
                self.modifier_calque("teinte", |c| c.couleurs[i].t = t);
            }
            Phase::Move => {}
            Phase::Up => {
                self.guide = None;
                self.film.finir();
                if d.cancelled() && ici != self.motion.teinte_de {
                    self.annuler();
                } else {
                    self.aller(debut + ici);
                }
            }
        }
    }
}

/// La souris vue du calque : le long de lui, puis en travers, depuis son centre.
fn local(d: Souris, centre: [f32; 2], rotation: f64) -> [f32; 2] {
    let (sin, cos) = (rotation.to_radians() as f32).sin_cos();
    let (x, y) = (d.x - centre[0], d.y - centre[1]);
    [x * cos + y * sin, y * cos - x * sin]
}

/// Quatre coins, quatre côtés, et la poignée qui tourne.
fn poignees(q: &[[f32; 2]; 4], [cx, cy]: [f32; 2], l: f32, h: f32) -> Vec<(Poignee, [f32; 2])> {
    let entre = |a: usize, b: usize| [(q[a][0] + q[b][0]) / 2.0, (q[a][1] + q[b][1]) / 2.0];
    let haut = entre(0, 1);
    let (dx, dy) = (haut[0] - cx, haut[1] - cy);
    let loin = dx.hypot(dy);
    let (dx, dy) = if loin < 1.0 { (0.0, -1.0) } else { (dx / loin, dy / loin) };
    let a = |d: f32| [haut[0] + dx * d, haut[1] + dy * d];
    let dehors = a(TIGE);
    // Un fond va jusqu'au bord : sa poignée passe à l'intérieur.
    let visible = (8.0..l - 8.0).contains(&dehors[0]) && (8.0..h - 8.0).contains(&dehors[1]);
    let mut v: Vec<_> = q.iter().map(|p| (Poignee::Coin, *p)).collect();
    v.extend([(Poignee::Cote, entre(1, 2)), (Poignee::Cote, entre(3, 0)), (Poignee::Hauteur, haut), (Poignee::Hauteur, entre(2, 3))]);
    v.push((Poignee::Tourne, if visible { dehors } else { a(-TIGE) }));
    v
}

/// Le point est-il dans ce quadrilatère ? Même côté des quatre bords.
fn dans(q: &[[f32; 2]; 4], x: f32, y: f32) -> bool {
    (0..4).all(|i| {
        let ([ax, ay], [bx, by]) = (q[i], q[(i + 1) % 4]);
        (bx - ax) * (y - ay) - (by - ay) * (x - ax) >= 0.0
    })
}

// ---- sur l'image

/// Cadre du calque choisi, son chemin, et tout ce que la souris peut attraper.
pub fn prises(s: &Etat, cx: &Cx<Etat>) -> El {
    let th = &s.theme;
    let mut forme = Shape::new();
    let mut curseurs = vec![];
    let mut etiquette = None;
    if let (Some(c), Some([l, h])) = (s.calque_encadre().filter(|_| !s.joue), cx.layout_size("ecran/zone")) {
        let blanc = Color::srgb(0xffffff);
        let (ix, iy, il, ih) = s.cadre_image(l, h);
        if s.motion.geste.is_some_and(|g| g.bouge) {
            for k in s.voisins(c.id) {
                let (q, m) = s.coins(k, l, h);
                let entre = |a: usize, b: usize| [(q[a][0] + q[b][0]) / 2.0, (q[a][1] + q[b][1]) / 2.0];
                for [x, y] in q.into_iter().chain([m, entre(0, 1), entre(1, 2), entre(2, 3), entre(3, 0)]) {
                    forme = forme.fill(rond(x, y, 5.0), th.noir).fill(rond(x, y, 3.6), th.motion);
                }
            }
        }
        if let Some(x) = s.motion.guides[0] {
            let x = ix + il * x as f32;
            forme = forme.rect([x - 2.0, iy, 4.0, ih], th.noir).rect([x - 1.0, iy, 2.0, ih], th.motion);
        }
        if let Some(y) = s.motion.guides[1] {
            let y = iy + ih * y as f32;
            forme = forme.rect([ix, y - 2.0, il, 4.0], th.noir).rect([ix, y - 1.0, il, 2.0], th.motion);
        }
        let vue = s.vue(c);
        forme = chemin(c, forme, th, |x, y| {
            let (x, y) = vue.ecran((x, y));
            [ix + x as f32 * il, iy + y as f32 * ih]
        });
        let (q, centre) = s.coins(c, l, h);
        let bouge = s.effet_en_cours(c);
        if bouge {
            // L'effet emmène le calque ailleurs : ce cadre est sa place, pas son image.
            forme = pointille(&q, forme, th);
            let (x, haut, bas) = q.iter().fold((l, h, 0.0_f32), |(x, a, b), p| (x.min(p[0]), a.min(p[1]), b.max(p[1])));
            // Sous le cadre, sinon au-dessus, sinon dedans : jamais sur une poignée.
            // Un cadre étroit : l'étiquette passe aussi au-dessus de la poignée qui tourne.
            let dessus = if centre[0] - x < 116.0 { 72.0 } else { 34.0 };
            let y = if bas + 34.0 <= h { bas + 10.0 } else if haut >= dessus { haut - dessus } else { haut.max(0.0) + 12.0 };
            etiquette = Some(row().absolute((x + 12.0).clamp(0.0, (l - 96.0).max(0.0)), y.clamp(0.0, (h - 24.0).max(0.0))).h(22.0).px(7.0).items_center().fill(th.noir)
                .child(mot("Place finale", 13.0, 600.0, blanc)));
        } else {
            forme = forme.stroke([q[0], q[1], q[2], q[3], q[0], q[1]], 4.5, th.noir).stroke([q[0], q[1], q[2], q[3], q[0], q[1]], 2.0, th.focus);
        }
        for (p, [x, y]) in poignees(&q, centre, l, h) {
            let m = POIGNEE / 2.0;
            forme = if p == Poignee::Tourne {
                let haut = [(q[0][0] + q[1][0]) / 2.0, (q[0][1] + q[1][1]) / 2.0];
                forme.stroke([haut, [x, y]], 4.5, th.noir).stroke([haut, [x, y]], 2.0, th.focus)
                    .fill(rond(x, y, m + 3.2), th.noir).fill(rond(x, y, m + 2.0), th.focus).fill(rond(x, y, m), blanc)
            } else {
                forme.rect([x - m - 2.2, y - m - 2.2, POIGNEE + 4.4, POIGNEE + 4.4], th.noir)
                    .rect([x - m - 1.0, y - m - 1.0, POIGNEE + 2.0, POIGNEE + 2.0], th.focus).rect([x - m + 1.0, y - m + 1.0, POIGNEE - 2.0, POIGNEE - 2.0], blanc)
            };
            let fleche = match p {
                Poignee::Tourne => Cursor::Grab,
                Poignee::Cote => Cursor::ResizeEw,
                Poignee::Hauteur => Cursor::ResizeNs,
                Poignee::Coin if (x > centre[0]) == (y > centre[1]) => Cursor::ResizeNwse,
                Poignee::Coin => Cursor::ResizeNesw,
            };
            curseurs.push(el().absolute(x - 12.0, y - 12.0).size(24.0, 24.0).cursor(fleche));
        }
    }
    let montage = s.page == Page::Montage;
    let curseur = if !montage { Cursor::Move } else if s.clip_a_cadrer().is_some() { Cursor::Grab } else { Cursor::Default };
    // Sur le film, la flèche de la souris dit ce qui s'attrape.
    let dessus = cx.layout_size("ecran/zone").filter(|_| montage).map(|[l, h]| {
        let (ix, iy, il, ih) = s.cadre_image(l, h);
        s.attrapables().map(|c| {
            let [g, a, d, b] = s.boite(c).map(|v| v as f32);
            el().absolute(ix + g * il, iy + a * ih).size((d - g) * il, (b - a) * ih).cursor(Cursor::Move)
        }).collect::<Vec<_>>()
    });
    el().key("motion/prises").absolute(0.0, 0.0).w_full().h_full().clip_soft(0.0).cursor(curseur)
        .on_drag(|s: &mut Etat, d: &mut Drag, _| s.tirer(Souris { phase: d.phase, x: d.x, y: d.y, w: d.w, h: d.h, dx: d.dx, dy: d.dy, annule: d.cancelled() }))
        .child(el().absolute(0.0, 0.0).w_full().h_full().shape(forme))
        .children(etiquette)
        .children(dessus.into_iter().flatten())
        .children(curseurs)
}

/// Un trait coupé tous les 10 points, le long des quatre bords.
fn pointille(q: &[[f32; 2]; 4], mut forme: Shape, th: &Theme) -> Shape {
    const PAS: f32 = 10.0;
    for i in 0..4 {
        let ([ax, ay], [bx, by]) = (q[i], q[(i + 1) % 4]);
        // Un calque immense dépasse de l'écran : pas plus de 200 traits par bord.
        let n = ((bx - ax).hypot(by - ay) / PAS).clamp(1.0, 200.0).round();
        let a = |k: f32| [ax + (bx - ax) * k / n, ay + (by - ay) * k / n];
        for k in 0..n as usize {
            let (d, f) = (a(k as f32), a(k as f32 + 0.6));
            forme = forme.stroke([d, f], 4.5, th.noir).stroke([d, f], 2.0, th.focus);
        }
    }
    forme
}

/// Trait suivi par le calque d'un losange de position à l'autre.
fn chemin(c: &Calque, mut forme: Shape, th: &Theme, place: impl Fn(f64, f64) -> [f32; 2]) -> Shape {
    let mut temps: Vec<Images> = c.x.cles.iter().chain(&c.y.cles).map(|k| k.t as Images).collect();
    temps.sort_unstable();
    temps.dedup();
    let [debut, .., fin] = temps[..] else { return forme };
    let points: Vec<_> = (0..=60).map(|i| {
        let t = debut + (fin - debut) * i / 60;
        place(c.x.a(t), c.y.a(t))
    }).collect();
    forme = forme.stroke(points.clone(), 4.5, th.noir).stroke(points, 2.0, th.motion);
    for t in temps {
        let [x, y] = place(c.x.a(t), c.y.a(t));
        forme = forme.fill(losange(x, y, 8.0), th.noir).fill(losange(x, y, 6.0), th.motion);
    }
    forme
}

fn losange(x: f32, y: f32, r: f32) -> Vec<[f32; 2]> {
    vec![[x, y - r], [x + r, y], [x, y + r], [x - r, y]]
}

fn rond(x: f32, y: f32, r: f32) -> Vec<[f32; 2]> {
    (0..16).map(|i| {
        let (sin, cos) = (i as f32 * std::f32::consts::TAU / 16.0).sin_cos();
        [x + r * cos, y + r * sin]
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn etat() -> Etat {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.ouvrir_page(Page::Motion);
        s.ajouter_calque(Forme::Carre);
        s
    }

    #[test]
    fn un_reglage_vaut_partout_puis_pose_des_losanges() {
        let mut s = etat();
        s.modifier_calque("x", |c| mettre(c, Propriete::X, 0, 0.2));
        assert!(s.calque_choisi().unwrap().x.cles.is_empty());
        s.modifier_calque("x", |c| c.poser_cle(Propriete::X, 0, 0.2));
        s.modifier_calque("x", |c| mettre(c, Propriete::X, 30, 9.0));
        assert_eq!(s.calque_choisi().unwrap().x.a(30), 4.0, "ramené dans les limites");
        s.motion.cle = Some((Propriete::X, 30));
        s.enlever_cle();
        s.motion.cle = Some((Propriete::X, 0));
        s.enlever_cle();
        let x = &s.calque_choisi().unwrap().x;
        assert!(x.cles.is_empty() && x.base == 0.2);
    }

    #[test]
    fn changer_de_page_ne_laisse_rien_de_choisi() {
        let mut s = etat();
        assert!(s.choix.is_some());
        s.ouvrir_page(Page::Montage);
        s.supprimer();
        assert_eq!(s.projet().calques.len(), 1);
        s.ouvrir_page(Page::Motion);
        assert_eq!(s.scene, s.projet().scenes.first().map(|x| x.id));
        assert!(dans(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], 5.0, 5.0));
        assert!(!dans(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], 11.0, 5.0));
    }

    fn souris(phase: Phase, (x, y): (f32, f32), (dx, dy): (f32, f32)) -> Souris {
        Souris { phase, x, y, w: 960.0, h: 540.0, dx, dy, annule: false }
    }

    #[test]
    fn la_souris_tourne_etire_et_recentre() {
        let mut s = etat();
        // Le carré fait 216 points, au milieu de 960 x 540.
        let mut tirer = |de: (f32, f32), a: (f32, f32)| {
            s.tirer(souris(Phase::Down, de, (0.0, 0.0)));
            s.tirer(souris(Phase::Move, a, (a.0 - de.0, a.1 - de.1)));
            s.tirer(souris(Phase::Up, a, (a.0 - de.0, a.1 - de.1)));
            s.calque_choisi().unwrap().clone()
        };
        let c = tirer((588.0, 270.0), (696.0, 270.0));
        assert!((c.largeur.base - 2.0).abs() < 0.01 && c.taille.base == 0.4, "deux fois plus large");
        let c = tirer((480.0, 378.0), (480.0, 324.0));
        assert!((c.taille.base - 0.2).abs() < 0.01 && (c.largeur.base - 4.0).abs() < 0.05, "moitié moins haut, aussi large");
        // La poignée du haut va presque à droite : 88° colle à 90°.
        let c = tirer((480.0, 270.0 - 54.0 - TIGE), (562.0, 267.0));
        assert_eq!(c.rotation.base, 90.0);
        let c = tirer((480.0, 270.0), (600.0, 274.0));
        assert!(c.x.base > 0.6 && c.y.base == 0.5, "la hauteur reste au milieu");
    }

    #[test]
    fn dans_le_montage_la_souris_prend_un_element_ou_l_image_du_clip() {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.agir(Action::Importer { chemin: "v.mp4".into(), genre: projet::Genre::Video, duree: 200, a_du_son: true, bruitage: None, proportion: 16.0 / 9.0, calque: None });
        let clip = s.projet().clips[0].id;
        s.agir(Action::ReglerClip { id: clip, zoom: 2.0, lumiere: 1.0 });
        let element = serde_json::from_str(r#"{"action":"ajouter_element","debut":0,"calque":{"forme":"carre","duree":90,"taille":0.4}}"#).unwrap();
        let scene = s.agir(element);
        s.choisir(Some(clip));
        let tirer = |s: &mut Etat, de: (f32, f32), dx: f32| {
            for (phase, dx) in [(Phase::Down, 0.0), (Phase::Move, dx), (Phase::Up, dx)] {
                s.tirer(souris(phase, (de.0 + dx, de.1), (dx, 0.0)));
            }
        };
        tirer(&mut s, (480.0, 270.0), 96.0);
        assert_eq!(s.choix, scene);
        assert!((s.calque_choisi().unwrap().x.base - 0.6).abs() < 0.01 && s.projet().clips[0].cadre.0 == 0.5);
        // À côté : l'élément n'est plus choisi, puis l'image du clip choisi suit la souris.
        tirer(&mut s, (60.0, 60.0), 96.0);
        assert!(s.choix.is_none() && s.projet().clips[0].cadre.0 == 0.5);
        s.choisir(Some(clip));
        tirer(&mut s, (60.0, 60.0), 96.0);
        assert!((s.projet().clips[0].cadre.0 - 0.4).abs() < 1e-3 && s.choix == Some(clip) && s.cadrage.is_none());
        s.position = 150;
        assert!(s.attrapables().next().is_none(), "on ne prend que ce qu'on voit");
    }

    #[test]
    fn un_calque_se_colle_aux_autres() {
        let mut s = etat();
        let premier = s.choix;
        s.modifier_calque("x", |c| c.x.base = 0.25);
        s.ajouter_calque(Forme::Rond);
        assert_ne!(s.choix, premier);
        // Le carré va de 132 à 348 points. Le rond, au milieu, fait 216 : son bord gauche vise le bord droit du carré.
        let tirer = |s: &mut Etat, dx: f32| {
            s.tirer(souris(Phase::Down, (480.0, 270.0), (0.0, 0.0)));
            s.tirer(souris(Phase::Move, (480.0 + dx, 270.0), (dx, 0.0)));
            let guide = s.motion.guides[0];
            s.tirer(souris(Phase::Up, (480.0 + dx, 270.0), (dx, 0.0)));
            (s.calque_choisi().unwrap().x.base * 960.0, guide.map(|g| g * 960.0))
        };
        let (x, guide) = tirer(&mut s, -20.0);
        assert!((x - 456.0).abs() < 0.5 && guide.is_some_and(|g| (g - 348.0).abs() < 0.5), "{x} {guide:?}");
        s.annuler();
        s.aimant = false;
        let (x, guide) = tirer(&mut s, -20.0);
        assert!((x - 460.0).abs() < 0.5 && guide.is_none(), "{x}");
    }

    #[test]
    fn la_timeline_colle_aux_calques_et_aux_losanges() {
        use crate::etat::{Glisse, Prise};
        let mut s = etat();
        // Le premier calque va de 0 à 100, avec un losange à 40.
        s.modifier_calque("a", |c| {
            (c.debut, c.duree) = (0, 100);
            c.poser_cle(Propriete::X, 40, 0.5);
        });
        s.ajouter_calque(Forme::Rond);
        let id = s.choix.unwrap();
        s.modifier_calque("b", |c| (c.debut, c.duree) = (10, 200));
        (s.echelle, s.position) = (2.0, 0);
        let glisser = |s: &mut Etat, prise, images: f32| {
            s.glisse = Some(Glisse { id, prise, ecart: 0 });
            s.glisser(images * 2.0);
            (s.glisse.take().unwrap().ecart, s.guide)
        };
        assert_eq!(glisser(&mut s, Prise::Milieu, 88.0), (90, Some(100)), "le bord de l'autre calque");
        assert_eq!(glisser(&mut s, Prise::Gauche, 32.0), (30, Some(40)), "son losange");
        assert_eq!(glisser(&mut s, Prise::Milieu, 60.0), (60, None), "rien à côté");
        // La tête de lecture et les losanges tirés passent par le même calcul.
        assert_eq!([98, 42, 70].map(|t| s.repere_pres(t, s.reperes(None))), [Some(100), Some(40), None]);
        s.aimant = false;
        assert_eq!(glisser(&mut s, Prise::Milieu, 88.0), (88, None));
        assert_eq!(s.repere_pres(98, s.reperes(None)), None);
    }

    #[test]
    fn l_aimant_ignore_le_film_cache() {
        let mut s = etat();
        s.agir(Action::Importer { chemin: "v.mp4".into(), genre: projet::Genre::Video, duree: 70, a_du_son: true, bruitage: None, proportion: 0.0, calque: None });
        // La scène n'est plus rangée dans Médias : le bouton « Film derrière » compte.
        let scene = s.scene.unwrap();
        s.poser_la_scene_ouverte();
        s.ouvrir_scene(scene);
        assert!(!s.derriere, "caché au départ");
        assert!(!s.reperes(None).contains(&70));
        s.derriere = true;
        assert!(s.reperes(None).contains(&70));
    }

    #[test]
    fn tirer_le_bord_gauche_laisse_les_losanges_a_leur_moment() {
        use crate::etat::{Glisse, Prise};
        let mut s = etat();
        s.modifier_calque("a", |c| {
            (c.debut, c.duree) = (10, 100);
            c.poser_cle(Propriete::X, 40, 0.2);
        });
        let id = s.choix.unwrap();
        (s.echelle, s.aimant) = (2.0, false);
        s.motion.cle = Some((Propriete::X, 40));
        for (prise, images, attendu) in [(Prise::Gauche, 15.0, (25, 85, 25.0)), (Prise::Milieu, -5.0, (20, 85, 25.0))] {
            s.glisse = Some(Glisse { id, prise, ecart: 0 });
            s.glisser(images * 2.0);
            s.lacher(false);
            let c = s.calque_choisi().unwrap();
            assert_eq!((c.debut, c.duree, c.x.cles[0].t), attendu);
        }
        assert!(s.motion.cle.is_none(), "le losange choisi a changé de moment");
    }

    #[test]
    fn supprimer_une_scene_ouvre_sa_voisine() {
        let mut s = etat();
        s.ouvrir_page(Page::Motion);
        let premiere = s.scene;
        s.nouvelle_scene();
        assert_ne!(s.scene, premiere);
        s.supprimer_scene(s.scene.unwrap());
        assert_eq!((s.scene, s.projet().scenes.len(), s.projet().calques.len()), (premiere, 1, 1));
        s.supprimer_scene(s.scene.unwrap());
        assert!(s.scene.is_none() && s.projet().calques.is_empty() && s.projet().scenes.is_empty());
        s.annuler();
        assert_eq!((s.scene, s.projet().calques.len()), (premiere, 1), "elle revient");
    }

    #[test]
    fn le_cadre_dit_quand_un_effet_joue() {
        let mut s = etat();
        let id = s.choix.unwrap();
        s.agir(Action::AnimerCalque { id, moment: Moment::Entree, effet: Some(Effet::Lettres), duree: Some(20) });
        s.agir(Action::AnimerCalque { id, moment: Moment::Continu, effet: Some(Effet::Flotte), duree: None });
        s.agir(Action::AnimerCalque { id, moment: Moment::Sortie, effet: Some(Effet::Bas), duree: Some(10) });
        let ici = |s: &mut Etat, t| { s.position = t; s.effet_en_cours(s.calque_choisi().unwrap()) };
        assert_eq!([0, 19, 20, 139, 140, 149].map(|t| ici(&mut s, t)), [true, true, false, false, true, true]);
    }

    #[test]
    fn supprimer_un_losange_de_couleur_garde_le_calque() {
        let mut s = etat();
        s.modifier_calque("c", |c| { c.poser_couleur(0, [1, 2, 3]); c.poser_couleur(30, [4, 5, 6]) });
        for reste in [1, 0] {
            s.motion.teinte = Some(0);
            s.enlever_cle();
            assert_eq!(s.calque_choisi().unwrap().couleurs.len(), reste);
        }
        assert_eq!(s.calque_choisi().unwrap().couleur, [4, 5, 6]);
    }
}
