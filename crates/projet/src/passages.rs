//! Arriver et partir : le même calcul pour un calque de Motion et pour un titre du montage.

use crate::action::{Refus, TEMPS_MAX};
use crate::{Images, Moment, Titre};
use anim::{Animation, Courbe, Effet, Mouvement};
use serde::{Deserialize, Serialize};

/// Une arrivée ou un départ.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    pub effet: Effet,
    pub duree: Images,
    /// Sa vitesse, du départ à l'arrivée. Absente : celle de l'effet.
    #[serde(default)]
    pub courbe: Option<Courbe>,
}

impl Passage {
    /// Change d'effet en gardant la durée réglée, sauf entre un effet entier et un effet lettre par lettre.
    pub(crate) fn choisir(effet: Effet, ancien: Option<Self>, duree: Option<Images>, normale: Images, texte: &str) -> Self {
        let gardee = ancien.filter(|p| p.duree > 0 && p.effet.decoupe() == effet.decoupe()).map(|p| p.duree);
        let neuve = match effet {
            Effet::Compteur => 45,
            // Un long texte prend plus de temps, sans jamais traîner.
            e if e.decoupe() => (12 + texte.chars().count() as Images).clamp(27, 75),
            _ => normale,
        };
        Self { effet, duree: duree.or(gardee).unwrap_or(neuve), courbe: ancien.and_then(|p| p.courbe) }
    }
}

pub(crate) const ENTREE: Images = 18;
pub(crate) const SORTIE: Images = 12;
pub(crate) const MAUVAIS_MOMENT: Refus = Refus("Cet effet ne va pas à ce moment.");

/// Le curseur de la machine à écrire clignote encore un peu une fois le texte écrit.
const CURSEUR_RESTE: Images = 60;

/// L'arrivée et le départ d'un élément qui dure `duree`. `texte` : seul un texte se découpe.
#[derive(Clone, Copy)]
pub struct Passages<'a> {
    pub entree: Option<Passage>,
    pub sortie: Option<Passage>,
    pub duree: Images,
    pub texte: Option<&'a str>,
}

impl Passages<'_> {
    /// Durée vraiment jouée. Sur un élément très court, l'arrivée et le départ se partagent sa durée,
    /// et il reste toujours une image où il est en place.
    fn long(&self, p: Passage, depart: bool) -> Images {
        p.duree.min(self.duree.saturating_sub(depart.into()) / 2).max(1)
    }

    /// Ce qui joue `t` images après le début : effet, avancée de 0 (absent) à 1 (en place), si c'est un départ, et sa vitesse.
    fn en_cours(self, t: Images) -> impl Iterator<Item = (Effet, f64, bool, Option<Courbe>)> {
        let part = move |p: Passage, reste: Images, depart: bool| {
            let effet = if p.effet.decoupe() && self.texte.is_none() { Effet::Fondu } else { p.effet };
            (effet, f64::from(reste) / f64::from(self.long(p, depart)), depart, p.courbe)
        };
        let entree = self.entree.map(|p| part(p, t, false));
        // Compté depuis la dernière image : c'est elle qui doit être vide.
        let reste = self.duree.saturating_sub(t.saturating_add(1));
        let sortie = self.sortie.filter(|p| p.duree > 0).map(|p| part(p, reste, true));
        entree.into_iter().chain(sortie)
    }

    pub fn mouvement(self, t: Images) -> Mouvement {
        self.en_cours(t).fold(Mouvement::POSE, |m, (e, p, depart, c)| m.avec(e.passage_a(p, depart, c)))
    }

    /// Ce qui arrive à une lettre : (son rang, le nombre de lettres), et pareil pour son mot.
    pub fn morceau(self, t: Images, lettre: (usize, usize), mot: (usize, usize)) -> Mouvement {
        self.en_cours(t).fold(Mouvement::POSE, |m, (e, p, depart, c)| {
            let (rang, total) = if e == Effet::Mots { mot } else { lettre };
            m.avec(e.morceau_a(p, depart, rang, total, c))
        })
    }

    /// Opacité de ce qui est derrière un texte pendant que ses lettres arrivent ou partent.
    pub fn fond(self, t: Images) -> f64 {
        self.en_cours(t).filter(|(e, ..)| e.decoupe()).map(|(_, p, ..)| (p / 0.35).clamp(0.0, 1.0)).product()
    }

    /// Le texte à montrer, quand un compteur le change.
    pub fn compte(self, t: Images) -> Option<String> {
        let (_, p, _, c) = self.en_cours(t).find(|(e, p, ..)| *e == Effet::Compteur && *p < 1.0)?;
        compter(self.texte?, c.unwrap_or(Courbe::SORTIE).valeur(p).max(0.0))
    }

    /// Où se tient le curseur de la machine à écrire : après combien de lettres.
    pub fn curseur(self, t: Images, lettres: usize) -> Option<usize> {
        if let Some((_, p, ..)) = self.en_cours(t).find(|(e, p, depart, _)| *e == Effet::Curseur && *p < 1.0 && (*p > 0.0 || !depart)) {
            return Some((p * lettres as f64).ceil() as usize);
        }
        let p = self.entree.filter(|p| p.effet == Effet::Curseur && self.texte.is_some())?;
        let depuis = t.checked_sub(self.long(p, false))?;
        let parti = self.duree <= t + 1 && self.sortie.is_some();
        (depuis < CURSEUR_RESTE && depuis / 10 % 2 == 0 && !parti).then_some(lettres)
    }
}

