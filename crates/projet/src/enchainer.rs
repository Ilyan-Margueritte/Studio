//! Le fondu enchaîné : deux clips qui se suivent se chevauchent, le second apparaît sur le premier.
//! Le film raccourcit d'autant : tout ce qu'on voit vient des clips, jamais d'une image figée.

use super::*;
use crate::action::{FONDU_MAX, INTROUVABLE};

/// Comment un clip remplace celui d'avant, pendant qu'ils se chevauchent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    /// Le fondu enchaîné.
    #[default]
    Fondu,
    /// Il pousse l'autre vers la gauche.
    Glisse,
    /// Il pousse l'autre vers le haut.
    Monte,
    /// Il se découvre de gauche à droite.
    Volet,
    /// Il s'ouvre en rond depuis le centre.
    Rond,
    /// L'autre avance vers nous et s'efface.
    Zoom,
    /// Par le noir, ou par un éclat blanc.
    Noir,
    Blanc,
}

impl Transition {
    pub const TOUTES: [Self; 8] = [Self::Fondu, Self::Glisse, Self::Monte, Self::Volet, Self::Rond, Self::Zoom, Self::Noir, Self::Blanc];
}

/// Durée d'une transition posée d'un geste.
const DUREE_NEUVE: Images = IMAGES_PAR_SECONDE;

/// Un clip à sa place dans le film.
#[derive(Clone, Copy, Debug)]
pub struct Place<'a> {
    pub debut: Images,
    pub clip: &'a Clip,
    /// Images partagées avec le clip d'avant, et avec celui d'après.
    pub entree: Images,
    pub sortie: Images,
}

impl Place<'_> {
    pub fn fin(&self) -> Images {
        self.debut + self.clip.duree
    }

    /// Images que ce clip peut partager avec le suivant, sans jamais en réunir trois.
    fn partage_max(&self, suivant: &Clip) -> Images {
        self.clip.duree.saturating_sub(self.entree + DUREE_MIN).min(suivant.duree.saturating_sub(DUREE_MIN))
    }

    /// Part de ce clip par-dessus celui d'avant. L'image compte en son milieu : le fondu n'a ni
    /// premier ni dernier pas inutile.
    pub fn apparition(&self, n: Images) -> f32 {
        ((n.saturating_sub(self.debut) as f32 + 0.5) / self.entree as f32).min(1.0)
    }

    /// Fondus au noir. Du côté d'un fondu enchaîné, il n'y en a pas : il ferait un trou au milieu.
    fn noirs(&self) -> (Images, Images) {
        let (debut, fin) = self.clip.fondu;
        (if self.entree > 0 { 0 } else { debut }, if self.sortie > 0 { 0 } else { fin })
    }

    pub fn lumiere(&self, n: Images) -> f32 {
        self.clip.lumiere * fondu(n.saturating_sub(self.debut), self.clip.duree, self.noirs())
    }

    /// Force du son au début de l'image `n`. Les deux sons d'un fondu enchaîné gardent ensemble
    /// la même puissance : pas de creux au milieu.
    pub fn son(&self, n: Images) -> f32 {
        let t = n.saturating_sub(self.debut);
        let part = |passe: Images, long: Images| if long == 0 { 1.0 } else { (passe as f32 / long as f32).min(1.0).sqrt() };
        let enchaine = part(t, self.entree) * part(self.clip.duree.saturating_sub(t), self.sortie);
        self.clip.volume * enchaine * fondu(t, self.clip.duree, self.noirs())
    }
}

