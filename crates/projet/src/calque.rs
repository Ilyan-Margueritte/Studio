//! Les calques de la page Motion : un dessin dont chaque réglage peut changer avec le temps.

use crate::action::{DUREE_MIN, Refus, TEMPS_MAX, TROP_COURT, TROP_LOIN};
use crate::passages::{ENTREE, MAUVAIS_MOMENT, Passage, Passages, SORTIE};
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
    /// Sa taille est sa longueur.
    Trait,
    Anneau,
    Cadre,
    Coeur,
    /// Bulle de dialogue, la pointe en bas à gauche.
    Bulle,
    Hexagone,
    // Les autocollants : animés tout seuls, en plusieurs couleurs autour de celle du calque.
    Sourire,
    Feu,
    Eclair,
    Soleil,
    Couronne,
    Cloche,
    Coche,
    Croix,
    Etincelles,
    /// Une tache de lumière douce, qui s'efface vers ses bords.
    Lueur,
    /// Ne se dessine pas : déplace les autres calques de sa scène. Voir [`Projet::vue`](crate::Projet::vue).
    Camera,
}

impl Forme {
    pub const AUTOCOLLANTS: [Self; 9] = [Self::Sourire, Self::Feu, Self::Eclair, Self::Soleil, Self::Couronne, Self::Cloche, Self::Coche, Self::Croix, Self::Etincelles];

    /// Épaisseur normale du bord, en part de la hauteur, pour les formes qui en ont un.
    pub fn epaisseur(self) -> Option<f64> {
        match self {
            Self::Trait => Some(0.04),
            Self::Anneau => Some(0.12),
            Self::Cadre => Some(0.06),
            _ => None,
        }
    }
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
    pub fn fixe(base: f64) -> Self {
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
    /// 0 : sur l'image. Plus : au loin. Moins : tout près. Se voit quand la caméra bouge.
    Profondeur,
}

impl Propriete {
    pub const TOUTES: [Self; 7] = [Self::X, Self::Y, Self::Taille, Self::Largeur, Self::Rotation, Self::Opacite, Self::Profondeur];