/// Le premier nombre de `texte`, ramené à `part` de sa valeur. Garde ses espaces, sa virgule et ce qui l'entoure.
fn compter(texte: &str, part: f64) -> Option<String> {
    let debut = texte.find(|c: char| c.is_ascii_digit())?;
    let suite: Vec<char> = texte[debut..].chars().collect();
    let chiffre = |i: usize| suite.get(i).is_some_and(char::is_ascii_digit);
    let mut n = 0;
    let mut virgule = None;
    while n < suite.len() {
        match suite[n] {
            c if c.is_ascii_digit() => {}
            '.' | ',' if chiffre(n + 1) => virgule = Some(n),
            // Une espace ne sépare que des groupes de trois chiffres.
            ' ' | '\u{a0}' | '\u{202f}' if (1..=3).all(|i| chiffre(n + i)) && !chiffre(n + 4) => {}
            _ => break,
        }
        n += 1;
    }
    let nombre: String = suite[..n].iter().filter(|c| c.is_ascii_digit()).collect();
    let valeur = (nombre.parse::<u64>().ok().filter(|_| nombre.len() <= 15)? as f64 * part).round() as u64;
    // « 12,5 » a une décimale ; « 1.250 » n'en a pas.
    let decimales = virgule.map_or(0, |v| n - v - 1);
    let decimales = if decimales == 3 { 0 } else { decimales };
    let mut chiffres = format!("{valeur:0>large$}", large = decimales + 1).into_bytes();
    let mut a_l_envers = vec![];
    for c in suite[..n].iter().rev() {
        if chiffres.is_empty() {
            break;
        }
        a_l_envers.push(if c.is_ascii_digit() { chiffres.pop().map_or('0', char::from) } else { *c });
    }
    let compte = a_l_envers.into_iter().rev();
    Some(texte[..debut].chars().chain(compte).chain(suite[n..].iter().copied()).collect())
}

pub(crate) fn verifier([entree, sortie]: [Option<Passage>; 2]) -> Result<(), Refus> {
    let bon = |p: Option<Passage>, min: Images| p.is_none_or(|p| (min..=TEMPS_MAX).contains(&p.duree) && Effet::PASSAGES.contains(&p.effet) && p.courbe.is_none_or(crate::calque::courbe_bonne));
    // Une sortie de durée nulle : l'élément disparaît d'un coup.
    if bon(entree, 1) && bon(sortie, 0) { Ok(()) } else { Err(MAUVAIS_MOMENT) }
}

