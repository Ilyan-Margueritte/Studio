//! Toutes les modifications possibles d'un projet. Interface, ligne de commande et agent passent
//! par [`Projet::appliquer`], et par rien d'autre.

use super::*;

/// Durée d'une image fixe posée dans le film, et d'un titre neuf : 3 secondes.
const DUREE_FIXE: Images = 3 * IMAGES_PAR_SECONDE;
/// Aucun morceau plus court : il deviendrait impossible à attraper à la souris.
pub const DUREE_MIN: Images = 3;
/// 10 heures : au-delà, c'est une erreur de saisie.
pub(crate) const TEMPS_MAX: Images = 10 * 3600 * IMAGES_PAR_SECONDE;

/// 10 secondes.
pub const FONDU_MAX: Images = 10 * IMAGES_PAR_SECONDE;
pub const VOLUMES: std::ops::RangeInclusive<f32> = 0.0..=2.0;
pub const ZOOMS: std::ops::RangeInclusive<f32> = 0.3..=3.0;
pub const LUMIERES: std::ops::RangeInclusive<f32> = 0.4..=1.7;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    ChangerFormat { format: Format },
    /// Ajoute le fichier et le pose à la fin du film (ou au début, pour une musique).
    /// `bruitage` pose plutôt un son sur la piste Sons, à cette image.
    Importer {
        chemin: PathBuf,
        genre: Genre,
        duree: Images,
        a_du_son: bool,
        #[serde(default)]
        bruitage: Option<Images>,
        #[serde(default)]
        proportion: f64,
        /// Pose une photo dans un calque Motion, à cette image, plutôt que dans la piste vidéo.
        #[serde(default)]
        calque: Option<Images>,
    },
    /// Pose une nouvelle fois un fichier déjà importé : à la fin du film pour une vidéo ou une
    /// image, à `debut` pour un son.
    Poser { media: Id, debut: Images, piste: Piste },
    /// Pose une vidéo ou une photo déjà importée à cette image du film. Au milieu d'un clip, il est
    /// coupé en deux.
    Inserer { media: Id, image: Images },
    /// Remplace un fichier déplacé par `chemin`. Tout ce qui s'en sert suit.
    RetrouverMedia {
        id: Id,
        chemin: PathBuf,
        genre: Genre,
        duree: Images,
        a_du_son: bool,
        #[serde(default)]
        proportion: f64,
    },
    /// Oublie un fichier qui ne sert nulle part dans le film.
    RetirerMedia { id: Id },
    /// Coupe en deux le clip visible à cette image du film, ou le son `id`.
    Couper {
        image: Images,
        #[serde(default)]
        id: Option<Id>,
    },
    /// Donne au clip la place `rang` dans la suite (0 = premier).
    DeplacerClip { id: Id, rang: usize },
    /// Change la partie utilisée d'un clip ou d'une musique.
    Rogner { id: Id, depuis: Images, duree: Images },
    /// Change le début d'un titre, d'une musique, d'un calque ou de toute une scène.
    Deplacer { id: Id, debut: Images },
    /// De 0 (muet) à 2 (deux fois plus fort).
    Volume { id: Id, volume: f32 },
    /// Fait venir du noir et y retourner un clip, avec son bruit. Pour un son : du silence.
    Fondre { id: Id, debut: Images, fin: Images },
    /// Mélange ce clip avec celui d'avant pendant `duree` images. 0 : ils se suivent sans mélange.
    /// Les deux se chevauchent : le film dure d'autant moins.
    Enchainer { id: Id, duree: Images },
    /// Choisit la transition entre ce clip et celui d'avant. Sans mélange entre eux, en pose un d'une seconde.
    ChangerTransition { id: Id, transition: Transition },
    /// Donne un filtre de couleur à un clip, avec sa force de 0 à 1. Sans `style`, l'enlève.
    Filtrer {
        id: Id,
        #[serde(default)]
        style: Option<StyleFiltre>,
        #[serde(default = "crate::filtre::entiere")]
        force: f32,
    },
    /// Place l'image du clip dans le cadre, de 0 à 1. Sans effet là où elle remplit tout juste le cadre.
    CadrerClip { id: Id, x: f32, y: f32 },
    /// Zoom lent, du début à la fin du clip : agrandissements de 1 à 1,5. Deux fois 1 l'enlève.
    ZoomerLentement { id: Id, debut: f32, fin: f32 },
    /// Titres, sons et scènes suivent-ils les clips ?
    Suivre { oui: bool },
    /// Vitesse d'un clip, de 0,25 à 4 fois. Montre la même partie du fichier : le clip raccourcit ou s'allonge.
    Vitesse { id: Id, vitesse: f32 },
    /// Agrandissement et lumière d'un clip.
    ReglerClip { id: Id, zoom: f32, lumiere: f32 },
    /// Masque ou rend muette une piste.
    CouperPiste { piste: Piste, coupee: bool },
    AjouterTitre { debut: Images, texte: String, style: StyleTitre },
    /// Pose des sous-titres, tous ou aucun.
    AjouterSousTitres { titres: Vec<SousTitre> },
    /// Remplace tout le contenu du titre qui a le même identifiant.
    ModifierTitre { titre: Titre },
    /// Ajoute une scène Motion vide.
    AjouterScene { debut: Images },
    /// Range une scène toute faite dans Médias. Avec `debut`, elle entre aussi dans le montage.
    /// Ses calques s'écrivent en court (voir [`Calque::lire_court`]) et comptent leur temps depuis son début.
    CreerScene {
        #[serde(default)]
        nom: String,
        #[serde(deserialize_with = "crate::scenes::lire_calques")]
        calques: Vec<Calque>,
        #[serde(default)]
        debut: Option<Images>,
    },
    /// Pose une forme, une flèche ou un autocollant sur la vidéo : un seul calque, sans scène à gérer.
    /// Il s'écrit en court, comme dans `creer_scene`, et finit au plus tard avec les images.
    AjouterElement {
        debut: Images,
        #[serde(deserialize_with = "crate::scenes::lire_calque")]
        calque: Calque,
    },
    /// Pose dans le montage une scène de Médias. Déjà posée : une copie liée de plus, qui change avec elle.
    PoserScene { id: Id, debut: Images },
    /// Enlève une scène du montage. Elle reste dans Médias.
    RangerScene { id: Id },
    /// Rend une copie indépendante : elle ne change plus avec les autres.
    DetacherScene { id: Id },
    /// Change la durée d'une scène : les calques qui vont jusqu'au bout suivent.
    EtirerScene { id: Id, duree: Images },
    /// Copie un clip, un titre, un son, un calque ou une scène. La copie suit l'original,
    /// sauf un calque : il se pose par-dessus.
    Dupliquer { id: Id },
    /// Colle des éléments copiés, le premier à `image`. Des clips se glissent entre deux clips.
    /// Des calques rejoignent `scene`, sinon celle qu'on voit à cette image, sinon une neuve.
    Coller {
        morceaux: Morceaux,
        image: Images,
        #[serde(default)]
        scene: Option<Id>,
    },
    /// Ajoute un calque animable, au-dessus des autres. Sans `scene`, il rejoint celle qui est
    /// visible à `debut`, ou en crée une. `media` : la photo d'un calque `image`.
    AjouterCalque {
        debut: Images,
        forme: Forme,
        #[serde(default)]
        scene: Option<Id>,
        #[serde(default)]
        media: Option<Id>,
    },
    /// Remplace tout le contenu du calque qui a le même identifiant.
    ModifierCalque { calque: Calque },
    /// Change un réglage d'un calque. Avec `image` (du film), pose une image clé à ce moment.
    ReglerCalque {
        id: Id,
        propriete: Propriete,
        valeur: f64,
        #[serde(default)]
        image: Option<Images>,
    },
    /// Donne à un calque un effet d'entrée, de sortie ou continu. Sans `effet`, l'enlève.
    /// Vaut aussi pour un titre, sauf en continu.
    AnimerCalque {
        id: Id,
        moment: Moment,
        effet: Option<Effet>,
        #[serde(default)]
        duree: Option<Images>,
    },
    /// Donne au calque la place `rang` dans la pile (0 = tout au fond).
    OrdonnerCalque { id: Id, rang: usize },
    Supprimer { id: Id },
    /// Donne un nom à un calque ou à une scène. Vide : le nom automatique revient.
    Renommer { id: Id, nom: String },
}

