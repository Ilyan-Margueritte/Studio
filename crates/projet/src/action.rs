//! Toutes les modifications possibles d'un projet. Interface, ligne de commande et agent passent
//! par [`Projet::appliquer`], et par rien d'autre.

use super::*;

/// Durée d'une image fixe posée dans le film, et d'un titre neuf : 3 secondes.
const DUREE_FIXE: Images = 3 * IMAGES_PAR_SECONDE;
/// Aucun morceau plus court : il deviendrait impossible à attraper à la souris.
const DUREE_MIN: Images = 3;
/// 10 heures : au-delà, c'est une erreur de saisie.
const TEMPS_MAX: Images = 10 * 3600 * IMAGES_PAR_SECONDE;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    ChangerFormat { format: Format },
    /// Ajoute le fichier et le pose à la fin du film (ou au début, pour une musique).
    Importer { chemin: PathBuf, genre: Genre, duree: Images, a_du_son: bool },
    /// Coupe en deux le clip visible à cette image du film.
    Couper { image: Images },
    /// Donne au clip la place `rang` dans la suite (0 = premier).
    DeplacerClip { id: Id, rang: usize },
    /// Change la partie utilisée d'un clip ou d'une musique.
    Rogner { id: Id, depuis: Images, duree: Images },
    /// Change le début d'un titre ou d'une musique.
    Deplacer { id: Id, debut: Images },
    /// De 0 (muet) à 2 (deux fois plus fort).
    Volume { id: Id, volume: f32 },
    AjouterTitre { debut: Images, texte: String },
    /// Remplace tout le contenu du titre qui a le même identifiant.
    ModifierTitre { titre: Titre },
    Supprimer { id: Id },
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

const INTROUVABLE: Refus = Refus("Cet élément n'existe plus.");
const TROP_COURT: Refus = Refus("Ce morceau serait trop court.");
const TROP_LOIN: Refus = Refus("Ce moment est trop loin dans le film.");

impl Projet {
    /// Fait l'action, ou refuse sans rien changer. Rend l'identifiant de l'élément créé.
    pub fn appliquer(&mut self, action: Action) -> Result<Option<Id>, Refus> {
        match action {
            Action::ChangerFormat { format } => self.format = format,
            Action::Importer { chemin, genre, duree, a_du_son } => {
                if genre != Genre::Image && duree < DUREE_MIN {
                    return Err(Refus("Ce fichier est vide ou trop court."));
                }
                if duree > TEMPS_MAX {
                    return Err(Refus("Ce fichier est trop long."));
                }
                let media = self.id();
                self.medias.push(Media { id: media, chemin, genre, duree, a_du_son });
                let id = self.id();
                let duree = if genre == Genre::Image { DUREE_FIXE } else { duree };
                if genre == Genre::Son {
                    self.musiques.push(Musique { id, media, debut: 0, depuis: 0, duree, volume: 1.0 });
                } else {
                    self.clips.push(Clip { id, media, depuis: 0, duree, volume: 1.0 });
                }
                return Ok(Some(id));
            }
            Action::Couper { image } => {
                let (debut, clip) =
                    self.clip_a(image).ok_or(Refus("Il n'y a pas de vidéo à couper ici."))?;
                let (id, gauche) = (clip.id, image - debut);
                if gauche < DUREE_MIN || clip.duree - gauche < DUREE_MIN {
                    return Err(Refus("Placez le curseur plus loin du bord pour couper."));
                }
                let neuf = self.id();
                let rang = self.clips.iter().position(|c| c.id == id).expect("trouvé juste avant");
                let mut droite = self.clips[rang].clone();
                droite.id = neuf;
                droite.depuis += gauche;
                droite.duree -= gauche;
                self.clips[rang].duree = gauche;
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
                let max = if media.genre == Genre::Image { TEMPS_MAX } else { media.duree };
                if depuis.checked_add(duree).is_none_or(|fin| fin > max) {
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
                *(self.titres.iter_mut().map(|t| (t.id, &mut t.debut)))
                    .chain(self.musiques.iter_mut().map(|m| (m.id, &mut m.debut)))
                    .find_map(|(i, d)| (i == id).then_some(d))
                    .ok_or(INTROUVABLE)? = debut;
            }
            Action::Volume { id, volume } => {
                if !(0.0..=2.0).contains(&volume) {
                    return Err(Refus("Le volume va de 0 à 200 %."));
                }
                *(self.clips.iter_mut().map(|c| (c.id, &mut c.volume)))
                    .chain(self.musiques.iter_mut().map(|m| (m.id, &mut m.volume)))
                    .find_map(|(i, v)| (i == id).then_some(v))
                    .ok_or(INTROUVABLE)? = volume;
            }
            Action::AjouterTitre { debut, texte } => {
                if debut > TEMPS_MAX {
                    return Err(TROP_LOIN);
                }
                let id = self.id();
                self.titres.push(Titre {
                    id,
                    debut,
                    duree: DUREE_FIXE,
                    texte,
                    police: "Inter".into(),
                    couleur: [255, 255, 255],
                    taille: 0.14,
                    position: (0.5, 0.5),
                    animation: Animation::Rebondit,
                });
                return Ok(Some(id));
            }
            Action::ModifierTitre { titre } => {
                if titre.duree < DUREE_MIN {
                    return Err(TROP_COURT);
                }
                if titre.debut > TEMPS_MAX || titre.duree > TEMPS_MAX {
                    return Err(TROP_LOIN);
                }
                let (x, y) = titre.position;
                if !(0.01..=1.0).contains(&titre.taille)
                    || !(0.0..=1.0).contains(&x)
                    || !(0.0..=1.0).contains(&y)
                {
                    return Err(Refus("Le texte sortirait de l'image."));
                }
                let place = self.titres.iter_mut().find(|t| t.id == titre.id).ok_or(INTROUVABLE)?;
                *place = titre;
            }
            Action::Supprimer { id } => {
                let avant = self.clips.len() + self.titres.len() + self.musiques.len();
                self.clips.retain(|c| c.id != id);
                self.titres.retain(|t| t.id != id);
                self.musiques.retain(|m| m.id != id);
                if avant == self.clips.len() + self.titres.len() + self.musiques.len() {
                    return Err(INTROUVABLE);
                }
            }
        }
        Ok(None)
    }

    fn id(&mut self) -> Id {
        self.prochain_id += 1;
        self.prochain_id - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(duree: Images) -> Action {
        Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree, a_du_son: true }
    }
    fn morceaux(p: &Projet) -> Vec<(Images, Images, Images)> {
        p.clips_places().map(|(d, c)| (d, c.depuis, c.duree)).collect()
    }

    #[test]
    fn importer_couper_deplacer_supprimer() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(video(300)).unwrap();
        let droite = p.appliquer(Action::Couper { image: 100 }).unwrap().unwrap();
        assert_eq!(morceaux(&p), [(0, 0, 100), (100, 100, 200)]);
        p.appliquer(Action::DeplacerClip { id: droite, rang: 0 }).unwrap();
        assert_eq!(morceaux(&p), [(0, 100, 200), (200, 0, 100)]);
        p.appliquer(Action::Supprimer { id: droite }).unwrap();
        assert_eq!(morceaux(&p), [(0, 0, 100)], "le trou se referme");
        assert_eq!(p.duree(), 100);
    }

