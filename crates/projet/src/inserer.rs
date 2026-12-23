//! Glisser un fichier dans la suite des clips, à un moment choisi.

use super::*;
use crate::action::INTROUVABLE;

impl Projet {
    /// Pose une vidéo ou une photo à cette image du film. Au milieu d'un clip, il est coupé en
    /// deux ; tout près d'un bord, elle se met à ce bord. Après la fin, elle se met à la fin.
    pub(crate) fn inserer(&mut self, media: Id, image: Images) -> Result<Id, Refus> {
        if self.media(media).ok_or(INTROUVABLE)?.genre == Genre::Son {
            return Err(Refus("Un son ne va pas entre deux vidéos."));
        }
        let mut rang = self.clips.len();
        // Dans un fondu enchaîné, `last` donne le clip qui arrive : on se met devant lui.
        if let Some((ici, p)) = self.places().enumerate().filter(|(_, p)| (p.debut..p.fin()).contains(&image)).last() {
            let (fondu, avant, apres) = (p.entree, image - p.debut, p.fin() - image);
            let devant = avant < fondu
                // Trop près d'un bord pour couper : le bord le plus proche.
                || self.appliquer(Action::Couper { image, id: None }).is_err() && avant < apres;
            rang = if devant { ici } else { ici + 1 };
        }
        let avant = self.clone();
        let neuf = self.poser(media, 0, Piste::Video)?;
        let clip = self.clips.pop().expect("posé juste avant");
        self.clips.insert(rang, clip);
        self.suivre(&avant);
        Ok(neuf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_fichier_se_pose_la_ou_on_veut() {
        let mut p = Projet::nouveau(Format::Paysage);
        for duree in [100, 200] {
            p.appliquer(Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        }
        let media = p.medias[1].id;
        let poser = |image| {
            let mut p = p.clone();
            let neuf = p.appliquer(Action::Inserer { media, image }).unwrap().unwrap();
            assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
            (p.clips.iter().position(|c| c.id == neuf).unwrap(), p.clips.iter().map(|c| c.duree).collect::<Vec<_>>())
        };
        assert_eq!(poser(40), (1, vec![40, 200, 60, 200]), "au milieu d'un clip : il s'ouvre");
        assert_eq!(poser(100), (1, vec![100, 200, 200]), "entre deux clips");
        assert_eq!(poser(99), (1, vec![100, 200, 200]), "à un cheveu du bord");
        assert_eq!(poser(0), (0, vec![200, 100, 200]));
        assert_eq!(poser(9999), (2, vec![100, 200, 200]));
        let avant = p.clone();
        assert!(p.appliquer(Action::Inserer { media: 99, image: 40 }).is_err());
        assert_eq!(p, avant);
    }
}