/// Pourquoi une action n'a pas été faite, en clair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refus(pub &'static str);

impl std::fmt::Display for Refus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for Refus {}

pub(crate) const INTROUVABLE: Refus = Refus("Cet élément n'existe plus.");
pub(crate) const TROP_COURT: Refus = Refus("Ce morceau serait trop court.");
pub(crate) const TROP_LOIN: Refus = Refus("Ce moment est trop loin dans le film.");

pub(crate) fn verifier_nom(nom: &str) -> Result<(), Refus> {
    if nom.chars().count() > 80 || nom.contains(char::is_control) {
        return Err(Refus("Ce nom est trop long. Choisissez-en un plus court, sur une seule ligne."));
    }
    Ok(())
}

pub(crate) fn verifier_titre(t: &Titre) -> Result<(), Refus> {
    if t.duree < DUREE_MIN {
        return Err(TROP_COURT);
    }
    if t.debut > TEMPS_MAX || t.duree > TEMPS_MAX {
        return Err(TROP_LOIN);
    }
    let (x, y) = t.position;
    if !(0.01..=1.0).contains(&t.taille) || !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
        return Err(Refus("Le texte sortirait de l'image."));
    }
    if t.texte.chars().count() > 500 {
        return Err(Refus("Ce titre est trop long."));
    }
    crate::passages::verifier([t.entree, t.sortie])
}

fn titre_neuf(id: Id, debut: Images, duree: Images, texte: String, style: StyleTitre) -> Titre {
    let blanc = [255, 255, 255];
    let (taille, position, couleur, fond, animation) = match style {
        StyleTitre::Simple => (0.09, (0.5, 0.82), blanc, None, Animation::Apparait),
        StyleTitre::Bandeau => (0.08, (0.5, 0.84), [23, 24, 28], Some([249, 200, 14]), Animation::Glisse),
        StyleTitre::Grand => (0.2, (0.5, 0.5), blanc, None, Animation::Rebondit),
        StyleTitre::SousTitre => (0.055, (0.5, 0.92), blanc, Some([23, 24, 28]), Animation::Aucune),
    };
    Titre { id, debut, duree, texte, police: "Jost".into(), couleur, fond, taille, position, animation, entree: None, sortie: None, sous_titre: false }
}