    #[test]
    fn un_refus_ne_change_rien() {
        let mut p = Projet::nouveau(Format::Portrait);
        let clip = p.appliquer(video(90)).unwrap().unwrap();
        let titre = p.appliquer(Action::AjouterTitre { debut: 0, texte: "a".into() }).unwrap().unwrap();
        let mut hors = p.titres[0].clone();
        hors.taille = f32::NAN;
        let avant = p.clone();
        for a in [
            Action::Couper { image: 1 },
            Action::Couper { image: 90 },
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
            video(0),
        ] {
            assert!(p.appliquer(a.clone()).is_err(), "{a:?}");
            assert_eq!(p, avant, "{a:?}");
        }
    }

    #[test]
    fn une_image_s_allonge_librement_mais_pas_une_video() {
        let mut p = Projet::nouveau(Format::Paysage);
        let photo = Action::Importer { chemin: "p.png".into(), genre: Genre::Image, duree: 0, a_du_son: false };
        let id = p.appliquer(photo).unwrap().unwrap();
        assert_eq!(p.duree(), 90);
        p.appliquer(Action::Rogner { id, depuis: 0, duree: 900 }).unwrap();
        assert_eq!(p.duree(), 900);
    }

    #[test]
    fn titres_et_musique() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(video(60)).unwrap();
        let son = Action::Importer { chemin: "m.mp3".into(), genre: Genre::Son, duree: 5000, a_du_son: true };
        let son = p.appliquer(son).unwrap().unwrap();
        assert_eq!(p.duree(), 60, "la musique n'allonge pas le film");
        p.appliquer(Action::Volume { id: son, volume: 0.5 }).unwrap();
        p.appliquer(Action::AjouterTitre { debut: 30, texte: "Fin".into() }).unwrap();
        assert_eq!(p.duree(), 120);
        assert_eq!(p.titres_a(29).count(), 0);
        assert_eq!(p.titres_a(30).count(), 1);
        assert!(p.clip_a(60).is_none());
    }
}
