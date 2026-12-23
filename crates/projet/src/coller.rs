//! Copier des éléments avec tout leur contenu, et les coller ailleurs dans le même film.

use super::*;
use crate::action::{TEMPS_MAX, TROP_LOIN};

/// Des éléments copiés. Ils se collent même si les originaux ont été supprimés entre-temps.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Morceaux {
    /// Image du film où commençait le premier : les écarts entre éléments sont gardés.
    pub debut: Images,
    pub clips: Vec<Clip>,
    pub titres: Vec<Titre>,
    pub musiques: Vec<Musique>,
    pub scenes: Vec<Scene>,
    pub calques: Vec<Calque>,
}

impl Projet {
    /// Copie ces éléments. Une scène vient avec ses calques.
    pub fn copier(&self, ids: &[Id]) -> Morceaux {
        let pris = |id: Id| ids.contains(&id);
        let clips = || self.clips_places().filter(|(_, c)| pris(c.id));
        let mut m = Morceaux {
            debut: 0,
            clips: clips().map(|(_, c)| c.clone()).collect(),
            titres: self.titres.iter().filter(|t| pris(t.id)).cloned().collect(),
            musiques: self.musiques.iter().filter(|m| pris(m.id)).cloned().collect(),
            scenes: self.scenes.iter().filter(|s| pris(s.id)).cloned().collect(),
            calques: self.calques.iter().filter(|c| pris(c.id) || pris(c.scene)).cloned().collect(),
        };
        // Un fondu enchaîné ne vient qu'avec ses deux clips.
        for c in &mut m.clips {
            let avant = self.clips.iter().position(|x| x.id == c.id).and_then(|i| self.clips.get(i.checked_sub(1)?));
            c.enchaine = if avant.is_some_and(|a| pris(a.id)) { c.enchaine } else { 0 };
        }
        m.debut = (clips().map(|(d, _)| d))
            .chain(m.titres.iter().map(|t| t.debut))
            .chain(m.musiques.iter().map(|m| m.debut))
            .chain(m.scenes.iter().map(|s| self.bornes(s.id).0))
            .chain(m.calques.iter().map(|c| c.debut))
            .min()
            .unwrap_or(0);
        m
    }

