//! Le film entier : à partir d'un projet, produit ses images et son son, dans l'ordre.
//! L'aperçu et l'export lisent tous les deux [`Images`] et [`Son`].

mod export;
mod retrouver;
pub use export::{Suivi, exporter, sert_dans_le_film};
pub use retrouver::retrouver;

use media::{Erreur, FREQUENCE_SON, Flux, IMAGES_PAR_SECONDE};
use projet::{Action, Clip, Genre, Id, Images as Temps, Media, Piste, Place, Projet};
use rendu::Moteur;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// Un fichier s'ouvre 1,5 s avant de servir : lancer ffmpeg ne fait pas sauter la lecture.
const AVANCE: Temps = 45;

/// Où lire un média : le fichier d'origine, ou sa copie légère.
pub type Ou = Arc<dyn Fn(&Media) -> PathBuf + Send + Sync>;

pub fn origine() -> Ou {
    Arc::new(|m| m.chemin.clone())
}

/// Interroge un fichier et prépare l'action qui l'ajoute au film.
pub fn importer(chemin: &Path) -> Result<Action, Erreur> {
    let i = media::sonder(chemin)?;
    let genre = match i {
        _ if i.image_fixe => Genre::Image,
        _ if i.video => Genre::Video,
        _ => Genre::Son,
    };
    let proportion = if i.image_fixe {
        let p = photo(chemin).ok_or_else(|| Erreur::Fichier("cette image est illisible.".into()))?;
        f64::from(p.width()) / f64::from(p.height())
    } else {
        i.proportion
    };
    let duree = (i.duree * f64::from(IMAGES_PAR_SECONDE)).floor() as Temps;
    Ok(Action::Importer { chemin: chemin.to_owned(), genre, duree, a_du_son: i.son, bruitage: None, proportion, calque: None })
}

/// Grand côté d'une photo dans un calque.
const COTE_PHOTO: u32 = 1280;
const PHOTOS_GARDEES: usize = 24;

struct Gardee {
    fichier: PathBuf,
    /// `None` : illisible, ou absent.
    photo: Option<rendu::Photo>,
    /// Date du fichier quand il a été lu. Un échec n'est retenté que si elle change.
    date: Option<SystemTime>,
}

/// Lit une photo une seule fois : la lecture, l'aperçu et l'export se la partagent.
// shortcut: un fichier modifié pendant que Studio est ouvert garde son ancienne image.
fn photo(f: &Path) -> Option<rendu::Photo> {
    static GARDEES: Mutex<Vec<Gardee>> = Mutex::new(vec![]);
    let date = || std::fs::metadata(f).and_then(|m| m.modified()).ok();
    if let Some(g) = GARDEES.lock().expect("jamais empoisonné").iter().find(|g| g.fichier == f)
        && (g.photo.is_some() || g.date == date())
    {
        return g.photo.clone();
    }
    let date = date();
    let photo = date.and_then(|_| media::photo(f, COTE_PHOTO).ok()).and_then(|(l, h, rgba)| rendu::photo(l, h, rgba));
    let mut g = GARDEES.lock().expect("jamais empoisonné");
    g.retain(|g| g.fichier != f);
    if g.len() == PHOTOS_GARDEES {
        g.remove(0);
    }
    g.push(Gardee { fichier: f.to_owned(), photo: photo.clone(), date });
    photo
}

/// Dessine titres et calques, en apportant leurs photos. Rend celles qui sont illisibles.
fn finir(moteur: &mut Moteur, projet: &Projet, n: Temps, image: &mut [u8]) -> Vec<Id> {
    let mut illisibles = vec![];
    moteur.oublier_les_photos();
    for m in projet.calques_a(n).filter_map(|c| projet.media(c.media?)) {
        match photo(&m.chemin) {
            Some(p) => moteur.donner(m.id, p),
            None => illisibles.push(m.id),
        }
    }
    moteur.dessiner(projet, n, image);
    illisibles
}

