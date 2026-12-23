//! « Tout suit » : titres, sons et scènes restent sur l'image où on les a posés quand les clips
//! bougent, raccourcissent ou disparaissent. La piste Musique, elle, ne bouge jamais.

use super::*;
use crate::action::TEMPS_MAX;

pub(crate) fn oui() -> bool {
    true
}

/// Où tombe, dans le clip `n`, ce qui était à l'image `t` du film sur le même clip `o`, avant le changement.
fn dans_le_clip(o: &Place, n: &Place, t: Images) -> i64 {
    let fichier = f64::from(o.clip.depuis) + (f64::from(t) - f64::from(o.debut)) * f64::from(o.clip.vitesse);
    ((fichier - f64::from(n.clip.depuis)) / f64::from(n.clip.vitesse)).round() as i64
}

/// Le clip qui porte ce qui commence à `t`. Dans un fondu enchaîné, celui qu'on voit le plus,
/// sauf au tout début du fondu : ce qui commence là commence avec le clip qui arrive.
fn porteur(places: &[Place], t: Images) -> Option<usize> {
    places.iter().rposition(|p| (p.debut..p.fin()).contains(&t) && (t == p.debut || t - p.debut >= p.entree / 2))
}

fn nouvelle_place(avant: &[Place], apres: &[Place], t: Images, duree: Images) -> Images {
    let fin = |v: &[Place]| v.last().map_or(0, Place::fin);
    let Some(i) = porteur(avant, t) else { return t - fin(avant).min(t) + fin(apres) };
    let la = |id: Id| apres.iter().position(|p| p.clip.id == id);
    // L'image n'est plus dans le film : au début du clip d'après, ou collé à la fin du film.
    let suite = |p: Option<&Place>| p.map_or_else(|| fin(apres).saturating_sub(duree), |p| p.debut);
    let Some(j) = la(avant[i].clip.id) else {
        return suite(avant[i + 1..].iter().find_map(|p| la(p.clip.id)).map(|j| &apres[j]));
    };
    match dans_le_clip(&avant[i], &apres[j], t) {
        ..0 => apres[j].debut,
        x if x < i64::from(apres[j].clip.duree) => apres[j].debut + x as Images,
        _ => suite(apres.get(j + 1)),
    }
}

impl Projet {
    /// Cette action change-t-elle la place des clips ? `Couper` et l'ajout à la fin ne déplacent
    /// rien ; `Inserer` s'en occupe après avoir coupé.
    pub(crate) fn bouge_les_clips(&self, a: &Action) -> bool {
        match a {
            Action::Supprimer { id } | Action::Rogner { id, .. } | Action::Dupliquer { id } => self.clips.iter().any(|c| c.id == *id),
            Action::DeplacerClip { .. } | Action::Vitesse { .. } | Action::Enchainer { .. } | Action::ChangerTransition { .. } => true,
            Action::Coller { morceaux, .. } => !morceaux.clips.is_empty(),
            _ => false,
        }
    }