    /// Colle à `image`, ou refuse sans rien changer. Rend le premier numéro donné : tout ce qui
    /// vient d'être collé a ce numéro ou un plus grand.
    pub(crate) fn coller(&mut self, m: Morceaux, image: Images, scene: Option<Id>) -> Result<Option<Id>, Refus> {
        if m.clips.is_empty() && m.titres.is_empty() && m.musiques.is_empty() && m.scenes.is_empty() && m.calques.is_empty() {
            return Err(Refus("Il n'y a rien à coller."));
        }
        if image > TEMPS_MAX || m.clips.iter().any(|c| c.duree > TEMPS_MAX) {
            return Err(TROP_LOIN);
        }
        let mut p = self.clone();
        let premier = p.prochain_id;
        // Un clip va entre deux clips : le reste du groupe le suit.
        let rang = p.clips_places().position(|(d, _)| d >= image).unwrap_or(p.clips.len());
        let avec_clips = !m.clips.is_empty();
        for (i, c) in m.clips.into_iter().enumerate() {
            let id = p.id();
            p.clips.insert(rang + i, Clip { id, ..c });
        }
        let ici = p.clips_places().nth(rang).filter(|_| avec_clips).map_or(image, |(d, _)| d);
        let place = |d: Images| d.saturating_sub(m.debut).saturating_add(ici);
        for t in m.titres {
            let id = p.id();
            p.titres.push(Titre { id, debut: place(t.debut), ..t });
        }
        for m in m.musiques {
            let id = p.id();
            p.musiques.push(Musique { id, debut: place(m.debut), ..m });
        }
        let mut neuves = vec![];
        for s in m.scenes {
            let id = p.id();
            neuves.push((s.id, id, s.cle()));
            p.scenes.push(Scene { id, debut: place(s.debut), lien: None, rangee: false, ..s });
        }
        let mut accueil = scene.or_else(|| self.scene_a(ici));
        for c in m.calques {
            let id = p.id();
            let sienne = neuves.iter().find(|n| n.0 == c.scene).map(|n| n.1);
            let scene = sienne.or(accueil).unwrap_or_else(|| {
                let id = p.id();
                p.scenes.push(Scene::neuve(id, ici));
                accueil = Some(id);
                id
            });
            p.calques.push(Calque { id, scene, debut: place(c.debut), ..c });
        }
        // Une scène restée pareille à celle du film en devient une copie liée.
        for (_, id, cle) in neuves {
            let jumelle = self.scenes.iter().find(|s| s.cle() == cle);
            let i = p.scenes.iter().position(|s| s.id == id).expect("ajoutée juste au-dessus");
            if p.element(id).is_none() && jumelle.is_some_and(|s| s.nom == p.scenes[i].nom && self.contenu(s.id) == p.contenu(id)) {
                p.scenes[i].lien = Some(cle);
            }
        }
        p.verifier().map_err(|_| Refus("Ces éléments ne peuvent pas être collés ici."))?;
        *self = p;
        Ok(Some(premier))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film() -> Projet {
        let mut p = Projet::nouveau(Format::Paysage);
        for duree in [100, 200] {
            p.appliquer(Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        }
        p.appliquer(Action::AjouterTitre { debut: 120, texte: "a".into(), style: StyleTitre::Simple }).unwrap();
        p
    }
    fn coller(p: &mut Projet, morceaux: Morceaux, image: Images) -> Result<Option<Id>, Refus> {
        p.appliquer(Action::Coller { morceaux, image, scene: None })
    }

    #[test]
    fn un_groupe_coupe_se_recolle_avec_ses_ecarts() {
        let mut p = film();
        let (clip, titre) = (p.clips[1].id, p.titres[0].id);
        let m = p.copier(&[clip, titre]);
        assert_eq!(m.debut, 100);
        for id in [clip, titre] {
            p.appliquer(Action::Supprimer { id }).unwrap();
        }
        // Au milieu du premier clip : le second se remet juste après lui, le titre 20 images plus loin.
        let neuf = coller(&mut p, m, 50).unwrap().unwrap();
        assert_eq!(p.clips.iter().map(|c| c.duree).collect::<Vec<_>>(), [100, 200]);
        assert_eq!((p.titres[0].debut, p.clips[1].id), (120, neuf));
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
    }

    #[test]
    fn une_scene_vient_avec_ses_calques_et_un_calque_trouve_une_scene() {
        let mut p = film();
        let calque = p.appliquer(Action::AjouterCalque { debut: 30, forme: Forme::Rond, scene: None, media: None }).unwrap().unwrap();
        let scene = p.scenes[0].id;
        p.appliquer(Action::Renommer { id: scene, nom: "Intro".into() }).unwrap();
        let m = p.copier(&[scene]);
        coller(&mut p, m, 500).unwrap();
        assert_eq!((p.scenes.len(), p.calques.len()), (2, 2));
        assert_eq!(p.scenes[1].nom, "Intro");
        assert_eq!((p.calques[1].debut, p.calques[1].scene), (500, p.scenes[1].id));
        // Là où il n'y a pas de scène, le calque en crée une. Sinon il rejoint celle qu'on voit.
        let m = p.copier(&[calque]);
        coller(&mut p, m.clone(), 2000).unwrap();
        assert_eq!(p.scenes.len(), 3);
        coller(&mut p, m, 40).unwrap();
        assert_eq!((p.scenes.len(), p.calques.last().unwrap().scene, p.calques.len()), (3, scene, 5), "et la copie liée le reçoit aussi");
    }

    #[test]
    fn un_collage_refuse_ne_change_rien() {
        let mut p = film();
        let bon = p.copier(&[p.clips[0].id]);
        let mut sans_fichier = bon.clone();
        sans_fichier.clips[0].media = 99;
        let mut trop_long = bon.clone();
        trop_long.clips[0].duree = u32::MAX;
        let mut trop_loin = p.copier(&[p.titres[0].id]);
        trop_loin.titres[0].debut = u32::MAX;
        let avant = p.clone();
        for (m, image) in [(Morceaux::default(), 0), (sans_fichier, 0), (trop_long, 0), (trop_loin, 0), (bon, u32::MAX)] {
            assert!(coller(&mut p, m, image).is_err());
            assert_eq!(p, avant);
        }
    }
}
