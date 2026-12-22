//! Les calques de la page Motion : un dessin dont chaque réglage peut changer avec le temps.

use crate::action::{DUREE_MIN, Refus, TEMPS_MAX, TROP_COURT, TROP_LOIN};
use crate::{IMAGES_PAR_SECONDE, Id, Images};
use anim::{Cle, Courbe, Effet, Mouvement, valeur_a};
use serde::{Deserialize, Serialize};

const DUREE_NEUF: Images = 5 * IMAGES_PAR_SECONDE;
const CLES_MAX: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Forme {
    Texte,
    Rond,
    Carre,
    /// Couvre toute l'image quand sa taille est 1.
    Fond,
    Triangle,
    Etoile,
    Fleche,
    /// Une photo importée, avec sa transparence.
    Image,
}

/// Un réglage : fixe tant qu'il n'a pas d'image clé.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Valeur {
    pub base: f64,
    /// Triées. `t` compte des images entières depuis le début du calque.
    #[serde(default)]
    pub cles: Vec<Cle>,
}

impl Valeur {
    fn fixe(base: f64) -> Self {
        Self { base, cles: vec![] }
    }

    /// Valeur `t` images après le début du calque.
    pub fn a(&self, t: Images) -> f64 {
        valeur_a(&self.cles, f64::from(t)).unwrap_or(self.base)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Propriete {
    X,
    Y,
    Taille,
    Rotation,
    Opacite,
    /// Étire le calque en largeur seulement : 1 garde sa forme.
    Largeur,
}

impl Propriete {
    pub const TOUTES: [Self; 6] = [Self::X, Self::Y, Self::Taille, Self::Largeur, Self::Rotation, Self::Opacite];

    pub fn limites(self) -> std::ops::RangeInclusive<f64> {
        match self {
            // Hors de l'image aussi : un calque peut arriver de l'extérieur.
            Self::X | Self::Y => -3.0..=4.0,
            Self::Taille => 0.0..=5.0,
            Self::Rotation => -3600.0..=3600.0,
            Self::Opacite => 0.0..=1.0,
            Self::Largeur => 0.05..=10.0,
        }
    }
}

/// Quand un effet joue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Moment {
    Entree,
    Sortie,
    /// Pendant toute la durée du calque.
    Continu,
}

impl Moment {
    pub fn effets(self) -> &'static [Effet] {
        if self == Self::Continu { &Effet::SANS_FIN } else { &Effet::PASSAGES }
    }
}

/// Une arrivée ou un départ.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    pub effet: Effet,
    pub duree: Images,
}

/// Couleur prise par le calque à ce moment, compté depuis son début.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CleCouleur {
    pub t: Images,
    pub couleur: [u8; 3],
}

fn un() -> Valeur {
    Valeur::fixe(1.0)
}