/// Pose l'image d'un clip sur ce qui est déjà là : rien, ou le clip d'avant pendant un fondu enchaîné.
/// `vue` vide : le clip est illisible, il compte comme du noir.
fn poser(image: &mut Vec<u8>, vue: &[u8], p: &Place, n: Temps, (l, h): (u32, u32)) {
    let octets = (l * h * 4) as usize;
    let noir;
    let vue = if vue.len() == octets {
        vue
    } else {
        noir = [0, 0, 0, 255].repeat(octets / 4);
        &noir
    };
    let zoom = p.clip.zoom_lent_a(n - p.debut);
    let agrandie;
    let vue = if zoom == 1.0 {
        vue
    } else {
        agrandie = rendu::agrandir(vue, l as usize, zoom);
        &agrandie
    };
    let lumiere = p.lumiere(n);
    let filtre = p.clip.filtre.filter(|f| f.force > 0.0);
    let colorer = |vue: &mut [u8]| match filtre {
        Some(f) => rendu::filtrer(vue, f, lumiere),
        None => rendu::eclairer(vue, lumiere),
    };
    if image.is_empty() {
        image.extend_from_slice(vue);
        colorer(image);
    } else if lumiere == 1.0 && filtre.is_none() {
        rendu::passer(image, vue, l as usize, p.clip.transition, p.apparition(n));
    } else {
        let mut vue = vue.to_vec();
        colorer(&mut vue);
        rendu::passer(image, &vue, l as usize, p.clip.transition, p.apparition(n));
    }
}

/// Images gardées pour se déplacer à l'arrêt : 50 Mo au plus.
const RESERVE: usize = 24;
/// En reculant, on lit d'un coup les images d'avant : les pas suivants sont déjà là.
const RECUL: Temps = 12;
/// En avançant de moins que ça, continuer la vidéo ouverte va plus vite que la rouvrir.
const SUITE: Temps = 12;

/// Une image d'un fichier, telle qu'on la montre.
#[derive(Clone, PartialEq)]
struct Cle {
    fichier: PathBuf,
    /// Première image du clip dans le fichier. 0 à vitesse normale : les morceaux d'un même fichier
    /// partagent leurs images.
    depuis: Temps,
    /// Images du film après `depuis`.
    image: Temps,
    zoom: f32,
    cadre: (f32, f32),
    vitesse: f32,
}

impl Cle {
    fn meme_lecture(&self, autre: &Self) -> bool {
        *self == Self { image: self.image, ..autre.clone() }
    }
}

/// Une image du film à la demande. Tant que la vidéo dessous ne change pas, elle n'est pas relue :
/// déplacer un calque à la souris reste immédiat.
pub struct Apercu {
    moteur: Moteur,
    taille: (u32, u32),
    /// Dernières images lues, la plus ancienne en premier.
    reserve: VecDeque<(Cle, Vec<u8>)>,
    /// Vidéos restées ouvertes, et la prochaine image que chacune donnera. Deux dans un fondu enchaîné,
    /// la plus ancienne en premier.
    ouvertes: Vec<(Cle, Flux)>,
}

/// Où commencer à lire pour montrer `voulue`, quand la dernière image lue est `derniere`.
fn depart_de_lecture(voulue: Temps, derniere: Option<Temps>) -> Temps {
    let recule = derniere.is_some_and(|d| voulue < d && d - voulue <= SUITE);
    if recule { voulue.saturating_sub(RECUL) } else { voulue }
}

impl Apercu {
    pub fn nouveau(taille: (u32, u32)) -> Self {
        Self { moteur: Moteur::nouveau(taille.0 as u16, taille.1 as u16), taille, reserve: VecDeque::new(), ouvertes: vec![] }
    }

    pub fn taille(&self) -> (u32, u32) {
        self.taille
    }

    /// Ferme la vidéo restée ouverte : à appeler quand on ne se déplace plus.
    pub fn reposer(&mut self) {
        self.ouvertes.clear();
    }

    fn fond(&mut self, cle: Cle, fixe: bool, ensemble: usize) -> Option<Vec<u8>> {
        if let Some((_, i)) = self.reserve.iter().find(|(k, _)| *k == cle) {
            return Some(i.clone());
        }
        if let Some(i) = self.ouvertes.iter().position(|(k, _)| k.meme_lecture(&cle) && (k.image..k.image + SUITE).contains(&cle.image)) {
            let suite = self.ouvertes.remove(i);
            self.ouvertes.push(suite);
        } else {
            let mut lues = self.reserve.iter().rev().filter(|(k, _)| k.meme_lecture(&cle)).map(|(k, _)| k.image);
            let derniere = lues.find(|d| depart_de_lecture(cle.image, Some(*d)) != cle.image);
            let debut = if fixe { 0 } else { depart_de_lecture(cle.image, derniere) };
            self.ouvertes.drain(..(self.ouvertes.len() + 1).saturating_sub(ensemble));
            let flux = Flux::images(&cle.fichier, instant(cle.depuis, debut, cle.vitesse), self.taille.0, self.taille.1, cle.zoom, cle.cadre, cle.vitesse).ok()?;
            self.ouvertes.push((Cle { image: debut, ..cle.clone() }, flux));
        }
        loop {
            let (k, flux) = self.ouvertes.last_mut()?;
            let Some(i) = flux.suivant() else {
                self.ouvertes.pop();
                return None;
            };
            let lue = k.clone();
            k.image += 1;
            if self.reserve.len() == RESERVE {
                self.reserve.pop_front();
            }
            self.reserve.push_back((lue, i));
            if self.reserve.back().is_some_and(|(k, _)| *k == cle) {
                return self.reserve.back().map(|(_, i)| i.clone());
            }
        }
    }

