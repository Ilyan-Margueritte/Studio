//! Le projet : ses données, son fichier et les seules actions qui le modifient.
//!
//! Les temps sont des nombres entiers d'images (30 par seconde) : aucune erreur d'arrondi ne
//! s'accumule en coupant et en déplaçant.

mod action;
mod calque;
mod cadrer;
mod camera;
mod coller;
mod elements;
mod enchainer;
mod filtre;
mod historique;
mod inserer;
mod suivre;
mod vitesse;
mod passages;
mod pretes;
mod rogner;
mod scenes;

pub use action::{Action, DUREE_MIN, LUMIERES, Refus, VOLUMES, ZOOMS};
pub use anim::{Cle, Courbe, Effet};
pub use calque::{Calque, Forme, Moment, Propriete, Valeur};
pub use cadrer::ZOOMS_LENTS;
pub use camera::Vue;
pub use coller::Morceaux;
pub use enchainer::{Place, Transition};
pub use filtre::{Filtre, StyleFiltre};
pub use vitesse::VITESSES;
pub use historique::Historique;
pub use passages::{Passage, Passages};
pub use pretes::{ScenePrete, pretes};
pub use scenes::{CALQUES_MAX, completer};

use anim::Animation;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const IMAGES_PAR_SECONDE: u32 = 30;
/// À augmenter quand le fichier change de forme, avec une conversion dans [`Projet::lire`].
/// 2 : les calques de la page Motion. 3 : les calques rangés en scènes, leurs effets, les photos.
/// 5 : les éléments, les transitions et les filtres.
/// 6 : la caméra, la profondeur, la lumière et la matière des calques.
pub const VERSION: u32 = 6;

/// Un temps ou une durée, en images.
pub type Images = u32;
pub type Id = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// 16:9, pour YouTube.
    Paysage,
    /// 9:16, pour les vidéos courtes.
    Portrait,
}

impl Format {
    pub fn taille_export(self) -> (u32, u32) {
        match self {
            Self::Paysage => (1920, 1080),
            Self::Portrait => (1080, 1920),
        }
    }
    pub fn taille_apercu(self) -> (u32, u32) {
        let (l, h) = self.taille_export();
        (l / 2, h / 2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    Video,
    Image,
    Son,
}

/// Un fichier importé. Il n'est jamais modifié.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Media {
    pub id: Id,
    pub chemin: PathBuf,
    pub genre: Genre,
    /// Longueur du fichier. Sans objet pour une image, qui dure autant qu'on veut.
    pub duree: Images,
    pub a_du_son: bool,
    /// Largeur divisée par hauteur, telle qu'on la voit. 0 : inconnue (les vidéos des anciens films).
    #[serde(default)]
    pub proportion: f64,
    /// Piste où ce son a été rangé à l'import. Absent des anciens films.
    #[serde(default)]
    pub piste: Option<Piste>,
}

/// Un morceau de vidéo ou une image. Les clips se suivent sans trou : leur place dans la liste
/// donne leur place dans le film. Voir [`Projet::places`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: Id,
    pub media: Id,
    /// Première image utilisée dans le fichier.
    pub depuis: Images,
    pub duree: Images,
    pub volume: f32,
    /// Agrandissement : 1 remplit l'image, 2 montre la moitié du plan, moins de 1 laisse du noir autour.
    pub zoom: f32,
    /// 1 garde la lumière d'origine.
    pub lumiere: f32,
    /// Images pour sortir du noir au début, et y retourner à la fin.
    #[serde(default)]
    pub fondu: (Images, Images),
    /// Images mélangées avec le clip d'avant. Vaut moins si l'un des deux est trop court.
    #[serde(default)]
    pub enchaine: Images,
    /// Comment ce clip remplace celui d'avant pendant ce temps. Sans objet quand `enchaine` vaut 0.
    #[serde(default)]
    pub transition: Transition,
    /// 2 : deux fois plus vite. `duree` compte dans le film, `depuis` dans le fichier.
    #[serde(default = "vitesse::normale")]
    pub vitesse: f32,
    /// Où se place l'image dans le cadre, de gauche à droite et de haut en bas, de 0 à 1.
    #[serde(default = "cadrer::au_milieu")]
    pub cadre: (f32, f32),
    /// Agrandissement au début et à la fin du clip : l'image avance ou recule doucement.
    #[serde(default = "cadrer::immobile")]
    pub zoom_lent: (f32, f32),
    #[serde(default)]
    pub filtre: Option<Filtre>,
}

/// Part visible, ou audible, `t` images après le début d'un morceau. Trop court : chaque fondu en prend la moitié.
pub fn fondu(t: Images, duree: Images, (debut, fin): (Images, Images)) -> f32 {
    let part = |passe: Images, long: Images| if long == 0 { 1.0 } else { (passe as f32 / long as f32).min(1.0) };
    part(t, debut.min(duree / 2)).min(part(duree.saturating_sub(t), fin.min(duree / 2)))
}