fn jost() -> String {
    "Jost".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calque {
    pub id: Id,
    pub forme: Forme,
    /// Pour un calque de texte.
    #[serde(default)]
    pub texte: String,
    pub couleur: [u8; 3],
    /// Triées. Vide : la couleur ne change pas.
    #[serde(default)]
    pub couleurs: Vec<CleCouleur>,
    pub visible: bool,
    pub debut: Images,
    pub duree: Images,
    /// Centre, en part de la largeur et de la hauteur de l'image.
    pub x: Valeur,
    pub y: Valeur,
    /// Hauteur, en part du petit côté de l'image.
    pub taille: Valeur,
    /// En degrés, dans le sens des aiguilles d'une montre.
    pub rotation: Valeur,
    pub opacite: Valeur,
    #[serde(default = "un")]
    pub largeur: Valeur,
    /// La scène Motion qui le contient. 0 dans une modification : il n'en change pas.
    #[serde(default)]
    pub scene: Id,
    #[serde(default = "jost")]
    pub police: String,
    /// Fichier montré par une `Forme::Image`.
    #[serde(default)]
    pub media: Option<Id>,
    #[serde(default)]
    pub entree: Option<Passage>,
    #[serde(default)]
    pub sortie: Option<Passage>,
    #[serde(default)]
    pub continu: Option<Effet>,
}

impl Calque {
    pub(crate) fn nouveau(id: Id, scene: Id, debut: Images, forme: Forme, media: Option<Id>) -> Self {
        let (texte, couleur, taille) = match forme {
            Forme::Texte => ("Votre texte", [255, 255, 255], 0.16),
            Forme::Rond => ("", [242, 84, 45], 0.4),
            Forme::Carre => ("", [75, 123, 255], 0.4),
            Forme::Fond => ("", [249, 200, 14], 1.0),
            Forme::Triangle => ("", [24, 168, 119], 0.4),
            Forme::Etoile => ("", [249, 200, 14], 0.4),
            Forme::Fleche => ("", [255, 255, 255], 0.3),
            Forme::Image => ("", [255, 255, 255], 0.7),
        };
        Self {
            id,
            forme,
            texte: texte.into(),
            couleur,
            couleurs: vec![],
            visible: true,
            debut,
            duree: DUREE_NEUF,
            x: Valeur::fixe(0.5),
            y: Valeur::fixe(0.5),
            taille: Valeur::fixe(taille),
            rotation: Valeur::fixe(0.0),
            opacite: Valeur::fixe(1.0),
            largeur: un(),
            scene,
            police: jost(),
            media,
            entree: None,
            sortie: None,
            continu: None,
        }
    }

    pub fn valeur(&self, p: Propriete) -> &Valeur {
        match p {
            Propriete::X => &self.x,
            Propriete::Y => &self.y,
            Propriete::Taille => &self.taille,
            Propriete::Rotation => &self.rotation,
            Propriete::Opacite => &self.opacite,
            Propriete::Largeur => &self.largeur,
        }
    }

    pub fn valeur_mut(&mut self, p: Propriete) -> &mut Valeur {
        match p {
            Propriete::X => &mut self.x,
            Propriete::Y => &mut self.y,
            Propriete::Taille => &mut self.taille,
            Propriete::Rotation => &mut self.rotation,
            Propriete::Opacite => &mut self.opacite,
            Propriete::Largeur => &mut self.largeur,
        }
    }

    /// Pose une image clé, ou change celle qui est déjà là.
    /// Couleur `t` images après le début du calque.
    pub fn teinte(&self, t: Images) -> [u8; 3] {
        let i = self.couleurs.partition_point(|c| c.t <= t);
        match (i.checked_sub(1).map(|i| self.couleurs[i]), self.couleurs.get(i)) {
            (None, None) => self.couleur,
            (Some(a), None) => a.couleur,
            (None, Some(b)) => b.couleur,
            (Some(a), Some(b)) => {
                let part = Courbe::DOUCE.valeur(f64::from(t - a.t) / f64::from(b.t - a.t));
                std::array::from_fn(|i| {
                    let (a, b) = (f64::from(a.couleur[i]), f64::from(b.couleur[i]));
                    (a + (b - a) * part).round() as u8
                })
            }
        }
    }

    /// Moments de tous ses losanges.
    pub fn moments(&self) -> impl Iterator<Item = Images> + '_ {
        let cles = Propriete::TOUTES.into_iter().flat_map(|p| self.valeur(p).cles.iter().map(|c| c.t as Images));
        cles.chain(self.couleurs.iter().map(|c| c.t))
    }

    pub fn poser_couleur(&mut self, t: Images, couleur: [u8; 3]) {
        let i = self.couleurs.partition_point(|c| c.t < t);
        match self.couleurs.get_mut(i) {
            Some(c) if c.t == t => c.couleur = couleur,
            _ => self.couleurs.insert(i, CleCouleur { t, couleur }),
        }
    }

    pub fn poser_cle(&mut self, p: Propriete, t: Images, valeur: f64) {
        let (cles, t) = (&mut self.valeur_mut(p).cles, f64::from(t));
        let i = cles.partition_point(|c| c.t < t);
        match cles.get_mut(i) {
            Some(c) if c.t == t => c.valeur = valeur,
            _ => cles.insert(i, Cle { t, valeur, courbe: Courbe::DOUCE }),
        }
    }

    pub(crate) fn animer(&mut self, moment: Moment, effet: Option<Effet>, duree: Option<Images>) -> Result<(), Refus> {
        if effet.is_some_and(|e| !moment.effets().contains(&e)) {
            return Err(Refus("Cet effet ne va pas à ce moment."));
        }
        let passage = |ancien: Option<Passage>, normale: Images| effet.map(|effet| Passage {
            effet,
            duree: duree.or(ancien.map(|p| p.duree)).unwrap_or(if effet.decoupe() { 27 } else { normale }),
        });
        match moment {
            Moment::Entree => self.entree = passage(self.entree, 18),
            Moment::Sortie => self.sortie = passage(self.sortie, 12),
            Moment::Continu => self.continu = effet,
        }
        Ok(())
    }

    /// Arrivée et départ en cours : effet, avancée de 0 (absent) à 1 (en place), et si c'est un départ.
    fn passages(&self, t: Images) -> impl Iterator<Item = (Effet, f64, bool)> {
        let part = |p: Passage, reste: Images| {
            // Sur un calque très court, l'arrivée et le départ se partagent sa durée.
            let duree = p.duree.min(self.duree / 2).max(1);
            // Seul un texte se découpe.
            let effet = if p.effet.decoupe() && self.forme != Forme::Texte { Effet::Fondu } else { p.effet };
            (effet, f64::from(reste) / f64::from(duree))
        };
        let entree = self.entree.map(|p| part(p, t)).map(|(e, a)| (e, a, false));
        let sortie = self.sortie.map(|p| part(p, self.duree.saturating_sub(t + 1))).map(|(e, a)| (e, a, true));
        entree.into_iter().chain(sortie)
    }

    /// Ce que ses effets font au calque entier, `t` images après son début.
    pub fn mouvement(&self, t: Images) -> Mouvement {
        let temps = f64::from(t) / f64::from(IMAGES_PAR_SECONDE);
        let continu = self.continu.map_or(Mouvement::POSE, |e| e.sans_fin(temps, f64::from(t) / f64::from(self.duree.max(1))));
        self.passages(t).fold(continu, |m, (e, p, depart)| m.avec(e.passage(p, depart)))
    }

    /// Ce que ses effets font à une lettre : (son rang, le nombre de lettres), et pareil pour son mot.
    pub fn morceau(&self, t: Images, lettre: (usize, usize), mot: (usize, usize)) -> Mouvement {
        self.passages(t).fold(Mouvement::POSE, |m, (e, p, _)| {
            let (rang, total) = if e == Effet::Mots { mot } else { lettre };
            m.avec(e.morceau(p, rang, total))
        })
    }

    /// Un fichier ou une action venue d'ailleurs ne doit jamais faire planter le dessin.
    pub(crate) fn verifier(&self) -> Result<(), Refus> {
        if self.duree < DUREE_MIN {
            return Err(TROP_COURT);
        }
        if self.debut > TEMPS_MAX || self.duree > TEMPS_MAX {
            return Err(TROP_LOIN);
        }
        if self.texte.chars().count() > 500 {
            return Err(Refus("Ce texte est trop long."));
        }
        if [self.entree, self.sortie].iter().flatten().any(|p| !(1..=TEMPS_MAX).contains(&p.duree) || !Effet::PASSAGES.contains(&p.effet))
            || self.continu.is_some_and(|e| !Effet::SANS_FIN.contains(&e))
        {
            return Err(Refus("Cet effet ne va pas à ce moment."));
        }
        if self.couleurs.len() > CLES_MAX || self.couleurs.iter().any(|c| c.t > TEMPS_MAX) || !self.couleurs.is_sorted_by(|a, b| a.t < b.t) {
            return Err(Refus("Les couleurs de ce calque sont en désordre."));
        }
        for p in Propriete::TOUTES {
            let (v, l) = (self.valeur(p), p.limites());
            if !l.contains(&v.base) || !v.cles.iter().all(|c| l.contains(&c.valeur)) {
                return Err(Refus("Cette valeur est trop grande ou trop petite."));
            }
            let temps_bon = |t: f64| (0.0..=f64::from(TEMPS_MAX)).contains(&t) && t.fract() == 0.0;
            let courbe_bonne = |c: Courbe| [c.0, c.2].iter().all(|x| (0.0..=1.0).contains(x)) && [c.1, c.3].iter().all(|y| (-3.0..=4.0).contains(y));
            if v.cles.len() > CLES_MAX
                || !v.cles.iter().all(|c| temps_bon(c.t) && courbe_bonne(c.courbe))
                || !v.cles.is_sorted_by(|a, b| a.t < b.t)
            {
                return Err(Refus("Les images clés de ce calque sont en désordre."));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Format, Projet};

    fn film(forme: Forme) -> (Projet, Id) {
        let mut p = Projet::nouveau(Format::Paysage);
        let id = p.appliquer(Action::AjouterCalque { debut: 30, forme, scene: None, media: None }).unwrap().unwrap();
        (p, id)
    }

    #[test]
    fn la_couleur_change_avec_le_temps() {
        let (mut p, _) = film(Forme::Rond);
        let mut c = p.calques[0].clone();
        assert_eq!(c.teinte(40), c.couleur);
        c.poser_couleur(20, [200, 100, 0]);
        c.poser_couleur(10, [0, 0, 0]);
        assert_eq!([0, 10, 15, 20, 90].map(|t| c.teinte(t)[0]), [0, 0, 100, 200, 200]);
        p.appliquer(Action::ModifierCalque { calque: c.clone() }).unwrap();
        c.couleurs.reverse();
        assert!(p.appliquer(Action::ModifierCalque { calque: c }).is_err());
    }

    #[test]
    fn une_image_cle_se_pose_au_moment_du_film_et_s_anime() {
        let (mut p, id) = film(Forme::Rond);
        assert_eq!(p.duree(), 180);
        let regler = |valeur, image| Action::ReglerCalque { id, propriete: Propriete::X, valeur, image };
        p.appliquer(regler(0.0, Some(40))).unwrap();
        p.appliquer(regler(1.0, Some(60))).unwrap();
        p.appliquer(regler(0.2, Some(40))).unwrap();
        let x = &p.calques[0].x;
        assert_eq!(x.cles.iter().map(|c| (c.t, c.valeur)).collect::<Vec<_>>(), [(10.0, 0.2), (30.0, 1.0)]);
        assert!((x.a(20) - 0.6).abs() < 1e-6 && x.a(0) == 0.2 && x.a(100) == 1.0);
        assert!(p.appliquer(regler(1.0, Some(10))).is_err(), "avant le début du calque");
    }

    #[test]
    fn les_effets_laissent_le_calque_en_place_au_milieu() {
        for moment in [Moment::Entree, Moment::Sortie] {
            for &e in moment.effets() {
                for duree in [DUREE_MIN, 150] {
                    let (mut p, id) = film(Forme::Texte);
                    p.calques[0].duree = duree;
                    p.appliquer(Action::AnimerCalque { id, moment, effet: Some(e), duree: None }).unwrap();
                    let c = &p.calques[0];
                    let bord = if moment == Moment::Entree { 0 } else { duree - 1 };
                    if duree > DUREE_MIN {
                        assert_ne!((c.mouvement(bord), c.morceau(bord, (4, 5), (1, 2))), (Mouvement::POSE, Mouvement::POSE), "{e:?}");
                    }
                    let milieu = duree / 2;
                    assert_eq!((c.mouvement(milieu), c.morceau(milieu, (4, 5), (1, 2))), (Mouvement::POSE, Mouvement::POSE), "{e:?} {duree}");
                }
            }
        }
        let (mut p, id) = film(Forme::Rond);
        let animer = |moment, effet| Action::AnimerCalque { id, moment, effet, duree: Some(10) };
        assert!(p.appliquer(animer(Moment::Entree, Some(Effet::Flotte))).is_err());
        p.appliquer(animer(Moment::Entree, Some(Effet::Mots))).unwrap();
        assert!(p.calques[0].mouvement(0).opacite < 0.01, "un rond ne se découpe pas : il apparaît");
        p.appliquer(animer(Moment::Entree, None)).unwrap();
        assert_eq!(p.calques[0].mouvement(0), Mouvement::POSE);
    }

    #[test]
    fn un_calque_fou_est_refuse_sans_rien_changer() {
        let (mut p, id) = film(Forme::Carre);
        let avant = p.clone();
        let cle = |t| Cle { t, valeur: 0.5, courbe: Courbe::DROITE };
        let mut fous = vec![];
        for cles in [vec![cle(5.0), cle(5.0)], vec![cle(f64::NAN)], vec![cle(1.5)], vec![Cle { valeur: f64::INFINITY, ..cle(0.0) }], vec![Cle { courbe: Courbe(2.0, 0.0, 0.0, f64::NAN), ..cle(0.0) }]] {
            let mut c = avant.calques[0].clone();
            c.y.cles = cles;
            fous.push(Action::ModifierCalque { calque: c });
        }
        fous.push(Action::ReglerCalque { id, propriete: Propriete::Opacite, valeur: 2.0, image: None });
        fous.push(Action::AjouterCalque { debut: u32::MAX, forme: Forme::Rond, scene: None, media: None });
        for a in fous {
            assert!(p.appliquer(a.clone()).is_err(), "{a:?}");
            assert_eq!(p, avant);
        }
        p.appliquer(Action::Supprimer { id }).unwrap();
        assert!(p.calques.is_empty());
    }

    #[test]
    fn une_scene_se_deplace_s_etire_se_duplique_et_se_supprime_en_entier() {
        let (mut p, a) = film(Forme::Fond);
        let ajouter = |debut, scene| Action::AjouterCalque { debut, forme: Forme::Texte, scene, media: None };
        let b = p.appliquer(ajouter(60, None)).unwrap().unwrap();
        let s = p.scenes[0].id;
        assert_eq!((p.scenes.len(), p.bornes(s)), (1, (30, 180)), "un calque posé pendant une scène la rejoint");
        assert!(p.appliquer(ajouter(60, Some(a))).is_err(), "un calque n'est pas une scène");
        p.appliquer(Action::Deplacer { id: s, debut: 0 }).unwrap();
        assert_eq!(p.calques.iter().map(|c| c.debut).collect::<Vec<_>>(), [0, 30]);
        p.appliquer(Action::EtirerScene { id: s, duree: 100 }).unwrap();
        assert_eq!(p.calques.iter().map(|c| c.duree).collect::<Vec<_>>(), [100, 70]);
        assert!(p.appliquer(Action::EtirerScene { id: s, duree: 31 }).is_err());
        let neuve = p.appliquer(Action::Dupliquer { id: s }).unwrap().unwrap();
        assert_eq!((p.bornes(neuve), p.calques.len(), p.duree()), ((100, 100), 4, 200));
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        p.appliquer(Action::Supprimer { id: s }).unwrap();
        assert_eq!((p.scenes.len(), p.calques.len()), (1, 2));
        assert!(p.appliquer(Action::Supprimer { id: b }).is_err());
        let vide = p.appliquer(Action::AjouterScene { debut: 500 }).unwrap().unwrap();
        assert_eq!((p.bornes(vide).0, p.duree()), (500, 200), "une scène vide n'allonge pas le film");
        p.appliquer(ajouter(510, Some(vide))).unwrap();
        assert_eq!(p.bornes(vide), (500, 160), "elle garde son début, même si rien n'y bouge encore");
    }

    #[test]
    fn un_film_de_la_deuxieme_version_garde_ses_calques_dans_une_scene() {
        let calque = |id| format!(r#"{{"id":{id},"forme":"texte","texte":"Salut","couleur":[1,2,3],"visible":true,"debut":0,"duree":150,"x":{{"base":0.5}},"y":{{"base":0.5}},"taille":{{"base":0.16}},"rotation":{{"base":-17.0,"cles":[{{"t":18.0,"valeur":11.0,"courbe":[0.65,0.0,0.35,1.0]}}]}},"opacite":{{"base":1.0}}}}"#);
        let ancien = format!(r#"{{"version":2,"format":"paysage","medias":[],"clips":[],"titres":[],"musiques":[],"calques":[{},{}],"coupees":[],"prochain_id":4}}"#, calque(2), calque(3));
        let p = Projet::lire(&ancien).unwrap();
        assert_eq!((p.scenes.len(), p.bornes(p.scenes[0].id)), (1, (0, 150)));
        assert!(p.calques.iter().all(|c| c.scene == p.scenes[0].id && c.largeur.base == 1.0 && c.police == "Jost" && c.rotation.cles.len() == 1));
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
    }

    #[test]
    fn une_sortie_est_finie_a_la_derniere_image() {
        for effet in Effet::PASSAGES.into_iter().filter(|e| !e.decoupe()) {
            let (mut p, id) = film(Forme::Carre);
            p.appliquer(Action::AnimerCalque { id, moment: Moment::Sortie, effet: Some(effet), duree: None }).unwrap();
            let c = &p.calques[0];
            assert_eq!(c.mouvement(c.duree - 1), effet.passage(0.0, true), "{effet:?}");
        }
    }

    #[test]
    fn une_photo_devient_un_calque() {
        let mut p = Projet::nouveau(Format::Paysage);
        let photo = |calque, genre| Action::Importer { chemin: "p.png".into(), genre, duree: 90, a_du_son: false, bruitage: None, proportion: 0.5, calque };
        assert!(p.appliquer(photo(Some(0), crate::Genre::Video)).is_err());
        assert!(p.medias.is_empty());
        let id = p.appliquer(photo(Some(12), crate::Genre::Image)).unwrap().unwrap();
        assert!(p.clips.is_empty() && p.calques[0].id == id && p.calques[0].debut == 12);
        assert_eq!(p.media(p.calques[0].media.unwrap()).unwrap().proportion, 0.5);
        // Une modification qui ne parle ni de la scène ni du fichier les garde.
        let mut c = p.calques[0].clone();
        (c.scene, c.media, c.duree) = (0, None, 60);
        p.appliquer(Action::ModifierCalque { calque: c }).unwrap();
        assert!(p.calques[0].media.is_some() && p.calques[0].scene != 0 && p.calques[0].duree == 60);
        assert!(p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Image, scene: None, media: None }).is_err());
    }

    #[test]
    fn un_film_de_la_premiere_version_s_ouvre_et_monte_de_version() {
        let ancien = r#"{"version":1,"format":"paysage","medias":[],"clips":[],"titres":[],"musiques":[],"coupees":[],"prochain_id":1}"#;
        let mut p = Projet::lire(ancien).unwrap();
        assert_eq!(p.version, crate::VERSION);
        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Fond, scene: None, media: None }).unwrap();
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
    }
}