    pub fn image(&mut self, projet: &Projet, ou: &Ou, n: Temps) -> Vec<u8> {
        let (l, h) = self.taille;
        let mut image = vec![];
        let visibles: Vec<_> = projet.places_a(n).filter(|_| projet.active(Piste::Video)).collect();
        for p in &visibles {
            let c = p.clip;
            let m = projet.media(c.media).expect("vérifié par le projet");
            let fixe = m.genre == Genre::Image;
            let (depuis, rang) = match n - p.debut {
                _ if fixe => (0, 0),
                t if c.vitesse == 1.0 => (0, c.depuis + t),
                t => (c.depuis, t),
            };
            let vue = self.fond(Cle { fichier: ou(m), depuis, image: rang, zoom: c.zoom, cadre: c.cadre, vitesse: c.vitesse }, fixe, visibles.len()).unwrap_or_default();
            poser(&mut image, &vue, p, n, self.taille);
        }
        // Le fondu est fini : une seule vidéo reste ouverte.
        self.ouvertes.drain(..self.ouvertes.len().saturating_sub(visibles.len().max(1)));
        if image.is_empty() {
            image = [0, 0, 0, 255].repeat((l * h) as usize);
        }
        finir(&mut self.moteur, projet, n, &mut image);
        image
    }
}

/// Où lire dans le fichier, en secondes, `t` images du film après l'image `depuis` du fichier.
fn instant(depuis: Temps, t: Temps, vitesse: f32) -> f64 {
    (f64::from(depuis) + f64::from(t) * f64::from(vitesse)) / f64::from(IMAGES_PAR_SECONDE)
}

/// Un fichier lu au fil de l'eau, et ce qui s'est mal passé.
struct Lu {
    flux: Flux,
    recu: bool,
    fini: bool,
}

impl Lu {
    fn nouveau(flux: Flux) -> Self {
        Self { flux, recu: false, fini: false }
    }

    /// Le prochain morceau, et `true` si `ffmpeg` vient de s'arrêter en panne.
    fn suivant(&mut self) -> (Option<Vec<u8>>, bool) {
        let m = self.flux.suivant();
        self.recu |= m.is_some();
        let panne = m.is_none() && !std::mem::replace(&mut self.fini, m.is_none()) && !self.flux.reussi();
        (m, panne)
    }
}

/// Un fichier finit souvent quelques images avant la durée annoncée. Au-delà, il en manque vraiment.
const MANQUE_PERMIS: u32 = 15;

struct Plan {
    lu: Lu,
    fixe: bool,
    /// Dernière image reçue : une photo, ou une vidéo un peu plus courte qu'annoncé.
    derniere: Vec<u8>,
    manquantes: u32,
}

/// Les images du film, une par une, à partir de `depart`.
pub struct Images {
    projet: Arc<Projet>,
    ou: Ou,
    moteur: Moteur,
    plans: HashMap<Id, Plan>,
    prochaine: Temps,
    taille: (u32, u32),
    /// Photos de calques déjà demandées en avance.
    en_avance: HashSet<Id>,
    illisibles: BTreeSet<Id>,
}

impl Images {
    pub fn nouveau(projet: Arc<Projet>, ou: Ou, depart: Temps, taille: (u32, u32)) -> Self {
        let moteur = Moteur::nouveau(taille.0 as u16, taille.1 as u16);
        Self { projet, ou, moteur, plans: HashMap::new(), prochaine: depart, taille, en_avance: HashSet::new(), illisibles: BTreeSet::new() }
    }

