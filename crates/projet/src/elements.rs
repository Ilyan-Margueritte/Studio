//! Les éléments du montage : une forme, une flèche ou un autocollant posé d'un geste sur la vidéo.
//!
//! Un élément est une scène d'un seul calque : il se dessine, se déplace, suit les clips et s'exporte
//! comme les autres. Seule différence : il n'a pas de place dans Médias.

use super::*;
use crate::action::{TEMPS_MAX, TROP_LOIN};

impl Projet {
    /// Le calque de cette scène, si c'est un élément. Avec un second calque, elle devient une scène comme les autres.
    pub fn element(&self, scene: Id) -> Option<&Calque> {
        self.scenes.iter().find(|s| s.id == scene && s.element)?;
        let mut siens = self.calques.iter().filter(|c| c.scene == scene);
        siens.next().filter(|_| siens.next().is_none())
    }

    /// La scène dont ce calque est le seul contenu, si c'est un élément.
    pub(crate) fn scene_de_l_element(&self, calque: Id) -> Option<Id> {
        let scene = self.calques.iter().find(|c| c.id == calque)?.scene;
        self.element(scene).map(|_| scene)
    }

    /// Début et durée d'un ajout. Dans les images, il finit avec elles : sinon il ajoute du noir.
    pub(crate) fn dans_les_images(&self, debut: Images, duree: Images) -> (Images, Images) {
        let fin = self.calques_poses().map(|c| c.debut + c.duree).fold(self.fin_des_clips(), Images::max);
        if debut >= fin {
            return (debut, duree);
        }
        let duree = duree.min((fin - debut).max(IMAGES_PAR_SECONDE.min(fin)));
        (debut.min(fin - duree), duree)
    }

    /// Rend le numéro de la scène : c'est elle qu'on déplace et qu'on étire.
    pub(crate) fn ajouter_element(&mut self, debut: Images, calque: Calque) -> Result<Id, Refus> {
        if debut > TEMPS_MAX {
            return Err(TROP_LOIN);
        }
        let (debut, duree) = self.dans_les_images(debut, calque.duree);
        let id = self.creer_scene("", vec![Calque { debut: 0, duree, ..calque }], Some(debut))?;
        self.scenes.iter_mut().filter(|s| s.id == id).for_each(|s| s.element = true);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film() -> Projet {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree: 200, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        p
    }
    fn poser(p: &mut Projet, debut: Images) -> Id {
        let a = format!(r#"{{"action":"ajouter_element","debut":{debut},"calque":{{"forme":"fleche","duree":90,"x":0.3}}}}"#);
        p.appliquer(serde_json::from_str(&a).unwrap()).unwrap().unwrap()
    }

    #[test]
    fn un_element_se_pose_sans_scene_dans_medias_et_finit_avec_les_images() {
        let mut p = film();
        let id = poser(&mut p, 50);
        assert_eq!((p.bornes(id), p.element(id).unwrap().x.base, p.duree()), ((50, 90), 0.3, 200));
        assert!(p.scenes_de_medias().is_empty() && p.scene_a(60).is_none());
        let tard = poser(&mut p, 190);
        assert_eq!((p.bornes(tard), p.duree()), ((170, 30), 200));
        // Un calque Motion posé au même moment ne le rejoint pas.
        p.appliquer(Action::AjouterCalque { debut: 60, forme: Forme::Rond, scene: None, media: None }).unwrap();
        assert!(p.element(id).is_some());
        assert_eq!(p.scenes_de_medias().len(), 1);
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        assert!(serde_json::from_str::<Action>(r#"{"action":"ajouter_element","debut":0,"calque":{"forme":"dragon"}}"#).is_err());
    }

    #[test]
    fn il_se_copie_librement_et_s_enleve_vraiment() {
        let mut p = film();
        let id = poser(&mut p, 0);
        let copie = p.appliquer(Action::Dupliquer { id }).unwrap().unwrap();
        let m = p.copier(&[id]);
        let collee = p.appliquer(Action::Coller { morceaux: m, image: 100, scene: None }).unwrap().unwrap();
        assert!([id, copie, collee].iter().all(|x| p.element(*x).is_some() && p.copies(*x).count() == 1));
        p.appliquer(Action::RangerScene { id }).unwrap();
        // Enlever son calque enlève tout l'élément.
        let calque = p.element(copie).unwrap().id;
        p.appliquer(Action::Supprimer { id: calque }).unwrap();
        p.appliquer(Action::Supprimer { id: collee }).unwrap();
        assert!(p.scenes.is_empty() && p.calques.is_empty());
    }

    #[test]
    fn avec_un_second_calque_il_devient_une_scene() {
        let mut p = film();
        let id = poser(&mut p, 0);
        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Texte, scene: Some(id), media: None }).unwrap();
        assert!(p.element(id).is_none() && p.scenes_de_medias().len() == 1 && p.scene_a(10) == Some(id));
    }
}