impl Projet {
    /// Les clips à leur place, du premier au dernier. Jamais plus de deux à la fois.
    pub fn places(&self) -> impl Iterator<Item = Place<'_>> {
        let mut v: Vec<Place> = Vec::with_capacity(self.clips.len());
        for clip in &self.clips {
            let (fin, entree) = v.last().map_or((0, 0), |p| (p.fin(), clip.enchaine.min(p.partage_max(clip))));
            if let Some(p) = v.last_mut() {
                p.sortie = entree;
            }
            v.push(Place { debut: fin - entree, clip, entree, sortie: 0 });
        }
        v.into_iter()
    }

    /// Les clips visibles à `image`, du dessous au dessus : deux pendant un fondu enchaîné.
    pub fn places_a(&self, image: Images) -> impl Iterator<Item = Place<'_>> {
        self.places().filter(move |p| (p.debut..p.fin()).contains(&image))
    }

    pub fn place_du_clip(&self, id: Id) -> Option<Place<'_>> {
        self.places().find(|p| p.clip.id == id)
    }

    /// Le plus long fondu enchaîné possible entre ce clip et celui d'avant. 0 : aucun.
    pub fn enchaine_max(&self, id: Id) -> Images {
        let avant = self.places().take_while(|p| p.clip.id != id).last();
        let clip = self.clips.iter().find(|c| c.id == id);
        avant.zip(clip).map_or(0, |(a, c)| a.partage_max(c).min(FONDU_MAX))
    }

    pub(crate) fn enchainer(&mut self, id: Id, duree: Images) -> Result<(), Refus> {
        let rang = self.clips.iter().position(|c| c.id == id).ok_or(INTROUVABLE)?;
        if duree > FONDU_MAX {
            return Err(Refus("Ce fondu est trop long."));
        }
        if duree > 0 && rang == 0 {
            return Err(Refus("Un fondu enchaîné se met entre deux clips."));
        }
        if duree > 0 && self.enchaine_max(id) == 0 {
            return Err(Refus("Ces deux clips sont trop courts pour un fondu enchaîné."));
        }
        // Une ancienne transition enlevée ne revient pas avec un nouveau fondu.
        if self.clips[rang].enchaine == 0 {
            self.clips[rang].transition = Transition::default();
        }
        self.clips[rang].enchaine = duree;
        Ok(())
    }

    /// Choisit la transition avec le clip d'avant, et la pose s'il n'y en a pas encore.
    pub(crate) fn changer_transition(&mut self, id: Id, transition: Transition) -> Result<(), Refus> {
        let clip = self.clips.iter().find(|c| c.id == id).ok_or(INTROUVABLE)?;
        if clip.enchaine == 0 {
            // Zéro serait accepté comme « aucune » : il faut un vrai refus.
            self.enchainer(id, self.enchaine_max(id).clamp(1, DUREE_NEUVE))?;
        }
        self.clips.iter_mut().filter(|c| c.id == id).for_each(|c| c.transition = transition);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film(durees: &[Images]) -> Projet {
        let mut p = Projet::nouveau(Format::Paysage);
        for duree in durees {
            p.appliquer(Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree: *duree, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        }
        p
    }
    fn enchainer(p: &mut Projet, rang: usize, duree: Images) -> Result<Option<Id>, Refus> {
        p.appliquer(Action::Enchainer { id: p.clips[rang].id, duree })
    }
    fn places(p: &Projet) -> Vec<(Images, Images, Images)> {
        p.places().map(|p| (p.debut, p.entree, p.sortie)).collect()
    }

    #[test]
    fn une_transition_se_pose_change_et_s_oublie() {
        let mut p = film(&[100, 200, 5]);
        let ids: Vec<_> = p.clips.iter().map(|c| c.id).collect();
        let poser = |p: &mut Projet, i: usize, transition| p.appliquer(Action::ChangerTransition { id: ids[i], transition });
        assert!(poser(&mut p, 0, Transition::Volet).is_err(), "rien avant le premier clip");
        poser(&mut p, 1, Transition::Volet).unwrap();
        assert_eq!((p.clips[1].enchaine, p.clips[1].transition, p.duree()), (30, Transition::Volet, 275));
        enchainer(&mut p, 1, 60).unwrap();
        poser(&mut p, 1, Transition::Rond).unwrap();
        assert_eq!((p.clips[1].enchaine, p.clips[1].transition), (60, Transition::Rond), "sa durée reste");
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        enchainer(&mut p, 1, 0).unwrap();
        enchainer(&mut p, 1, 30).unwrap();
        assert_eq!(p.clips[1].transition, Transition::Fondu);
        // Un clip très court prend une transition plus courte.
        poser(&mut p, 2, Transition::Zoom).unwrap();
        assert_eq!(p.clips[2].enchaine, 2);
    }

    #[test]
    fn deux_clips_se_chevauchent_et_le_film_raccourcit() {
        let mut p = film(&[100, 200, 100]);
        assert!(enchainer(&mut p, 0, 30).is_err() && enchainer(&mut p, 1, 999).is_err());
        enchainer(&mut p, 1, 30).unwrap();
        assert_eq!((places(&p), p.duree()), (vec![(0, 0, 30), (70, 30, 0), (270, 0, 0)], 370));
        assert_eq!([69, 70, 99, 100].map(|n| p.places_a(n).count()), [1, 2, 2, 1]);
        let b = p.places().nth(1).unwrap();
        assert!((b.apparition(70) - 0.5 / 30.0).abs() < 1e-6 && (b.apparition(99) - 29.5 / 30.0).abs() < 1e-6);
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        enchainer(&mut p, 1, 0).unwrap();
        assert_eq!(p.duree(), 400);
    }

    #[test]
    fn les_sons_gardent_leur_force_et_le_noir_ne_troue_pas_le_fondu() {
        let mut p = film(&[100, 200]);
        enchainer(&mut p, 1, 40).unwrap();
        for (rang, debut, fin) in [(0, 10, 20), (1, 20, 10)] {
            p.appliquer(Action::Fondre { id: p.clips[rang].id, debut, fin }).unwrap();
        }
        let v: Vec<_> = p.places().collect();
        for n in 60..=100 {
            assert!((v[0].son(n).powi(2) + v[1].son(n).powi(2) - 1.0).abs() < 1e-5, "{n}");
            assert_eq!([v[0].lumiere(n), v[1].lumiere(n)], [1.0, 1.0]);
        }
        assert_eq!((v[0].lumiere(0), v[1].son(v[1].fin())), (0.0, 0.0), "les bords libres gardent leur noir");
    }

    #[test]
    fn jamais_trois_clips_ensemble_meme_tres_courts() {
        let mut p = film(&[100, 40, 100]);
        enchainer(&mut p, 1, 30).unwrap();
        enchainer(&mut p, 2, 30).unwrap();
        assert_eq!(places(&p), [(0, 0, 30), (70, 30, 7), (103, 7, 0)]);
        assert!((0..p.duree()).all(|n| (1..=2).contains(&p.places_a(n).count())));
        // Raccourci à presque rien, puis remis : le fondu demandé revient.
        let id = p.clips[1].id;
        p.appliquer(Action::Rogner { id, depuis: 0, duree: 3 }).unwrap();
        assert!((0..p.duree()).all(|n| (1..=2).contains(&p.places_a(n).count())));
        p.appliquer(Action::Rogner { id, depuis: 0, duree: 40 }).unwrap();
        assert_eq!(places(&p)[1], (70, 30, 7));
        assert!(enchainer(&mut film(&[100, 3]), 1, 30).is_err());
    }

    #[test]
    fn couper_ne_deplace_rien_et_se_refuse_dans_un_fondu() {
        let mut p = film(&[100, 60, 100]);
        enchainer(&mut p, 1, 30).unwrap();
        enchainer(&mut p, 2, 20).unwrap();
        let duree = p.duree();
        for image in 0..duree {
            let mut essai = p.clone();
            let dedans = p.places_a(image).count() == 2;
            if essai.appliquer(Action::Couper { image, id: None }).is_ok() {
                assert!(!dedans && essai.duree() == duree, "{image}");
                let restes = |p: &Projet| p.places().map(|p| p.debut).collect::<Vec<_>>();
                assert!(restes(&p).iter().all(|d| restes(&essai).contains(d)), "{image}");
            }
        }
        assert!(p.appliquer(Action::Couper { image: 80, id: None }).unwrap_err().0.contains("enchaîné"));
        assert!(p.clone().appliquer(Action::Couper { image: 110, id: None }).is_err() || p.places_a(110).count() == 1);
        // Copier le second clip seul n'emporte pas le fondu ; avec son voisin, si.
        let ids: Vec<_> = p.clips.iter().map(|c| c.id).collect();
        assert_eq!(p.copier(&ids[1..2]).clips[0].enchaine, 0);
        assert_eq!(p.copier(&ids[..2]).clips[1].enchaine, 30);
        p.appliquer(Action::Dupliquer { id: ids[1] }).unwrap();
        assert_eq!(p.clips.iter().map(|c| c.enchaine).collect::<Vec<_>>(), [0, 30, 0, 20]);
    }

    #[test]
    fn un_film_d_avant_les_fondus_s_ouvre_pareil() {
        let p = film(&[100, 200]);
        let mut v: serde_json::Value = serde_json::from_str(&p.ecrire()).unwrap();
        for c in v["clips"].as_array_mut().unwrap() {
            c.as_object_mut().unwrap().remove("enchaine").unwrap();
        }
        assert_eq!(Projet::lire(&v.to_string()).unwrap(), p);
    }
}