impl Projet {
    /// Fait l'action, ou refuse sans rien changer. Rend l'identifiant de l'élément créé.
    pub fn appliquer(&mut self, action: Action) -> Result<Option<Id>, Refus> {
        let (lies, suit) = (self.scenes.iter().any(|s| s.lien.is_some()), self.tout_suit && self.bouge_les_clips(&action));
        if !lies && !suit {
            return self.changer(action);
        }
        // Une copie liée peut refuser ce que l'original accepte : on essaie à côté.
        let mut essai = self.clone();
        let id = essai.changer(action)?;
        essai.accorder(self)?;
        if suit {
            essai.suivre(self);
        }
        *self = essai;
        Ok(id)
    }

    /// L'action seule, sans les copies liées ni ce qui suit les clips.
    pub(crate) fn changer(&mut self, action: Action) -> Result<Option<Id>, Refus> {
        match action {
            Action::ChangerFormat { format } => self.format = format,
            Action::Importer { chemin, genre, duree, a_du_son, bruitage, proportion, calque } => {
                if genre != Genre::Image && duree < DUREE_MIN {
                    return Err(Refus("Ce fichier est vide ou trop court."));
                }
                if duree > TEMPS_MAX {
                    return Err(Refus("Ce fichier est trop long."));
                }
                if !proportion.is_finite() || proportion < 0.0 {
                    return Err(Refus("Les dimensions de cette image sont illisibles."));
                }
                if calque.is_some_and(|d| d > TEMPS_MAX) {
                    return Err(TROP_LOIN);
                }
                if calque.is_some() && genre != Genre::Image {
                    return Err(Refus("Seule une photo va dans un calque. Ajoutez les vidéos dans le montage."));
                }
                let media = self.id();
                let son = if bruitage.is_some() { Piste::Sons } else { Piste::Musique };
                let piste = (genre == Genre::Son).then_some(son);
                self.medias.push(Media { id: media, chemin, genre, duree, a_du_son, proportion, piste });
                if let Some(debut) = calque {
                    return self.changer(Action::AjouterCalque { debut, forme: Forme::Image, scene: None, media: Some(media) });
                }
                let piste = match (genre, bruitage) {
                    (Genre::Son, Some(_)) => Piste::Sons,
                    (Genre::Son, None) => Piste::Musique,
                    _ => Piste::Video,
                };
                return self.poser(media, bruitage.unwrap_or(0), piste).map(Some);
            }
            Action::Poser { media, debut, piste } => return self.poser(media, debut, piste).map(Some),
            Action::Inserer { media, image } => return self.inserer(media, image).map(Some),
            Action::RetrouverMedia { id, chemin, genre, duree, a_du_son, proportion } => {
                let rang = self.medias.iter().position(|m| m.id == id).ok_or(INTROUVABLE)?;
                if genre != self.medias[rang].genre {
                    return Err(Refus("Ce n'est pas le même genre de fichier. Choisissez le fichier d'origine."));
                }
                if duree > TEMPS_MAX || !proportion.is_finite() || proportion < 0.0 {
                    return Err(Refus("Ce fichier ne convient pas. Choisissez le fichier d'origine."));
                }
                let bouts = (self.clips.iter().map(|c| (c.media, c.depuis, c.couvre()))).chain(self.musiques.iter().map(|m| (m.media, m.depuis, m.duree)));
                if genre != Genre::Image && bouts.into_iter().any(|(m, depuis, long)| m == id && depuis + long > duree) {
                    return Err(Refus("Ce fichier est plus court que le morceau utilisé dans le film. Choisissez le fichier d'origine."));
                }
                let m = &mut self.medias[rang];
                (m.chemin, m.duree, m.a_du_son, m.proportion) = (chemin, duree, a_du_son, proportion);
            }
            Action::RetirerMedia { id } => {
                if self.media(id).is_none() {
                    return Err(INTROUVABLE);
                }
                if self.sert(id) {
                    return Err(Refus("Ce fichier sert dans le film. Supprimez d'abord ses morceaux."));
                }
                self.medias.retain(|m| m.id != id);
            }
            Action::ReglerClip { id, zoom, lumiere } => {
                if !ZOOMS.contains(&zoom) || !LUMIERES.contains(&lumiere) {
                    return Err(Refus("Ce réglage est hors limites."));
                }
                let c = self.clips.iter_mut().find(|c| c.id == id).ok_or(INTROUVABLE)?;
                (c.zoom, c.lumiere) = (zoom, lumiere);
            }
            Action::CouperPiste { piste, coupee } => {
                self.coupees.retain(|p| *p != piste);
                if coupee {
                    self.coupees.push(piste);
                }
            }
            Action::Couper { image, id: Some(id) } => {
                let rang = self.musiques.iter().position(|m| m.id == id).ok_or(INTROUVABLE)?;
                let m = &self.musiques[rang];
                let gauche = image.saturating_sub(m.debut);
                if gauche < DUREE_MIN || m.duree.saturating_sub(gauche) < DUREE_MIN {
                    return Err(Refus("Placez le curseur sur le son, plus loin du bord, pour le couper."));
                }
                let neuf = self.id();
                let mut droite = self.musiques[rang].clone();
                (droite.id, droite.debut, droite.fondu.0) = (neuf, image, 0);
                droite.depuis += gauche;
                droite.duree -= gauche;
                (self.musiques[rang].duree, self.musiques[rang].fondu.1) = (gauche, 0);
                self.musiques.insert(rang + 1, droite);
                return Ok(Some(neuf));
            }
            Action::Fondre { id, debut, fin } => {
                if debut > FONDU_MAX || fin > FONDU_MAX {
                    return Err(Refus("Ce fondu est trop long."));
                }
                let clip = self.clips.iter_mut().find(|c| c.id == id).map(|c| &mut c.fondu);
                let fondu = clip.or_else(|| self.musiques.iter_mut().find(|m| m.id == id).map(|m| &mut m.fondu));
                *fondu.ok_or(INTROUVABLE)? = (debut, fin);
            }
            Action::CadrerClip { id, x, y } => self.cadrer(id, |c| c.cadre = (x, y))?,
            Action::ZoomerLentement { id, debut, fin } => self.cadrer(id, |c| c.zoom_lent = (debut, fin))?,
            Action::Suivre { oui } => self.tout_suit = oui,
            Action::Vitesse { id, vitesse } => self.regler_la_vitesse(id, vitesse)?,
            Action::Enchainer { id, duree } => self.enchainer(id, duree)?,
            Action::ChangerTransition { id, transition } => self.changer_transition(id, transition)?,
            Action::Filtrer { id, style, force } => {
                let filtre = style.map(|style| Filtre { style, force });
                if filtre.is_some_and(|f| !f.correct()) {
                    return Err(Refus("La force d'un filtre va de 0 à 1."));
                }
                self.clips.iter_mut().find(|c| c.id == id).ok_or(INTROUVABLE)?.filtre = filtre;
            }
            Action::Couper { image, id: None } => {
                let p = self.places_a(image).next().ok_or(Refus("Il n'y a pas de vidéo à couper ici."))?;
                if self.places_a(image).count() > 1 {
                    return Err(Refus("Un fondu enchaîné passe ici. Placez la barre un peu plus loin pour couper."));
                }
                let (id, gauche) = (p.clip.id, image - p.debut);
                // Au ras d'un fondu enchaîné, couper le raccourcirait.
                if gauche < p.entree + DUREE_MIN || p.fin() - image < p.sortie + DUREE_MIN {
                    return Err(Refus("Placez le curseur plus loin du bord pour couper."));
                }
                let neuf = self.id();
                let rang = self.clips.iter().position(|c| c.id == id).expect("trouvé juste avant");
                let mut droite = self.clips[rang].clone();
                droite.id = neuf;
                // Le zoom lent continue d'un morceau à l'autre.
                let zoom = droite.zoom_lent_a(gauche);
                (droite.zoom_lent.0, self.clips[rang].zoom_lent.1) = (zoom, zoom);
                droite.depuis = droite.depuis_decale(gauche.into());
                droite.duree -= gauche;
                // Chaque morceau garde le fondu de son bord.
                (droite.fondu.0, droite.enchaine) = (0, 0);
                (self.clips[rang].duree, self.clips[rang].fondu.1) = (gauche, 0);
                self.clips.insert(rang + 1, droite);
                return Ok(Some(neuf));
            }
            Action::DeplacerClip { id, rang } => {
                let ancien = self.clips.iter().position(|c| c.id == id).ok_or(INTROUVABLE)?;
                let clip = self.clips.remove(ancien);
                self.clips.insert(rang.min(self.clips.len()), clip);
            }
            Action::Rogner { id, depuis, duree } => {
                if duree < DUREE_MIN {
                    return Err(TROP_COURT);
                }
                let media = (self.clips.iter().map(|c| (c.id, c.media)))
                    .chain(self.musiques.iter().map(|m| (m.id, m.media)))
                    .find_map(|(i, m)| (i == id).then_some(m))
                    .and_then(|m| self.media(m))
                    .ok_or(INTROUVABLE)?;
                // Un clip accéléré montre plus d'images du fichier que du film.
                let montre = self.clips.iter().find(|c| c.id == id).map_or(duree, |c| Clip { duree, ..c.clone() }.couvre());
                let max = if media.genre == Genre::Image { TEMPS_MAX } else { media.duree };
                if duree > TEMPS_MAX || depuis.checked_add(montre).is_none_or(|fin| fin > max) {
                    return Err(Refus("Le fichier d'origine n'est pas assez long."));
                }
                if let Some(c) = self.clips.iter_mut().find(|c| c.id == id) {
                    (c.depuis, c.duree) = (depuis, duree);
                } else if let Some(m) = self.musiques.iter_mut().find(|m| m.id == id) {
                    (m.depuis, m.duree) = (depuis, duree);
                }
            }
            Action::Deplacer { id, debut } => {
                if debut > TEMPS_MAX {
                    return Err(TROP_LOIN);
                }
                if self.est_rangee(id) {
                    return Err(Refus("Cette scène est seulement dans Médias. Posez-la d'abord dans le montage."));
                }
                if self.scenes.iter().any(|s| s.id == id) {
                    return self.deplacer_scene(id, debut).map(|()| None);
                }
                *(self.titres.iter_mut().map(|t| (t.id, &mut t.debut)))
                    .chain(self.musiques.iter_mut().map(|m| (m.id, &mut m.debut)))
                    .chain(self.calques.iter_mut().map(|c| (c.id, &mut c.debut)))
                    .find_map(|(i, d)| (i == id).then_some(d))
                    .ok_or(INTROUVABLE)? = debut;
            }
            Action::Volume { id, volume } => {
                if !VOLUMES.contains(&volume) {
                    return Err(Refus("Le volume va de 0 à 200 %."));
                }
                *(self.clips.iter_mut().map(|c| (c.id, &mut c.volume)))
                    .chain(self.musiques.iter_mut().map(|m| (m.id, &mut m.volume)))
                    .find_map(|(i, v)| (i == id).then_some(v))
                    .ok_or(INTROUVABLE)? = volume;
            }
            Action::AjouterTitre { debut, texte, style } => {
                if debut > TEMPS_MAX {
                    return Err(TROP_LOIN);
                }
                let (debut, duree) = self.dans_les_images(debut, DUREE_FIXE);
                let id = self.id();
                self.titres.push(titre_neuf(id, debut, duree, texte, style));
                return Ok(Some(id));
            }
            Action::AjouterSousTitres { titres } => {
                let premier = self.prochain_id;
                let neufs: Vec<_> = (premier..).zip(titres).map(|(id, t)| Titre { sous_titre: true, ..titre_neuf(id, t.debut, t.duree, t.texte, StyleTitre::SousTitre) }).collect();
                neufs.iter().try_for_each(verifier_titre)?;
                self.prochain_id += neufs.len() as Id;
                self.titres.extend(neufs);
            }
            Action::ModifierTitre { titre } => {
                verifier_titre(&titre)?;
                let place = self.titres.iter_mut().find(|t| t.id == titre.id).ok_or(INTROUVABLE)?;
                *place = titre;
            }
            Action::AjouterScene { debut } => {
                if debut > TEMPS_MAX {
                    return Err(TROP_LOIN);
                }
                let id = self.id();
                self.scenes.push(Scene::neuve(id, debut));
                return Ok(Some(id));
            }
            Action::CreerScene { nom, calques, debut } => return self.creer_scene(&nom, calques, debut).map(Some),
            Action::AjouterElement { debut, calque } => return self.ajouter_element(debut, calque).map(Some),
            Action::PoserScene { id, debut } => return self.poser_scene(id, debut).map(Some),
            Action::RangerScene { id } => self.ranger_scene(id)?,
            Action::DetacherScene { id } => self.detacher_scene(id)?,
            Action::EtirerScene { id, duree } => {
                let (debut, ancienne) = self.bornes(id);
                let (avant, fin) = (debut + ancienne, debut.saturating_add(duree));
                if fin > TEMPS_MAX {
                    return Err(TROP_LOIN);
                }
                let mut siens: Vec<_> = self.calques.iter_mut().filter(|c| c.scene == id).collect();
                if siens.is_empty() {
                    return Err(Refus("Cette scène est vide."));
                }
                if siens.iter().any(|c| c.debut + DUREE_MIN > fin) {
                    return Err(Refus("Un calque de cette scène commence après ce moment."));
                }
                for c in &mut siens {
                    if c.debut + c.duree == avant || c.debut + c.duree > fin {
                        c.rogner(c.debut, fin - c.debut);
                    }
                }
            }
            Action::Dupliquer { id } => return self.dupliquer(id).map(Some),
            Action::Coller { morceaux, image, scene } => return self.coller(morceaux, image, scene),
            Action::AjouterCalque { debut, forme, scene, media } => {
                if debut > TEMPS_MAX {
                    return Err(TROP_LOIN);
                }
                let id = self.prochain_id;
                let trouvee = scene.or_else(|| self.scene_a(debut));
                // Le numéro du calque d'abord, puis celui de sa scène neuve.
                let c = Calque::nouveau(id, trouvee.unwrap_or(id + 1), debut, forme, media);
                if trouvee.is_none() {
                    self.scenes.push(Scene::neuve(id + 1, debut));
                }
                if let Err(e) = self.lien_du_calque(&c) {
                    self.scenes.retain(|s| s.id != id + 1);
                    return Err(e);
                }
                self.prochain_id += if trouvee.is_none() { 2 } else { 1 };
                self.calques.push(c);
                return Ok(Some(id));
            }
            Action::ModifierCalque { mut calque } => {
                calque.verifier()?;
                let ancien = self.calque(calque.id)?;
                if calque.scene == 0 {
                    calque.scene = ancien.scene;
                }
                if calque.nom.is_empty() {
                    calque.nom.clone_from(&ancien.nom);
                }
                if calque.forme == Forme::Image && calque.media.is_none() {
                    calque.media = ancien.media;
                }
                self.lien_du_calque(&calque)?;
                let place = self.calque(calque.id)?;
                *place = calque;
            }
            Action::ReglerCalque { id, propriete, valeur, image } => {
                let c = self.calque(id)?;
                let mut neuf = c.clone();
                match image {
                    None => neuf.valeur_mut(propriete).base = valeur,
                    Some(i) if (c.debut..c.debut + c.duree).contains(&i) => neuf.poser_cle(propriete, i - c.debut, valeur),
                    Some(_) => return Err(Refus("Ce calque n'est pas visible à ce moment.")),
                }
                neuf.verifier()?;
                *c = neuf;
            }
            Action::AnimerCalque { id, moment, effet, duree } => {
                if let Some(t) = self.titres.iter_mut().find(|t| t.id == id) {
                    let mut neuf = t.clone();
                    neuf.animer(moment, effet, duree)?;
                    verifier_titre(&neuf)?;
                    *t = neuf;
                    return Ok(None);
                }
                let c = self.calque(id)?;
                let mut neuf = c.clone();
                neuf.animer(moment, effet, duree)?;
                neuf.verifier()?;
                *c = neuf;
            }
            Action::OrdonnerCalque { id, rang } => {
                let i = self.calques.iter().position(|c| c.id == id).ok_or(INTROUVABLE)?;
                let c = self.calques.remove(i);
                self.calques.insert(rang.min(self.calques.len()), c);
            }
            Action::Supprimer { id } => {
                let nombre = |p: &Self| p.clips.len() + p.titres.len() + p.musiques.len() + p.calques.len() + p.scenes.len();
                let avant = nombre(self);
                self.clips.retain(|c| c.id != id);
                self.titres.retain(|t| t.id != id);
                self.musiques.retain(|m| m.id != id);
                let element = self.scene_de_l_element(id);
                self.calques.retain(|c| c.id != id && c.scene != id);
                self.scenes.retain(|s| s.id != id && Some(s.id) != element);
                if avant == nombre(self) {
                    return Err(INTROUVABLE);
                }
            }
            Action::Renommer { id, nom } => {
                let nom = nom.trim();
                verifier_nom(nom)?;
                let place = self.calques.iter_mut().filter(|c| c.id == id).map(|c| &mut c.nom)
                    .chain(self.scenes.iter_mut().filter(|s| s.id == id).map(|s| &mut s.nom))
                    .next().ok_or(INTROUVABLE)?;
                *place = nom.to_owned();
            }
        }
        Ok(None)
    }