    pub fn limites(self) -> std::ops::RangeInclusive<f64> {
        match self {
            // Hors de l'image aussi : un calque peut arriver de l'extérieur.
            Self::X | Self::Y => -3.0..=4.0,
            Self::Taille => 0.0..=5.0,
            Self::Rotation => -3600.0..=3600.0,
            Self::Opacite => 0.0..=1.0,
            Self::Largeur => 0.05..=10.0,
            Self::Profondeur => -0.7..=5.0,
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

/// Couleur prise par le calque à ce moment, compté depuis son début.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CleCouleur {
    pub t: Images,
    pub couleur: [u8; 3],
}

fn un() -> Valeur {
    Valeur::fixe(1.0)
}

fn zero() -> Valeur {
    Valeur::fixe(0.0)
}

fn blanc() -> [u8; 3] {
    [255; 3]
}

fn vers_le_bas() -> f64 {
    90.0
}

fn jost() -> String {
    "Jost".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calque {
    pub id: Id,
    /// Vide : il porte le nom de sa forme ou son texte. Vide dans une modification : il n'en change pas.
    #[serde(default)]
    pub nom: String,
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
    /// Épaisseur d'un trait, d'un anneau ou d'un cadre, en part de sa hauteur. 0 : celle de sa forme.
    #[serde(default)]
    pub epaisseur: f64,
    /// Longueur d'une ligne de texte avant de passer à la suivante, en part de la largeur de l'image.
    /// 0, comme dans les anciens films : les lignes se coupent comme si le texte avait sa taille d'origine.
    #[serde(default)]
    pub colonne: f64,
    #[serde(default = "zero")]
    pub profondeur: Valeur,
    /// De 0 à 1, comme les réglages suivants. Sur une caméra : le flou de ce qui est loin de l'endroit net.
    #[serde(default)]
    pub flou: f64,
    /// Traînée laissée par un mouvement rapide. Sur une caméra : pour toute la scène.
    #[serde(default)]
    pub flou_mouvement: f64,
    /// Grain de film, sur toute l'image tant que ce calque se voit.
    #[serde(default)]
    pub grain: f64,
    /// Coins ronds d'une forme ou d'une photo. 1 : autant que possible.
    #[serde(default)]
    pub arrondi: f64,
    /// Épaisseur du trait autour, en part de la hauteur. 0 : aucun.
    #[serde(default)]
    pub contour: f64,
    #[serde(default = "blanc")]
    pub contour_couleur: [u8; 3],
    /// Seulement le contour : on voit à travers.
    #[serde(default)]
    pub vide: bool,
    #[serde(default)]
    pub ombre: f64,
    /// Lumière de sa propre couleur, autour de lui.
    #[serde(default)]
    pub halo: f64,
    /// Couleur d'arrivée d'un dégradé qui part de `couleur`.
    #[serde(default)]
    pub degrade: Option<[u8; 3]>,
    /// En degrés : 0 vers la droite, 90 vers le bas.
    #[serde(default = "vers_le_bas")]
    pub degrade_angle: f64,
    /// Le dégradé part du milieu.
    #[serde(default)]
    pub degrade_rond: bool,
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
            Forme::Trait => ("", [255, 255, 255], 0.5),
            Forme::Anneau => ("", [249, 200, 14], 0.4),
            Forme::Cadre => ("", [255, 255, 255], 0.6),
            Forme::Coeur => ("", [242, 84, 45], 0.4),
            Forme::Bulle => ("", [255, 255, 255], 0.4),
            Forme::Hexagone => ("", [75, 123, 255], 0.4),
            Forme::Sourire | Forme::Eclair | Forme::Couronne | Forme::Etincelles => ("", [249, 200, 14], 0.4),
            Forme::Feu | Forme::Cloche => ("", [242, 84, 45], 0.4),
            Forme::Soleil => ("", [255, 150, 30], 0.4),
            Forme::Coche => ("", [24, 168, 119], 0.4),
            Forme::Croix => ("", [224, 16, 47], 0.4),
            Forme::Lueur => ("", [75, 123, 255], 1.0),
            Forme::Camera => ("", [255, 255, 255], 1.0),
        };
        Self {
            id,
            nom: String::new(),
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
            epaisseur: 0.0,
            colonne: 0.0,
            profondeur: zero(),
            flou: 0.0,
            flou_mouvement: 0.0,
            grain: 0.0,
            arrondi: 0.0,
            contour: 0.0,
            contour_couleur: blanc(),
            vide: false,
            ombre: 0.0,
            halo: 0.0,
            degrade: None,
            degrade_angle: vers_le_bas(),
            degrade_rond: false,
        }
    }

    /// Les réglages animables qui changent quelque chose à ce calque.
    pub fn reglages(&self) -> impl Iterator<Item = Propriete> {
        use Propriete::*;
        let camera = self.forme == Forme::Camera;
        Propriete::TOUTES.into_iter().filter(move |p| if camera { matches!(p, X | Y | Taille | Profondeur) } else { true })
    }

    pub fn valeur(&self, p: Propriete) -> &Valeur {
        match p {
            Propriete::X => &self.x,
            Propriete::Y => &self.y,
            Propriete::Taille => &self.taille,
            Propriete::Rotation => &self.rotation,
            Propriete::Opacite => &self.opacite,
            Propriete::Largeur => &self.largeur,
            Propriete::Profondeur => &self.profondeur,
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
            Propriete::Profondeur => &mut self.profondeur,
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
            return Err(MAUVAIS_MOMENT);
        }
        let passage = |ancien, normale| effet.map(|e| Passage::choisir(e, ancien, duree, normale, &self.texte));
        match moment {
            Moment::Entree => self.entree = passage(self.entree, ENTREE),
            Moment::Sortie => self.sortie = passage(self.sortie, SORTIE),
            Moment::Continu => self.continu = effet,
        }
        Ok(())
    }

    /// Les effets qui se voient sur ce calque. `plein` : il couvre toute l'image, et ses bords ne
    /// doivent pas se découvrir.
    pub fn effets(&self, moment: Moment, plein: bool) -> impl Iterator<Item = Effet> {
        use Effet::*;
        let rond = matches!(self.forme, Forme::Rond | Forme::Anneau | Forme::Lueur) && self.largeur.cles.is_empty() && self.largeur.base == 1.0;
        let nombre = self.texte.contains(|c: char| c.is_ascii_digit());
        let texte = self.forme == Forme::Texte;
        moment.effets().iter().copied().filter(move |e| {
            !(e.decoupe() && !texte
                || *e == Compteur && !nombre
                || rond && matches!(e, Tourne | Balance | TourneSansFin | Berce)
                || plein && matches!(e, Rebondit | Tourne | Tombe | Balance | Gelatine | TourneSansFin | Saute | VaEtVient))
        })
    }

    pub fn epaisseur(&self) -> f64 {
        if self.epaisseur > 0.0 { self.epaisseur } else { self.forme.epaisseur().unwrap_or(0.0) }
    }

    pub fn passages(&self) -> Passages<'_> {
        Passages { entree: self.entree, sortie: self.sortie, duree: self.duree, texte: (self.forme == Forme::Texte).then_some(self.texte.as_str()) }
    }