impl Titre {
    pub fn passages(&self) -> Passages<'_> {
        Passages { entree: self.entree, sortie: self.sortie, duree: self.duree, texte: Some(&self.texte) }
    }

    /// L'effet joué à ce moment, ou celui qui ressemble le plus à son ancienne animation.
    pub fn effet(&self, moment: Moment) -> Option<Effet> {
        let ancienne = match (moment, self.animation) {
            (_, Animation::Aucune) => None,
            (Moment::Sortie, _) | (_, Animation::Apparait) => Some(Effet::Fondu),
            (_, Animation::Glisse) => Some(Effet::Gauche),
            (_, Animation::Rebondit) => Some(Effet::Rebondit),
            (_, Animation::LettreParLettre) => Some(Effet::Lettres),
        };
        match moment {
            Moment::Entree => self.entree.map(|p| p.effet).or(ancienne),
            Moment::Sortie => self.sortie.map_or(ancienne, |p| (p.duree > 0).then_some(p.effet)),
            Moment::Continu => None,
        }
    }

    pub(crate) fn animer(&mut self, moment: Moment, effet: Option<Effet>, duree: Option<Images>) -> Result<(), Refus> {
        if moment == Moment::Continu || effet.is_some_and(|e| !Effet::PASSAGES.contains(&e)) {
            return Err(MAUVAIS_MOMENT);
        }
        // Ce que faisait l'ancienne animation à l'autre bout reste.
        if moment == Moment::Entree {
            if self.animation != Animation::Aucune {
                self.sortie = self.sortie.or(Some(Passage { effet: Effet::Fondu, duree: 9, courbe: None }));
            }
            self.animation = Animation::Aucune;
            self.entree = effet.map(|e| Passage::choisir(e, self.entree, duree, ENTREE, &self.texte));
        } else {
            let rien = (self.animation != Animation::Aucune).then_some(Passage { effet: Effet::Fondu, duree: 0, courbe: None });
            self.sortie = effet.map(|e| Passage::choisir(e, self.sortie, duree, SORTIE, &self.texte)).or(rien);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Format, Projet, StyleTitre};

    #[test]
    fn un_compteur_garde_l_allure_du_nombre() {
        for (texte, part, vu) in [
            ("+ 1 250 €", 0.5, "+ 625 €"),
            ("+ 1 250 €", 0.9, "+ 1 125 €"),
            ("99,5 %", 0.0, "0,0 %"),
            ("99,5 %", 0.5, "49,8 %"),
            ("1.250 km", 0.8, "1.000 km"),
            ("2024 en 3 jours", 0.0, "0 en 3 jours"),
            ("10, 20", 0.5, "5, 20"),
            ("7", 1.0, "7"),
        ] {
            assert_eq!(compter(texte, part).as_deref(), Some(vu), "{texte} {part}");
        }
        assert_eq!(compter("rien", 0.5), None);
        assert_eq!(compter("99999999999999999999", 0.5), None);
    }

    #[test]
    fn la_derniere_image_est_vide_et_l_avant_derniere_ne_saute_pas() {
        for effet in Effet::PASSAGES {
            for duree in [3, 4, 5, 90] {
                let p = Passages { entree: Some(Passage { effet, duree: 18, courbe: None }), sortie: Some(Passage { effet, duree: 12, courbe: None }), duree, texte: Some("Un 20") };
                let absent = |t| (0..5).all(|l| p.mouvement(t).avec(p.morceau(t, (l, 5), (l / 3, 2))).absent());
                assert!(absent(0) && absent(duree - 1), "{effet:?} {duree}");
                assert!((0..duree).any(|t| p.mouvement(t) == Mouvement::POSE && (0..5).all(|l| p.morceau(t, (l, 5), (l / 3, 2)) == Mouvement::POSE)), "{effet:?} {duree} : jamais en place");
                assert_eq!(p.curseur(duree - 1, 5), None);
            }
        }
    }

    #[test]
    fn le_curseur_suit_les_lettres_puis_clignote_et_s_en_va() {
        let p = Passages { entree: Some(Passage { effet: Effet::Curseur, duree: 20, courbe: None }), sortie: None, duree: 150, texte: Some("Bonjour") };
        assert_eq!([0, 10, 20, 31, 41, 90].map(|t| p.curseur(t, 10)), [Some(0), Some(5), Some(10), None, Some(10), None]);
        // La dernière lettre écrite est celle qui est juste avant le curseur.
        for t in 0..20 {
            let ecrites = (0..10).filter(|l| p.morceau(t, (*l, 10), (0, 1)).opacite > 0.0).count();
            assert_eq!(p.curseur(t, 10), Some(ecrites), "{t}");
        }
    }

    #[test]
    fn un_titre_prend_les_effets_de_motion_sans_perdre_l_autre_bout() {
        let mut p = Projet::nouveau(Format::Paysage);
        let id = p.appliquer(Action::AjouterTitre { debut: 0, texte: "Salut".into(), style: StyleTitre::Grand }).unwrap().unwrap();
        let ancien = p.ecrire();
        assert_eq!(p.titres[0].effet(Moment::Entree), Some(Effet::Rebondit));
        let animer = |moment, effet| Action::AnimerCalque { id, moment, effet, duree: None };
        p.appliquer(animer(Moment::Sortie, None)).unwrap();
        assert_eq!((p.titres[0].animation, p.titres[0].effet(Moment::Sortie)), (Animation::Rebondit, None));
        p.appliquer(animer(Moment::Sortie, Some(Effet::Bas))).unwrap();
        p.appliquer(animer(Moment::Entree, Some(Effet::Mots))).unwrap();
        let t = &p.titres[0];
        assert_eq!((t.animation, t.entree.unwrap().duree, t.sortie), (Animation::Aucune, 27, Some(Passage { effet: Effet::Bas, duree: 12, courbe: None })));
        assert!(p.appliquer(animer(Moment::Continu, Some(Effet::Flotte))).is_err());
        assert!(p.appliquer(animer(Moment::Entree, Some(Effet::Flotte))).is_err());
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        // Un titre d'avant n'a pas ces champs : il s'ouvre à l'identique.
        let mut avant: serde_json::Value = serde_json::from_str(&ancien).unwrap();
        for champ in ["entree", "sortie"] {
            assert!(avant["titres"][0].as_object_mut().unwrap().remove(champ).is_some());
        }
        assert_eq!(Projet::lire(&avant.to_string()).unwrap(), Projet::lire(&ancien).unwrap());
    }

    #[test]
    fn changer_d_effet_reprend_une_duree_qui_lui_va() {
        let essai = |de: Effet, vers: Effet, texte: &str| Passage::choisir(vers, Some(Passage { effet: de, duree: 10, courbe: None }), None, 18, texte).duree;
        assert_eq!(essai(Effet::Fondu, Effet::Zoom, "abc"), 10, "la durée réglée reste");
        assert_eq!(essai(Effet::Fondu, Effet::Machine, "abc"), 27);
        assert_eq!(essai(Effet::Fondu, Effet::Machine, &"a".repeat(40)), 52);
        assert_eq!(essai(Effet::Lettres, Effet::Fondu, "abc"), 18);
        assert_eq!(essai(Effet::Lettres, Effet::Machine, "abc"), 10);
        assert_eq!(Passage::choisir(Effet::Compteur, None, Some(5), 18, "20").duree, 5, "une durée demandée l'emporte");
    }
}