    fn ouvrir(&self, c: &Clip, dans: Temps) -> Result<Plan, Erreur> {
        let m = self.projet.media(c.media).expect("vérifié par le projet");
        let (l, h) = self.taille;
        // Une photo n'a qu'une image, au temps zéro.
        let debut = if m.genre == Genre::Image { 0.0 } else { instant(c.depuis, dans, c.vitesse) };
        let flux = Flux::images(&(self.ou)(m), debut, l, h, c.zoom, c.cadre, c.vitesse)?;
        Ok(Plan { lu: Lu::nouveau(flux), fixe: m.genre == Genre::Image, derniere: vec![], manquantes: 0 })
    }

    /// Fichiers dont une partie n'a pas pu être montrée jusqu'ici.
    pub fn illisibles(&self) -> impl Iterator<Item = Id> {
        self.illisibles.iter().copied()
    }

    /// Lit à part les photos des calques qui arrivent : la lecture ne les attend pas.
    fn preparer_les_photos(&mut self, n: Temps) {
        let photos: Vec<_> = (self.projet.calques.iter())
            .filter(|c| c.debut > n && c.debut <= n + AVANCE)
            .filter_map(|c| self.projet.media(c.media?))
            .filter(|m| self.en_avance.insert(m.id))
            .map(|m| m.chemin.clone())
            .collect();
        if !photos.is_empty() {
            std::thread::spawn(move || photos.iter().for_each(|f| _ = photo(f)));
        }
    }

    /// L'image suivante en RGBA, avec sa place dans le film. `None` à la fin.
    /// Un fichier illisible donne du noir : le reste du film continue.
    pub fn suivante(&mut self) -> Option<(Temps, Vec<u8>)> {
        let n = self.prochaine;
        if n >= self.projet.duree() {
            return None;
        }
        self.prochaine += 1;
        let projet = self.projet.clone();
        self.preparer_les_photos(n);
        let visible = projet.active(Piste::Video);
        for (debut, c) in projet.clips_places() {
            let fin = debut + c.duree;
            if n >= fin || !visible {
                self.plans.remove(&c.id);
            } else if n + AVANCE >= debut
                && !self.plans.contains_key(&c.id)
                && let Ok(p) = self.ouvrir(c, n.saturating_sub(debut))
            {
                self.plans.insert(c.id, p);
            }
        }
        let mut image = vec![];
        for place in projet.places_a(n).filter(|_| visible) {
            let c = place.clip;
            let mut vue: &[u8] = &[];
            let mut lisible = false;
            if let Some(p) = self.plans.get_mut(&c.id) {
                lisible = true;
                // Une photo n'a qu'une image, lue au moment de la montrer : ffmpeg l'a préparée en avance.
                if !p.fixe || p.derniere.is_empty() {
                    match p.lu.suivant() {
                        (Some(i), _) => p.derniere = i,
                        (None, panne) => {
                            p.manquantes += 1;
                            lisible = !p.fixe && !(panne && p.lu.recu) && p.manquantes as f32 * c.vitesse.min(1.0) <= MANQUE_PERMIS as f32;
                        }
                    }
                }
                vue = &p.derniere;
            }
            if !lisible {
                self.illisibles.insert(c.media);
            }
            poser(&mut image, vue, &place, n, self.taille);
        }
        if image.is_empty() {
            image = [0, 0, 0, 255].repeat((self.taille.0 * self.taille.1) as usize);
        }
        self.illisibles.extend(finir(&mut self.moteur, &projet, n, &mut image));
        Some((n, image))
    }
}

/// Le son du film, par morceaux d'une image (1/30 s), stéréo entrelacé à 48 kHz.
pub struct Son {
    projet: Arc<Projet>,
    ou: Ou,
    sources: HashMap<Id, Lu>,
    prochain: Temps,
    entendus: BTreeSet<Id>,
    /// Arrêtés en panne après avoir donné du son, et ceux qui n'en ont pas donné.
    coupes: BTreeSet<Id>,
    muets: BTreeSet<Id>,
}

/// Échantillons (gauche et droite comptés à part) par image.
pub const PAR_IMAGE: usize = (FREQUENCE_SON / IMAGES_PAR_SECONDE) as usize * 2;

impl Son {
    pub fn nouveau(projet: Arc<Projet>, ou: Ou, depart: Temps) -> Self {
        Self { projet, ou, sources: HashMap::new(), prochain: depart, entendus: BTreeSet::new(), coupes: BTreeSet::new(), muets: BTreeSet::new() }
    }