    /// Ce que son effet continu fait au calque entier, `t` images après son début.
    pub fn continuer(&self, t: Images) -> Mouvement {
        let temps = f64::from(t) / f64::from(IMAGES_PAR_SECONDE);
        self.continu.map_or(Mouvement::POSE, |e| e.sans_fin(temps, f64::from(t) / f64::from(self.duree.max(1))))
    }

    /// Ce que ses effets font au calque entier, `t` images après son début.
    pub fn mouvement(&self, t: Images) -> Mouvement {
        self.continuer(t).avec(self.passages().mouvement(t))
    }

    /// Ce que ses effets font à une lettre : (son rang, le nombre de lettres), et pareil pour son mot.
    pub fn morceau(&self, t: Images, lettre: (usize, usize), mot: (usize, usize)) -> Mouvement {
        let temps = f64::from(t) / f64::from(IMAGES_PAR_SECONDE);
        let continu = self.continu.map_or(Mouvement::POSE, |e| e.lettre_sans_fin(temps, lettre.0));
        continu.avec(self.passages().morceau(t, lettre, mot))
    }

    /// Un fichier ou une action venue d'ailleurs ne doit jamais faire planter le dessin.
    pub(crate) fn verifier(&self) -> Result<(), Refus> {
        if self.duree < DUREE_MIN {
            return Err(TROP_COURT);
        }
        if self.debut > TEMPS_MAX || self.duree > TEMPS_MAX {
            return Err(TROP_LOIN);
        }
        crate::action::verifier_nom(&self.nom)?;
        if self.texte.chars().count() > 500 {
            return Err(Refus("Ce texte est trop long."));
        }
        crate::passages::verifier([self.entree, self.sortie])?;
        if self.continu.is_some_and(|e| !Effet::SANS_FIN.contains(&e)) {
            return Err(MAUVAIS_MOMENT);
        }
        if self.colonne != 0.0 && !(0.1..=2.0).contains(&self.colonne) {
            return Err(Refus("Cette longueur de ligne est trop grande ou trop petite."));
        }
        if !(0.0..=0.5).contains(&self.epaisseur) {
            return Err(Refus("Cette épaisseur est trop grande ou trop petite."));
        }
        let parts = [self.flou, self.flou_mouvement, self.grain, self.arrondi, self.ombre, self.halo, 2.0 * self.contour];
        if !parts.iter().all(|v| (0.0..=1.0).contains(v)) || !(-360.0..=360.0).contains(&self.degrade_angle) {
            return Err(Refus("Cet effet est trop fort."));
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

pub(crate) fn courbe_bonne(c: Courbe) -> bool {
    [c.0, c.2].iter().all(|x| (0.0..=1.0).contains(x)) && [c.1, c.3].iter().all(|y| (-3.0..=4.0).contains(y))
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
        p.appliquer(animer(Moment::Continu, Some(Effet::Vague))).unwrap();
        assert_eq!(p.calques[0].mouvement(50), Mouvement::POSE);
        p.appliquer(animer(Moment::Entree, None)).unwrap();
        assert_eq!(p.calques[0].mouvement(0), Mouvement::POSE);
    }

    #[test]
    fn on_ne_propose_que_les_effets_qui_se_voient() {
        let propose = |c: &Calque, m, plein, e| c.effets(m, plein).any(|x| x == e);
        let mut c = film(Forme::Rond).0.calques.remove(0);
        assert!(!propose(&c, Moment::Continu, false, Effet::TourneSansFin) && propose(&c, Moment::Continu, false, Effet::Saute));
        c.largeur.base = 2.0;
        assert!(propose(&c, Moment::Continu, false, Effet::TourneSansFin), "un ovale qui tourne se voit");
        let mut c = film(Forme::Texte).0.calques.remove(0);
        assert!(propose(&c, Moment::Entree, false, Effet::Mots) && !propose(&c, Moment::Entree, false, Effet::Compteur));
        c.texte = "250 films".into();
        assert!(propose(&c, Moment::Entree, false, Effet::Compteur));
        let c = film(Forme::Fond).0.calques.remove(0);
        assert!(propose(&c, Moment::Continu, true, Effet::Flotte) && !propose(&c, Moment::Continu, true, Effet::Saute));
        assert!(!c.effets(Moment::Entree, true).any(|e| e.decoupe()));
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
        for epaisseur in [f64::NAN, 0.6] {
            fous.push(Action::ModifierCalque { calque: Calque { epaisseur, ..avant.calques[0].clone() } });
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