/// Les pistes de la timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Piste {
    Titres,
    Motion,
    Video,
    Sons,
    Musique,
}

/// Modèles de titres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleTitre {
    Simple,
    Bandeau,
    Grand,
    SousTitre,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Titre {
    pub id: Id,
    pub debut: Images,
    pub duree: Images,
    pub texte: String,
    pub police: String,
    /// Rouge, vert, bleu.
    pub couleur: [u8; 3],
    /// Couleur du rectangle derrière le texte.
    pub fond: Option<[u8; 3]>,
    /// Hauteur du texte, en part de la hauteur de l'image.
    pub taille: f32,
    /// Centre du texte, en part de la largeur et de la hauteur.
    pub position: (f32, f32),
    /// L'animation d'origine. `entree` et `sortie`, quand elles existent, passent devant.
    pub animation: Animation,
    #[serde(default)]
    pub entree: Option<Passage>,
    #[serde(default)]
    pub sortie: Option<Passage>,
    /// Écrit d'après la voix d'un clip : il raccourcit et disparaît avec elle.
    #[serde(default)]
    pub sous_titre: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SousTitre {
    pub debut: Images,
    pub duree: Images,
    pub texte: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Musique {
    pub id: Id,
    /// `Sons` ou `Musique`.
    pub piste: Piste,
    pub media: Id,
    pub debut: Images,
    pub depuis: Images,
    pub duree: Images,
    pub volume: f32,
    /// Images pour monter depuis le silence, et y retourner.
    #[serde(default)]
    pub fondu: (Images, Images),
}

impl Musique {
    /// Force à l'image `t` d'un film qui finit à `fin` : le fondu de fin suit ce qu'on entend.
    pub fn force(&self, t: Images, fin: Images) -> f32 {
        let reste = fin.saturating_sub(self.debut);
        let mut f = self.fondu;
        // Coupée par la fin du film sans fondu réglé : elle s'éteint au lieu de s'arrêter net.
        if self.piste == Piste::Musique && f.1 == 0 && self.duree > reste {
            f.1 = IMAGES_PAR_SECONDE;
        }
        self.volume * fondu(t.saturating_sub(self.debut), self.duree.min(reste), f)
    }
}

/// Un morceau de motion : des calques qui vont ensemble. Un seul bloc dans le montage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: Id,
    /// Vide : elle porte son rang et son premier texte.
    #[serde(default)]
    pub nom: String,
    /// Un calque placé avant la fait commencer plus tôt. Le dernier calque donne sa fin.
    pub debut: Images,
    /// Clé commune à des copies liées. Sans elle, son propre numéro.
    #[serde(default)]
    pub lien: Option<Id>,
    /// Seulement dans Médias : elle ne se voit pas dans le film.
    #[serde(default)]
    pub rangee: bool,
    /// Une forme ou un autocollant posé d'un geste dans le montage. Voir [`Projet::element`].
    #[serde(default)]
    pub element: bool,
}

/// Longueur montrée pour une scène encore vide.
const SCENE_VIDE: Images = 5 * IMAGES_PAR_SECONDE;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Projet {
    pub version: u32,
    pub format: Format,
    pub medias: Vec<Media>,
    pub clips: Vec<Clip>,
    pub titres: Vec<Titre>,
    pub musiques: Vec<Musique>,
    /// Dessins animés posés sur la vidéo, du dessous au dessus.
    #[serde(default)]
    pub calques: Vec<Calque>,
    #[serde(default)]
    pub scenes: Vec<Scene>,
    /// Pistes masquées ou muettes.
    pub coupees: Vec<Piste>,
    /// Titres, sons et scènes gardent leur image quand les clips bougent.
    #[serde(default = "suivre::oui")]
    pub tout_suit: bool,
    prochain_id: Id,
}

impl Projet {
    pub fn nouveau(format: Format) -> Self {
        Self {
            version: VERSION,
            format,
            medias: vec![],
            clips: vec![],
            titres: vec![],
            musiques: vec![],
            calques: vec![],
            scenes: vec![],
            coupees: vec![],
            tout_suit: true,
            prochain_id: 1,
        }
    }

    /// Relit un fichier de projet, et refuse un contenu qui ferait planter la suite.
    pub fn lire(json: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Entete {
            version: u32,
        }
        let abime = |e| format!("Ce fichier de projet est abîmé ({e}).");
        let v = serde_json::from_str::<Entete>(json).map_err(abime)?.version;
        if v > VERSION {
            return Err("Ce projet vient d'une version plus récente du logiciel. Mettez le logiciel à jour, puis rouvrez-le.".into());
        }
        let mut p: Self = serde_json::from_str(json).map_err(abime)?;
        // Sans ça, une ancienne version relirait ce film en perdant ses calques.
        p.version = VERSION;
        if v < 3 && !p.calques.is_empty() {
            let id = p.prochain_id;
            p.prochain_id = id.saturating_add(1);
            p.scenes = vec![Scene::neuve(id, p.calques.iter().map(|c| c.debut).min().unwrap_or(0))];
            p.calques.iter_mut().for_each(|c| c.scene = id);
        }
        p.verifier().map_err(|e| format!("Ce fichier de projet est abîmé ({e})."))?;
        Ok(p)
    }

    pub fn ecrire(&self) -> String {
        serde_json::to_string_pretty(self).expect("un projet s'écrit toujours en JSON")
    }

    fn verifier(&self) -> Result<(), String> {
        let mut ids: Vec<Id> = (self.medias.iter().map(|x| x.id))
            .chain(self.clips.iter().map(|x| x.id))
            .chain(self.titres.iter().map(|x| x.id))
            .chain(self.musiques.iter().map(|x| x.id))
            .chain(self.calques.iter().map(|x| x.id))
            .chain(self.scenes.iter().map(|x| x.id))
            .collect();
        if self.scenes.iter().any(|s| s.lien.is_some_and(|l| l >= self.prochain_id)) {
            return Err("lien inconnu entre deux scènes".into());
        }
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() != total || ids.last().is_some_and(|m| *m >= self.prochain_id) {
            return Err("identifiants en double".into());
        }
        for (id, media, depuis, duree) in (self.clips.iter().map(|c| (c.id, c.media, c.depuis, c.couvre())))
            .chain(self.musiques.iter().map(|m| (m.id, m.media, m.depuis, m.duree)))
        {
            let m = self.media(media).ok_or(format!("l'élément {id} n'a plus son fichier"))?;
            let tient = m.genre == Genre::Image
                || depuis.checked_add(duree).is_some_and(|fin| fin <= m.duree);
            if duree == 0 || !tient {
                return Err(format!("l'élément {id} dépasse son fichier"));
            }
        }
        // Mêmes limites que les actions : une valeur folle ferait planter le dessin ou le son.
        if !self.clips.iter().all(|c| action::VOLUMES.contains(&c.volume) && action::ZOOMS.contains(&c.zoom) && action::LUMIERES.contains(&c.lumiere))
            || self.clips.iter().any(|c| c.enchaine > action::FONDU_MAX || !VITESSES.contains(&c.vitesse) || !c.bien_cadre() || c.filtre.is_some_and(|f| !f.correct()))
            || self.clips.iter().map(|c| c.fondu).chain(self.musiques.iter().map(|m| m.fondu)).any(|(d, f)| d.max(f) > action::FONDU_MAX)
            || !self.musiques.iter().all(|m| action::VOLUMES.contains(&m.volume) && m.debut <= action::TEMPS_MAX)
        {
            return Err("réglage hors limites".into());
        }
        if self.scenes.iter().any(|s| s.debut > action::TEMPS_MAX) || self.medias.iter().any(|m| !m.proportion.is_finite() || m.proportion < 0.0) {
            return Err("réglage hors limites".into());
        }
        if let Some(c) = self.calques.iter().find(|c| self.lien_du_calque(c).is_err()) {
            return Err(format!("le calque {} n'a plus sa scène ou sa photo", c.id));
        }
        let titres = self.titres.iter().find_map(|t| action::verifier_titre(t).err());
        let scenes = self.scenes.iter().find_map(|s| action::verifier_nom(&s.nom).err());
        if let Some(e) = titres.or(scenes).or_else(|| self.calques.iter().find_map(|c| c.verifier().err())) {
            return Err(e.to_string());
        }
        Ok(())
    }

    pub fn active(&self, piste: Piste) -> bool {
        !self.coupees.contains(&piste)
    }

    /// Les fichiers dont le film a vraiment besoin.
    pub fn medias_utiles(&self) -> impl Iterator<Item = &Media> {
        self.medias.iter().filter(|m| {
            self.clips.iter().any(|c| c.media == m.id)
                || self.musiques.iter().any(|s| s.media == m.id)
                || self.calques_poses().any(|c| c.media == Some(m.id))
        })
    }

    /// Ce fichier sert dans le film, ou dans une scène qui attend dans Médias.
    pub fn sert(&self, media: Id) -> bool {
        self.medias_utiles().any(|m| m.id == media) || self.calques.iter().any(|c| c.media == Some(media))
    }

    /// La piste d'un son : celle de son import, sinon celle où il sert déjà.
    pub fn piste_du_son(&self, media: Id) -> Piste {
        (self.media(media).and_then(|m| m.piste))
            .or_else(|| self.musiques.iter().find(|m| m.media == media).map(|m| m.piste))
            .unwrap_or(Piste::Musique)
    }

    pub fn media(&self, id: Id) -> Option<&Media> {
        self.medias.iter().find(|m| m.id == id)
    }

    /// Début et durée d'une scène.
    pub fn bornes(&self, scene: Id) -> (Images, Images) {
        let siens = || self.calques.iter().filter(|c| c.scene == scene);
        let depart = self.scenes.iter().filter(|s| s.id == scene).map(|s| s.debut);
        let debut = siens().map(|c| c.debut).chain(depart).min().unwrap_or(0);
        (debut, siens().map(|c| c.debut + c.duree).max().map_or(SCENE_VIDE, |fin| fin - debut))
    }

    /// La scène visible à `image`. La dernière créée passe devant ; un élément n'en est pas une.
    pub fn scene_a(&self, image: Images) -> Option<Id> {
        self.scenes.iter().rev().filter(|s| !s.rangee && self.element(s.id).is_none()).map(|s| s.id).find(|s| {
            let (d, l) = self.bornes(*s);
            (d..d + l).contains(&image)
        })
    }

    fn lien_du_calque(&self, c: &Calque) -> Result<(), Refus> {
        let photo = c.media.and_then(|m| self.media(m)).is_some_and(|m| m.genre == Genre::Image);
        if !self.scenes.iter().any(|s| s.id == c.scene) {
            return Err(Refus("Cette scène n'existe plus."));
        }
        if (c.forme == Forme::Image) != photo { Err(Refus("Ce calque a besoin d'une photo importée.")) } else { Ok(()) }
    }

    /// Longueur du film. Une musique plus longue que les images est coupée à la fin du film ;
    /// un titre ou un calque peut le prolonger, sur fond noir.
    pub fn duree(&self) -> Images {
        let clips = self.fin_des_clips();
        let titres = self.titres.iter().map(|t| t.debut + t.duree);
        titres.chain(self.calques_poses().map(|c| c.debut + c.duree)).fold(clips, Images::max)
    }

    /// Là où finit la suite des clips.
    pub fn fin_des_clips(&self) -> Images {
        self.clips_places().last().map_or(0, |(d, c)| d + c.duree)
    }

    /// Les clips avec l'image du film où chacun commence.
    pub fn clips_places(&self) -> impl Iterator<Item = (Images, &Clip)> {
        self.places().map(|p| (p.debut, p.clip))
    }

    /// Le clip visible à `image`, avec son début.
    pub fn clip_a(&self, image: Images) -> Option<(Images, &Clip)> {
        self.clips_places().find(|(d, c)| (*d..d + c.duree).contains(&image))
    }

    /// Les titres visibles à `image`, du dessous au dessus.
    pub fn titres_a(&self, image: Images) -> impl Iterator<Item = &Titre> {
        self.titres.iter().filter(move |t| (t.debut..t.debut + t.duree).contains(&image))
    }

    /// Les calques visibles à `image`, du dessous au dessus.
    pub fn calques_a(&self, image: Images) -> impl Iterator<Item = &Calque> {
        self.calques.iter().filter(move |c| self.active(Piste::Motion) && c.visible && (c.debut..c.debut + c.duree).contains(&image) && !self.est_rangee(c.scene))
    }
}

#[cfg(test)]
mod tests_musique {
    use super::*;

    #[test]
    fn une_musique_plus_longue_que_le_film_s_eteint_avec_lui() {
        let m = Musique { id: 1, piste: Piste::Musique, media: 1, debut: 100, depuis: 0, duree: 1000, volume: 0.5, fondu: (0, 60) };
        let force = |t| m.force(t, 400);
        assert_eq!([force(340), force(370), force(400)], [0.5, 0.25, 0.0]);
        // Un film plus long que la musique : rien ne change.
        assert_eq!((m.force(400, 9000), m.force(1100, 9000)), (0.5, 0.0));
    }

    #[test]
    fn une_musique_coupee_par_la_fin_du_film_s_eteint_meme_sans_reglage() {
        let mut m = Musique { id: 1, piste: Piste::Musique, media: 1, debut: 0, depuis: 0, duree: 1000, volume: 1.0, fondu: (0, 0) };
        assert_eq!([m.force(270, 300), m.force(285, 300), m.force(300, 300)], [1.0, 0.5, 0.0]);
        // Elle finit avant le film, ou c'est un bruitage : rien n'est ajouté.
        assert_eq!(m.force(999, 1000), 1.0);
        m.piste = Piste::Sons;
        assert_eq!(m.force(299, 300), 1.0);
    }
}