    fn calque(&mut self, id: Id) -> Result<&mut Calque, Refus> {
        self.calques.iter_mut().find(|c| c.id == id).ok_or(INTROUVABLE)
    }

    fn dupliquer(&mut self, id: Id) -> Result<Id, Refus> {
        let neuf = self.prochain_id;
        if let Some(i) = self.clips.iter().position(|c| c.id == id) {
            self.clips.insert(i + 1, Clip { id: neuf, enchaine: 0, ..self.clips[i].clone() });
        } else if let Some(t) = self.titres.iter().find(|t| t.id == id).cloned() {
            self.titres.push(Titre { id: neuf, debut: t.debut + t.duree, ..t });
        } else if let Some(m) = self.musiques.iter().find(|m| m.id == id).cloned() {
            self.musiques.push(Musique { id: neuf, debut: m.debut + m.duree, ..m });
        } else if let Some(i) = self.calques.iter().position(|c| c.id == id) {
            self.calques.insert(i + 1, Calque { id: neuf, ..self.calques[i].clone() });
        } else if let Some(s) = self.scenes.iter().find(|s| s.id == id).cloned() {
            let (debut, duree) = self.bornes(id);
            // Une copie libre. Dans Médias, elle commence aussi à zéro.
            let duree = if s.rangee { 0 } else { duree };
            self.scenes.push(Scene { id: neuf, debut: debut + duree, lien: None, ..s });
            let siens: Vec<_> = self.calques.iter().filter(|c| c.scene == id).cloned().collect();
            for (c, numero) in siens.into_iter().zip(neuf + 1..) {
                self.calques.push(Calque { id: numero, scene: neuf, debut: c.debut + duree, ..c });
                self.prochain_id = numero;
            }
        } else {
            return Err(INTROUVABLE);
        }
        self.prochain_id += 1;
        Ok(neuf)
    }