    /// Remet titres, sons et scènes sur leur image, après un changement des clips de `avant`.
    pub(crate) fn suivre(&mut self, avant: &Projet) {
        let film = self.clone();
        let (o, n): (Vec<_>, Vec<_>) = (avant.places().collect(), film.places().collect());
        if !self.tout_suit || o.is_empty() || n.is_empty() {
            return;
        }
        let sons = avant.musiques.iter().filter(|m| m.piste == Piste::Sons).map(|m| (m.id, m.debut, m.duree));
        let scenes = avant.scenes_posees().map(|s| { let (d, l) = avant.bornes(s.id); (s.id, d, l) });
        let titres = avant.titres.iter().filter(|t| !t.sous_titre).map(|t| (t.id, t.debut, t.duree));
        for (id, debut, duree) in titres.chain(sons).chain(scenes) {
            let ici = nouvelle_place(&o, &n, debut, duree).min(TEMPS_MAX);
            if ici != debut {
                // Refusé seulement s'il n'existe plus : c'est lui qu'on vient d'enlever.
                let _ = self.changer(Action::Deplacer { id, debut: ici });
            }
        }
        // Un sous-titre écrit ce qui est dit : il raccourcit, accélère et s'en va avec les mots.
        self.titres.retain_mut(|t| {
            if !t.sous_titre || !avant.titres.iter().any(|x| x.id == t.id) {
                return true;
            }
            let Some(p) = porteur(&o, t.debut).map(|i| &o[i]) else {
                t.debut = nouvelle_place(&o, &n, t.debut, t.duree);
                return true;
            };
            let Some(q) = n.iter().find(|q| q.clip.id == p.clip.id) else { return false };
            let partie = |c: &Clip| (c.depuis, c.duree, c.vitesse.to_bits());
            if partie(p.clip) == partie(q.clip) {
                t.debut = q.debut + (t.debut - p.debut);
                return true;
            }
            let [a, b] = [t.debut, t.debut + t.duree].map(|x| dans_le_clip(p, q, x).clamp(0, q.clip.duree.into()) as Images);
            (t.debut, t.duree) = (q.debut + a, b - a);
            t.duree >= 2 * DUREE_MIN
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trois clips de 100 images. Titres à 50, 100, 150, 250 et 320 ; sons à 210 ; scène à 120 ; musique à 0.
    fn film() -> Projet {
        let mut p = Projet::nouveau(Format::Paysage);
        let importer = |genre, duree, bruitage| Action::Importer { chemin: "v".into(), genre, duree, a_du_son: true, bruitage, proportion: 0.0, calque: None };
        for _ in 0..3 {
            p.appliquer(importer(Genre::Video, 100, None)).unwrap();
        }
        p.appliquer(importer(Genre::Son, 30, Some(210))).unwrap();
        p.appliquer(importer(Genre::Son, 300, None)).unwrap();
        for debut in [50, 100, 150, 250, 320] {
            p.appliquer(Action::AjouterTitre { debut, texte: "t".into(), style: StyleTitre::Simple }).unwrap();
        }
        p.appliquer(Action::AjouterCalque { debut: 120, forme: Forme::Rond, scene: None, media: None }).unwrap();
        p
    }
    fn titres(p: &Projet) -> Vec<Images> {
        p.titres.iter().map(|t| t.debut).collect()
    }
    /// Titres, son, scène.
    fn tout(p: &Projet) -> (Vec<Images>, Images, Images) {
        assert_eq!(p.musiques[1].debut, 0, "la musique ne bouge pas");
        assert_eq!(p.scenes[0].debut, p.calques[0].debut);
        (titres(p), p.musiques[0].debut, p.scenes[0].debut)
    }
    fn faire(p: &Projet, a: Action) -> Projet {
        let mut n = p.clone();
        n.appliquer(a).unwrap();
        n
    }

    #[test]
    fn tout_reste_sur_son_image() {
        let p = film();
        let [a, b, c] = [0, 1, 2].map(|i| p.clips[i].id);
        let essai = |action| tout(&faire(&p, action));
        assert_eq!(essai(Action::Supprimer { id: a }), (vec![0, 0, 50, 150, 220], 110, 20));
        assert_eq!(essai(Action::Supprimer { id: b }), (vec![50, 100, 100, 150, 220], 110, 100));
        assert_eq!(essai(Action::Supprimer { id: c }), (vec![50, 100, 150, 150, 220], 170, 120), "plus rien après : fini avec le film");
        assert_eq!(essai(Action::Rogner { id: a, depuis: 20, duree: 80 }), (vec![30, 80, 130, 230, 300], 190, 100));
        assert_eq!(essai(Action::Rogner { id: a, depuis: 0, duree: 40 }), (vec![40, 40, 90, 190, 260], 150, 60));
        assert_eq!(essai(Action::DeplacerClip { id: a, rang: 2 }), (vec![250, 0, 50, 150, 320], 110, 20));
        assert_eq!(essai(Action::Dupliquer { id: a }), (vec![50, 200, 250, 350, 420], 310, 220));
        assert_eq!(essai(Action::Vitesse { id: a, vitesse: 2.0 }), (vec![25, 50, 100, 200, 270], 160, 70));
        assert_eq!(essai(Action::Enchainer { id: b, duree: 30 }), (vec![50, 70, 120, 220, 290], 180, 90));
        assert_eq!(essai(Action::Inserer { media: 1, image: 120 }), (vec![50, 100, 250, 350, 420], 310, 220), "coupe le clip, ce qui commence là suit la suite");
        let m = p.copier(&[c]);
        assert_eq!(essai(Action::Coller { morceaux: m, image: 100, scene: None }), (vec![50, 200, 250, 350, 420], 310, 220));
        assert_eq!(essai(Action::Couper { image: 150, id: None }), tout(&p));
        assert_eq!(essai(Action::Poser { media: 1, debut: 0, piste: Piste::Video }), tout(&p));
        // Le fondu qu'on enlève rend chaque titre à sa place.
        let q = faire(&p, Action::Enchainer { id: b, duree: 30 });
        assert_eq!(tout(&faire(&q, Action::Enchainer { id: b, duree: 0 })), tout(&p));
    }

    #[test]
    fn chaque_copie_liee_suit_son_clip() {
        let mut p = film();
        let s = p.scenes[0].id;
        let b = p.appliquer(Action::PoserScene { id: s, debut: 220 }).unwrap().unwrap();
        let range = p.appliquer(Action::CreerScene { nom: "Rangée".into(), calques: vec![Calque::nouveau(0, 0, 0, Forme::Rond, None)], debut: None }).unwrap().unwrap();
        let debuts = |p: &Projet| [s, b, range].map(|id| (p.bornes(id).0, p.scenes.iter().find(|x| x.id == id).unwrap().debut));
        assert_eq!(debuts(&p), [(120, 120), (220, 220), (0, 0)]);
        let q = faire(&p, Action::Rogner { id: p.clips[0].id, depuis: 20, duree: 80 });
        assert_eq!(debuts(&q), [(100, 100), (200, 200), (0, 0)], "celle de Médias ne bouge pas");
        assert_eq!((q.contenu(s), q.contenu(b), q.copies(s).count()), (p.contenu(s), p.contenu(b), 2));
        // Déplacer le clip qui porte une seule copie ne déplace que celle-là.
        let q = faire(&p, Action::DeplacerClip { id: p.clips[2].id, rang: 1 });
        assert_eq!(debuts(&q), [(220, 220), (120, 120), (0, 0)]);
        let q = faire(&p, Action::Inserer { media: 1, image: 200 });
        assert_eq!(debuts(&q), [(120, 120), (320, 320), (0, 0)]);
    }

    #[test]
    fn sans_le_reglage_rien_ne_suit() {
        let mut p = film();
        p.appliquer(Action::Suivre { oui: false }).unwrap();
        let id = p.clips[0].id;
        assert_eq!(tout(&faire(&p, Action::Supprimer { id })), tout(&p));
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        // Le dernier clip parti, il n'y a plus rien à suivre.
        let mut p = film();
        for id in p.clips.iter().map(|c| c.id).collect::<Vec<_>>() {
            p.appliquer(Action::Supprimer { id }).unwrap();
        }
        assert!(p.clips.is_empty() && p.titres.len() == 5);
        let mut v: serde_json::Value = serde_json::from_str(&p.ecrire()).unwrap();
        v.as_object_mut().unwrap().remove("tout_suit").unwrap();
        for t in v["titres"].as_array_mut().unwrap() {
            t.as_object_mut().unwrap().remove("sous_titre").unwrap();
        }
        assert_eq!(Projet::lire(&v.to_string()).unwrap(), p, "un film d'avant");
    }

    #[test]
    fn les_sous_titres_s_en_vont_avec_les_mots() {
        let mut p = film();
        p.titres.clear();
        let st = |debut, duree| SousTitre { debut, duree, texte: "mots".into() };
        p.appliquer(Action::AjouterSousTitres { titres: vec![st(10, 40), st(60, 40), st(110, 80)] }).unwrap();
        let [a, b] = [0, 1].map(|i| p.clips[i].id);
        let essai = |action| faire(&p, action).titres.iter().map(|t| (t.debut, t.duree)).collect::<Vec<_>>();
        assert_eq!(essai(Action::Supprimer { id: a }), [(10, 80)]);
        assert_eq!(essai(Action::Rogner { id: a, depuis: 30, duree: 50 }), [(0, 20), (30, 20), (60, 80)]);
        assert_eq!(essai(Action::Vitesse { id: b, vitesse: 2.0 }), [(10, 40), (60, 40), (105, 40)]);
        assert_eq!(essai(Action::DeplacerClip { id: b, rang: 0 }), [(110, 40), (160, 40), (10, 80)]);
    }
}
