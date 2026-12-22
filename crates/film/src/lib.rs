//! Le film entier : à partir d'un projet, produit ses images et son son, dans l'ordre.
//! L'aperçu et l'export lisent tous les deux [`Images`] et [`Son`].

mod export;
pub use export::{Suivi, exporter};

use media::{Erreur, FREQUENCE_SON, Flux, IMAGES_PAR_SECONDE};
use projet::{Action, Clip, Genre, Id, Images as Temps, Media, Piste, Projet};
use rendu::Moteur;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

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
        0.0
    };
    let duree = (i.duree * f64::from(IMAGES_PAR_SECONDE)).floor() as Temps;
    Ok(Action::Importer { chemin: chemin.to_owned(), genre, duree, a_du_son: i.son, bruitage: None, proportion, calque: None })
}

/// Grand côté d'une photo dans un calque.
const COTE_PHOTO: u32 = 1280;
const PHOTOS_GARDEES: usize = 24;

/// Lit une photo une seule fois : la lecture, l'aperçu et l'export se la partagent.
// shortcut: un fichier modifié pendant que Studio est ouvert garde son ancienne image.
fn photo(f: &Path) -> Option<rendu::Photo> {
    static GARDEES: Mutex<Vec<(PathBuf, Option<rendu::Photo>)>> = Mutex::new(vec![]);
    if let Some((_, p)) = GARDEES.lock().expect("jamais empoisonné").iter().find(|(g, _)| g == f) {
        return p.clone();
    }
    let p = media::photo(f, COTE_PHOTO).ok().and_then(|(l, h, rgba)| rendu::photo(l, h, rgba));
    // Un fichier absent peut revenir : on ne retient que ce qui a marché.
    if p.is_some() {
        let mut g = GARDEES.lock().expect("jamais empoisonné");
        if g.len() == PHOTOS_GARDEES {
            g.remove(0);
        }
        g.push((f.to_owned(), p.clone()));
    }
    p
}

/// Dessine titres et calques, en apportant leurs photos.
fn finir(moteur: &mut Moteur, projet: &Projet, n: Temps, image: &mut [u8]) {
    for m in projet.calques_a(n).filter_map(|c| projet.media(c.media?)) {
        if let Some(p) = photo(&m.chemin) {
            moteur.donner(m.id, p);
        }
    }
    moteur.dessiner(projet, n, image);
}

/// Une image du film à la demande. Tant que la vidéo dessous ne change pas, elle n'est pas relue :
/// déplacer un calque à la souris reste immédiat.
pub struct Apercu {
    moteur: Moteur,
    taille: (u32, u32),
    fond: Option<((PathBuf, Temps, u32), Vec<u8>)>,
}

impl Apercu {
    pub fn nouveau(taille: (u32, u32)) -> Self {
        Self { moteur: Moteur::nouveau(taille.0 as u16, taille.1 as u16), taille, fond: None }
    }

    pub fn taille(&self) -> (u32, u32) {
        self.taille
    }

    pub fn image(&mut self, projet: &Projet, ou: &Ou, n: Temps) -> Vec<u8> {
        let (l, h) = self.taille;
        let visible = projet.clip_a(n).filter(|_| projet.active(Piste::Video)).and_then(|(debut, c)| Some((debut, c, projet.media(c.media)?)));
        let mut image = match visible {
            None => vec![],
            Some((debut, c, m)) => {
                let dans = if m.genre == Genre::Image { 0 } else { c.depuis + n - debut };
                let cle = (ou(m), dans, c.zoom.to_bits());
                if self.fond.as_ref().is_none_or(|(k, _)| *k != cle) {
                    let lue = Flux::images(&cle.0, secondes(dans), l, h, c.zoom).ok().and_then(|f| f.suivant());
                    self.fond = lue.map(|i| (cle, i));
                }
                self.fond.as_ref().map_or(vec![], |(_, i)| i.clone())
            }
        };
        if image.is_empty() {
            image = [0, 0, 0, 255].repeat((l * h) as usize);
        }
        finir(&mut self.moteur, projet, n, &mut image);
        image
    }
}

fn secondes(t: Temps) -> f64 {
    f64::from(t) / f64::from(IMAGES_PAR_SECONDE)
}

enum Source {
    Video(Flux),
    Fixe,
}