    pub(crate) fn poser(&mut self, media: Id, debut: Images, piste: Piste) -> Result<Id, Refus> {
        let m = self.media(media).ok_or(INTROUVABLE)?;
        let (genre, duree) = (m.genre, m.duree);
        if debut > TEMPS_MAX {
            return Err(TROP_LOIN);
        }
        if (genre == Genre::Son) != matches!(piste, Piste::Sons | Piste::Musique) {
            return Err(Refus("Ce fichier ne va pas sur cette piste."));
        }
        let id = self.id();
        if genre == Genre::Son {
            self.musiques.push(Musique { id, piste, media, debut, depuis: 0, duree, volume: 1.0, fondu: (0, 0) });
        } else {
            let duree = if genre == Genre::Image { DUREE_FIXE } else { duree };
            self.clips.push(Clip { id, media, depuis: 0, duree, volume: 1.0, zoom: 1.0, lumiere: 1.0, fondu: (0, 0), enchaine: 0, vitesse: 1.0, cadre: (0.5, 0.5), zoom_lent: (1.0, 1.0), transition: Transition::default(), filtre: None });
        }
        Ok(id)
    }

    pub(crate) fn id(&mut self) -> Id {
        self.prochain_id += 1;
        self.prochain_id - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(duree: Images) -> Action {
        Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }
    }
    fn morceaux(p: &Projet) -> Vec<(Images, Images, Images)> {
        p.clips_places().map(|(d, c)| (d, c.depuis, c.duree)).collect()
    }