    /// Fichiers dont le son n'a pas pu être lu jusqu'ici. Un son plus court que son image est normal :
    /// un morceau pris après sa fin ne compte pas, si le fichier s'entend ailleurs.
    pub fn illisibles(&self) -> impl Iterator<Item = Id> {
        self.coupes.iter().chain(self.muets.difference(&self.entendus)).copied()
    }

    pub fn suivant(&mut self) -> Option<Vec<f32>> {
        let n = self.prochain;
        let projet = self.projet.clone();
        let fin_du_film = projet.duree();
        if n >= fin_du_film {
            return None;
        }
        self.prochain += 1;
        // Force au début et à la fin de cette image : par paliers, un fondu grésille.
        let des_clips = projet.places().map(|p| (p.clip.id, p.clip.media, p.debut, p.clip.depuis, p.clip.duree, p.clip.vitesse, [p.son(n), p.son(n + 1)], Piste::Video));
        let des_sons = projet.musiques.iter().map(|m| {
            let force = [n, n + 1].map(|t| m.force(t, fin_du_film));
            (m.id, m.media, m.debut, m.depuis, m.duree, 1.0, force, m.piste)
        });
        let mut melange = vec![0.0; PAR_IMAGE];
        for (id, media, debut, depuis, duree, vitesse, [avant, apres], piste) in des_clips.chain(des_sons) {
            let m = projet.media(media).expect("vérifié par le projet");
            if !m.a_du_son || !projet.active(piste) || n >= debut + duree {
                self.sources.remove(&id);
                continue;
            }
            if n + AVANCE < debut {
                continue;
            }
            if !self.sources.contains_key(&id) {
                let Ok(f) = Flux::son(&(self.ou)(m), instant(depuis, n.saturating_sub(debut), vitesse), vitesse) else {
                    self.muets.insert(media);
                    continue;
                };
                self.sources.insert(id, Lu::nouveau(f));
            }
            if n < debut {
                continue;
            }
            // Fin du fichier : silence.
            let source = self.sources.get_mut(&id).expect("ouverte juste au-dessus");
            let (morceau, panne) = source.suivant();
            if panne {
                let ou = if source.recu { &mut self.coupes } else { &mut self.muets };
                ou.insert(media);
            }
            let Some(morceau) = morceau else { continue };
            self.entendus.insert(media);
            for (i, (s, o)) in melange.iter_mut().zip(morceau.as_chunks::<4>().0).enumerate() {
                *s += f32::from_le_bytes(*o) * (avant + (apres - avant) * i as f32 / PAR_IMAGE as f32);
            }
        }
        for s in &mut melange {
            *s = s.clamp(-1.0, 1.0);
        }
        Some(melange)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_clip_garde_son_filtre_pendant_sa_transition() {
        let mut p = Projet::nouveau(projet::Format::Paysage);
        for _ in 0..2 {
            p.appliquer(Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree: 100, a_du_son: false, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        }
        let id = p.clips[1].id;
        p.appliquer(Action::ChangerTransition { id, transition: projet::Transition::Volet }).unwrap();
        p.appliquer(Action::Filtrer { id, style: Some(projet::StyleFiltre::NoirEtBlanc), force: 1.0 }).unwrap();
        let (vue, taille) = ([200, 40, 40, 255].repeat(20 * 10), (20, 10));
        let mut image = vec![];
        for place in p.places_a(85) {
            poser(&mut image, &vue, &place, 85, taille);
        }
        let (gauche, droite) = (&image[..4], &image[19 * 4..20 * 4]);
        assert!(gauche[0] == gauche[2], "découvert, et gris : {gauche:?}");
        assert_eq!(droite, [200, 40, 40, 255], "le premier garde ses couleurs");
    }

    #[test]
    fn reculer_lit_un_peu_avant_et_sauter_va_droit_au_but() {
        assert_eq!(depart_de_lecture(100, None), 100);
        assert_eq!(depart_de_lecture(99, Some(100)), 99 - RECUL);
        assert_eq!(depart_de_lecture(5, Some(6)), 0);
        assert_eq!(depart_de_lecture(10, Some(900)), 10, "un saut en arrière");
        assert_eq!(depart_de_lecture(900, Some(10)), 900);
        const { assert!(RESERVE > RECUL as usize) };
    }
}