struct Plan {
    source: Source,
    /// Dernière image reçue : une photo, ou une vidéo un peu plus courte qu'annoncé.
    derniere: Vec<u8>,
}

/// Les images du film, une par une, à partir de `depart`.
pub struct Images {
    projet: Arc<Projet>,
    ou: Ou,
    moteur: Moteur,
    plans: HashMap<Id, Plan>,
    prochaine: Temps,
    taille: (u32, u32),
}

impl Images {
    pub fn nouveau(projet: Arc<Projet>, ou: Ou, depart: Temps, taille: (u32, u32)) -> Self {
        let moteur = Moteur::nouveau(taille.0 as u16, taille.1 as u16);
        Self { projet, ou, moteur, plans: HashMap::new(), prochaine: depart, taille }
    }

    fn ouvrir(&self, c: &Clip, dans: Temps) -> Result<Plan, Erreur> {
        let m = self.projet.media(c.media).expect("vérifié par le projet");
        let (l, h) = self.taille;
        // Une photo n'a qu'une image, au temps zéro.
        let debut = if m.genre == Genre::Image { 0 } else { c.depuis + dans };
        let flux = Flux::images(&(self.ou)(m), secondes(debut), l, h, c.zoom)?;
        if m.genre == Genre::Image {
            return Ok(Plan { derniere: flux.suivant().unwrap_or_default(), source: Source::Fixe });
        }
        Ok(Plan { source: Source::Video(flux), derniere: vec![] })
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
        let octets = (self.taille.0 * self.taille.1 * 4) as usize;
        let mut image = (projet.clip_a(n).filter(|_| visible))
            .and_then(|(_, c)| self.plans.get_mut(&c.id))
            .map(|p| {
                if let Source::Video(f) = &p.source
                    && let Some(i) = f.suivant()
                {
                    p.derniere = i;
                }
                p.derniere.clone()
            })
            .filter(|i| i.len() == octets)
            .unwrap_or_else(|| [0, 0, 0, 255].repeat(octets / 4));
        finir(&mut self.moteur, &projet, n, &mut image);
        Some((n, image))
    }
}

/// Le son du film, par morceaux d'une image (1/30 s), stéréo entrelacé à 48 kHz.
pub struct Son {
    projet: Arc<Projet>,
    ou: Ou,
    sources: HashMap<Id, Flux>,
    prochain: Temps,
}

/// Échantillons (gauche et droite comptés à part) par image.
pub const PAR_IMAGE: usize = (FREQUENCE_SON / IMAGES_PAR_SECONDE) as usize * 2;

impl Son {
    pub fn nouveau(projet: Arc<Projet>, ou: Ou, depart: Temps) -> Self {
        Self { projet, ou, sources: HashMap::new(), prochain: depart }
    }

    pub fn suivant(&mut self) -> Option<Vec<f32>> {
        let n = self.prochain;
        let projet = self.projet.clone();
        let fin_du_film = projet.duree();
        if n >= fin_du_film {
            return None;
        }
        self.prochain += 1;
        let des_clips = (projet.clips_places()).map(|(d, c)| (c.id, c.media, d, c.depuis, c.duree, c.volume, c.fondu, Piste::Video));
        let des_sons = (projet.musiques.iter()).map(|m| (m.id, m.media, m.debut, m.depuis, m.duree, m.volume, m.fondu, m.piste));
        let mut melange = vec![0.0; PAR_IMAGE];
        for (id, media, debut, depuis, duree, volume, fondu, piste) in des_clips.chain(des_sons) {
            let m = projet.media(media).expect("vérifié par le projet");
            if !m.a_du_son || !projet.active(piste) || n >= debut + duree {
                self.sources.remove(&id);
                continue;
            }
            if n + AVANCE < debut {
                continue;
            }
            if !self.sources.contains_key(&id) {
                let Ok(f) = Flux::son(&(self.ou)(m), secondes(depuis + n.saturating_sub(debut))) else { continue };
                self.sources.insert(id, f);
            }
            if n < debut {
                continue;
            }
            // Fin du fichier : silence.
            let Some(morceau) = self.sources[&id].suivant() else { continue };
            // Glisse d'une image à la suivante : par paliers, un fondu grésille.
            let [avant, apres] = [n, n + 1].map(|t| volume * projet::fondu(t - debut, duree, fondu));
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