    #[test]
    fn importer_couper_deplacer_supprimer() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(video(300)).unwrap();
        let droite = p.appliquer(Action::Couper { image: 100, id: None }).unwrap().unwrap();
        assert_eq!(morceaux(&p), [(0, 0, 100), (100, 100, 200)]);
        p.appliquer(Action::DeplacerClip { id: droite, rang: 0 }).unwrap();
        assert_eq!(morceaux(&p), [(0, 100, 200), (200, 0, 100)]);
        p.appliquer(Action::Supprimer { id: droite }).unwrap();
        assert_eq!(morceaux(&p), [(0, 0, 100)], "le trou se referme");
        assert_eq!((p.duree(), p.medias_utiles().count()), (100, 1));
        p.appliquer(Action::Supprimer { id: p.clips[0].id }).unwrap();
        assert_eq!((p.medias.len(), p.medias_utiles().count()), (1, 0), "un fichier inutilisé ne bloque pas l'export");
    }

    #[test]
    fn un_nom_se_donne_se_garde_et_s_enleve() {
        let mut p = Projet::nouveau(Format::Paysage);
        let calque = p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None }).unwrap().unwrap();
        let scene = p.scenes[0].id;
        for (id, nom) in [(calque, " Soleil "), (scene, "Intro")] {
            p.appliquer(Action::Renommer { id, nom: nom.into() }).unwrap();
        }
        // Une modification sans nom, comme en envoie un agent, le garde.
        p.appliquer(Action::ModifierCalque { calque: Calque { nom: String::new(), ..p.calques[0].clone() } }).unwrap();
        assert_eq!((p.calques[0].nom.as_str(), p.scenes[0].nom.as_str()), ("Soleil", "Intro"));
        p.appliquer(Action::Dupliquer { id: scene }).unwrap();
        assert_eq!(p.scenes[1].nom, "Intro");
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        for (id, nom) in [(99, "a".into()), (calque, "a\nb".into()), (scene, "a".repeat(81))] {
            assert!(p.appliquer(Action::Renommer { id, nom }).is_err());
        }
        // Un film d'avant les noms s'ouvre pareil.
        for id in [calque, scene, p.scenes[1].id, p.calques[1].id] {
            p.appliquer(Action::Renommer { id, nom: String::new() }).unwrap();
        }
        let mut ancien: serde_json::Value = serde_json::from_str(&p.ecrire()).unwrap();
        for liste in ["calques", "scenes"] {
            for x in ancien[liste].as_array_mut().unwrap() {
                x.as_object_mut().unwrap().remove("nom").unwrap();
            }
        }
        assert_eq!(Projet::lire(&ancien.to_string()).unwrap(), p);
    }

    #[test]
    fn un_refus_ne_change_rien() {
        let mut p = Projet::nouveau(Format::Portrait);
        let clip = p.appliquer(video(90)).unwrap().unwrap();
        let titre = p.appliquer(Action::AjouterTitre { debut: 0, texte: "a".into(), style: StyleTitre::Simple }).unwrap().unwrap();
        let mut hors = p.titres[0].clone();
        hors.taille = f32::NAN;
        let avant = p.clone();
        for a in [
            Action::Couper { image: 1, id: None },
            Action::Couper { image: 90, id: None },
            Action::Rogner { id: clip, depuis: 60, duree: 60 },
            Action::Rogner { id: clip, depuis: u32::MAX, duree: 60 },
            Action::Rogner { id: titre, depuis: 0, duree: 60 },
            Action::Rogner { id: clip, depuis: 0, duree: 0 },
            Action::Volume { id: clip, volume: f32::NAN },
            Action::Volume { id: clip, volume: 3.0 },
            Action::Deplacer { id: titre, debut: u32::MAX },
            Action::Deplacer { id: 99, debut: 0 },
            Action::ModifierTitre { titre: hors },
            Action::Supprimer { id: 99 },
            Action::AjouterSousTitres { titres: vec![SousTitre { debut: 0, duree: 30, texte: "a".into() }, SousTitre { debut: 0, duree: 0, texte: "b".into() }] },
            Action::Poser { media: 99, debut: 0, piste: Piste::Video },
            Action::Poser { media: 1, debut: 0, piste: Piste::Musique },
            Action::ReglerClip { id: clip, zoom: 0.1, lumiere: 1.0 },
            video(0),
        ] {
            assert!(p.appliquer(a.clone()).is_err(), "{a:?}");
            assert_eq!(p, avant, "{a:?}");
        }
    }

    #[test]
    fn une_image_s_allonge_librement_mais_pas_une_video() {
        let mut p = Projet::nouveau(Format::Paysage);
        let photo = Action::Importer { chemin: "p.png".into(), genre: Genre::Image, duree: 0, a_du_son: false, bruitage: None, proportion: 0.0, calque: None };
        let id = p.appliquer(photo).unwrap().unwrap();
        assert_eq!(p.duree(), 90);
        p.appliquer(Action::Rogner { id, depuis: 0, duree: 900 }).unwrap();
        assert_eq!(p.duree(), 900);
    }

    #[test]
    fn les_fondus_suivent_les_bords_quand_on_coupe() {
        let mut p = Projet::nouveau(Format::Paysage);
        let clip = p.appliquer(video(300)).unwrap().unwrap();
        let son = Action::Importer { chemin: "m.mp3".into(), genre: Genre::Son, duree: 300, a_du_son: true, bruitage: None, proportion: 0.0, calque: None };
        let son = p.appliquer(son).unwrap().unwrap();
        for id in [clip, son] {
            p.appliquer(Action::Fondre { id, debut: 30, fin: 60 }).unwrap();
        }
        p.appliquer(Action::Couper { image: 100, id: None }).unwrap();
        p.appliquer(Action::Couper { image: 100, id: Some(son) }).unwrap();
        assert_eq!([p.clips[0].fondu, p.clips[1].fondu], [(30, 0), (0, 60)]);
        let sons: Vec<_> = p.musiques.iter().map(|m| (m.debut, m.depuis, m.duree, m.fondu)).collect();
        assert_eq!(sons, [(0, 0, 100, (30, 0)), (100, 100, 200, (0, 60))]);
        assert!(p.appliquer(Action::Couper { image: 100, id: Some(son) }).is_err());
        assert!(p.appliquer(Action::Fondre { id: clip, debut: 9999, fin: 0 }).is_err());

        assert_eq!([0, 15, 30, 239, 270, 300].map(|t| fondu(t, 300, (30, 60))), [0.0, 0.5, 1.0, 1.0, 0.5, 0.0]);
        assert_eq!(fondu(5, 10, (300, 300)), 1.0, "trop court : chacun prend la moitié");
    }

    #[test]
    fn titres_et_musique() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(video(60)).unwrap();
        let son = Action::Importer { chemin: "m.mp3".into(), genre: Genre::Son, duree: 5000, a_du_son: true, bruitage: None, proportion: 0.0, calque: None };
        let son = p.appliquer(son).unwrap().unwrap();
        assert_eq!(p.duree(), 60, "la musique n'allonge pas le film");
        p.appliquer(Action::Volume { id: son, volume: 0.5 }).unwrap();
        p.appliquer(Action::AjouterTitre { debut: 30, texte: "Fin".into(), style: StyleTitre::Grand }).unwrap();
        assert_eq!(p.duree(), 60, "un titre posé dans les images finit avec elles");
        assert_eq!(p.titres_a(29).count(), 0);
        assert_eq!(p.titres_a(30).count(), 1);
        // Posé à la dernière image, il recule pour durer une seconde. Après la fin, c'est voulu.
        let titre = |p: &mut Projet, debut| {
            p.appliquer(Action::AjouterTitre { debut, texte: "a".into(), style: StyleTitre::Simple }).unwrap();
            p.titres.last().map(|t| (t.debut, t.duree)).unwrap()
        };
        assert_eq!(titre(&mut p, 59), (30, 30));
        assert_eq!((titre(&mut p, 60), p.duree()), ((60, 90), 150));
        assert!(p.clip_a(60).is_none());
    }

    #[test]
    fn poser_deux_fois_regler_et_couper_une_piste() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(video(60)).unwrap();
        let media = p.medias[0].id;
        let id = p.appliquer(Action::Poser { media, debut: 0, piste: Piste::Video }).unwrap().unwrap();
        assert_eq!((p.medias.len(), p.duree()), (1, 120));
        p.appliquer(Action::ReglerClip { id, zoom: 2.0, lumiere: 1.2 }).unwrap();
        assert_eq!((p.clips[0].zoom, p.clips[1].zoom), (1.0, 2.0));
        for _ in 0..2 {
            p.appliquer(Action::CouperPiste { piste: Piste::Sons, coupee: true }).unwrap();
        }
        assert!(!p.active(Piste::Sons) && p.active(Piste::Video));
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        p.appliquer(Action::CouperPiste { piste: Piste::Sons, coupee: false }).unwrap();
        assert!(p.coupees.is_empty());
    }

    #[test]
    fn retrouver_puis_retirer_un_fichier() {
        let mut p = Projet::nouveau(Format::Paysage);
        let clip = p.appliquer(video(300)).unwrap().unwrap();
        p.appliquer(Action::Rogner { id: clip, depuis: 100, duree: 100 }).unwrap();
        let id = p.medias[0].id;
        let ici = |genre, duree| Action::RetrouverMedia { id, chemin: "ailleurs/v.mp4".into(), genre, duree, a_du_son: true, proportion: 0.0 };
        let avant = p.clone();
        for a in [ici(Genre::Son, 300), ici(Genre::Video, 199), ici(Genre::Video, u32::MAX), Action::RetirerMedia { id }, Action::RetirerMedia { id: 99 }] {
            assert!(p.appliquer(a.clone()).is_err(), "{a:?}");
            assert_eq!(p, avant, "{a:?}");
        }
        p.appliquer(ici(Genre::Video, 200)).unwrap();
        assert_eq!((p.medias[0].chemin.to_str(), p.medias[0].duree), (Some("ailleurs/v.mp4"), 200));
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        p.appliquer(Action::Supprimer { id: clip }).unwrap();
        p.appliquer(Action::RetirerMedia { id }).unwrap();
        assert!(p.medias.is_empty());
    }

    #[test]
    fn un_son_garde_sa_piste_meme_dans_un_ancien_film() {
        let mut p = Projet::nouveau(Format::Paysage);
        let son = |bruitage| Action::Importer { chemin: "s.mp3".into(), genre: Genre::Son, duree: 60, a_du_son: true, bruitage, proportion: 0.0, calque: None };
        p.appliquer(son(None)).unwrap();
        p.appliquer(son(Some(10))).unwrap();
        let ids: Vec<_> = p.medias.iter().map(|m| m.id).collect();
        let pistes = |p: &Projet| ids.iter().map(|i| p.piste_du_son(*i)).collect::<Vec<_>>();
        assert_eq!(pistes(&p), [Piste::Musique, Piste::Sons]);
        // Un ancien film ne dit pas la piste du fichier : celle où il est posé la donne.
        let mut v: serde_json::Value = serde_json::from_str(&p.ecrire()).unwrap();
        v["medias"].as_array_mut().unwrap().iter_mut().for_each(|m| _ = m.as_object_mut().unwrap().remove("piste"));
        let ancien = Projet::lire(&v.to_string()).unwrap();
        assert_eq!((&ancien.musiques, pistes(&ancien)), (&p.musiques, pistes(&p)));
    }
}
