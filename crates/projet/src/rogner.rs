//! Raccourcir ou allonger un calque par un bord : ses losanges gardent leur moment dans le film.

use crate::calque::{CleCouleur, Valeur};
use crate::{Calque, Images, Propriete};
use anim::{Cle, Courbe};

impl Calque {
    /// Donne au calque un nouveau début et une nouvelle durée, sans rien changer à ce qu'on voit
    /// pendant ce qui reste. Un losange coupé laisse sa valeur au bord et n'agit plus en cachette.
    pub fn rogner(&mut self, debut: Images, duree: Images) {
        let decale = f64::from(debut) - f64::from(self.debut);
        let fin = duree.saturating_sub(1);
        self.rogner_couleurs(debut, fin);
        for p in Propriete::TOUTES {
            recaler(self.valeur_mut(p), decale, f64::from(fin), p.limites());
        }
        (self.debut, self.duree) = (debut, duree);
    }

    /// shortcut: entre deux couleurs, un morceau coupé reprend le passage en douceur depuis son
    /// bord ; donner une courbe à chaque couleur si l'écart se voit.
    fn rogner_couleurs(&mut self, debut: Images, fin: Images) {
        let place = |c: &CleCouleur| i64::from(c.t) + i64::from(self.debut) - i64::from(debut);
        let (Some(premiere), Some(derniere)) = (self.couleurs.first(), self.couleurs.last()) else { return };
        let (avant, apres) = (place(premiere) < 0, place(derniere) > i64::from(fin));
        if place(derniere) < 0 || place(premiere) > i64::from(fin) {
            self.couleur = if avant { derniere } else { premiere }.couleur;
            return self.couleurs.clear();
        }
        // Un bord hors de l'ancien calque n'est coupé nulle part.
        let au_bord = |t: Images| CleCouleur { t, couleur: self.teinte((debut + t).saturating_sub(self.debut)) };
        let bords = [avant.then(|| au_bord(0)), apres.then(|| au_bord(fin))];
        let mut neuves: Vec<_> = (self.couleurs.iter())
            .filter_map(|c| Some(CleCouleur { t: Images::try_from(place(c)).ok().filter(|t| *t <= fin)?, ..*c }))
            .collect();
        for bord in bords.into_iter().flatten() {
            if let Err(i) = neuves.binary_search_by_key(&bord.t, |c| c.t) {
                neuves.insert(i, bord);
            }
        }
        self.couleurs = neuves;
    }
}

fn recaler(v: &mut Valeur, decale: f64, fin: f64, limites: std::ops::RangeInclusive<f64>) {
    v.cles.iter_mut().for_each(|c| c.t -= decale);
    let (Some(premiere), Some(derniere)) = (v.cles.first().copied(), v.cles.last().copied()) else { return };
    if derniere.t < 0.0 || premiere.t > fin {
        // Tout est dehors : la valeur ne bouge plus.
        v.base = if derniere.t < 0.0 { derniere.valeur } else { premiere.valeur };
        return v.cles.clear();
    }
    // Le trajet de `a` à `b`, coupé au moment `t` : l'avancée, et la valeur à cet endroit.
    let coupe = |a: Cle, b: Cle, t: f64| {
        let x = (t - a.t) / (b.t - a.t);
        (x, (a.valeur + (b.valeur - a.valeur) * a.courbe.valeur(x)).clamp(*limites.start(), *limites.end()))
    };
    let i = v.cles.partition_point(|c| c.t < 0.0);
    if i > 0 {
        let (a, b) = (v.cles[i - 1], v.cles[i]);
        v.cles.drain(..i);
        if b.t > 0.0 {
            let (x, valeur) = coupe(a, b, 0.0);
            v.cles.insert(0, Cle { t: 0.0, valeur, courbe: a.courbe.morceau(x, 1.0) });
        }
    }
    let i = v.cles.partition_point(|c| c.t <= fin);
    if i < v.cles.len() {
        // La première clé est avant la fin : `i` vaut au moins 1.
        let (a, b) = (v.cles[i - 1], v.cles[i]);
        v.cles.truncate(i);
        if a.t < fin {
            let (x, valeur) = coupe(a, b, fin);
            v.cles[i - 1].courbe = a.courbe.morceau(0.0, x);
            v.cles.push(Cle { t: fin, valeur, courbe: Courbe::DOUCE });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Format, Forme, Projet};

    fn calque() -> (Projet, Calque) {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::AjouterCalque { debut: 100, forme: Forme::Rond, scene: None, media: None }).unwrap();
        let mut c = p.calques[0].clone();
        for (t, v) in [(10, 0.0), (50, 1.0), (90, 0.3)] {
            c.poser_cle(Propriete::X, t, v);
        }
        c.x.cles[0].courbe = Courbe::REBOND;
        c.x.cles[1].courbe = Courbe::SORTIE;
        c.poser_couleur(20, [0, 0, 0]);
        c.poser_couleur(60, [200, 100, 50]);
        (p, c)
    }

    #[test]
    fn ce_qui_reste_bouge_comme_avant() {
        let (mut p, c) = calque();
        for (debut, fin) in [(100, 250), (105, 250), (110, 250), (117, 250), (130, 175), (150, 160), (171, 250), (195, 250), (60, 250), (60, 140), (120, 123)] {
            let mut n = c.clone();
            n.rogner(debut, fin - debut);
            assert_eq!((n.debut, n.duree), (debut, fin - debut));
            for t in debut.max(100)..fin.min(250) {
                let (avant, apres) = (c.x.a(t - 100), n.x.a(t - debut));
                assert!((avant - apres).abs() < 0.01, "{debut} {fin} {t} : {avant} {apres}");
            }
            assert!(n.moments().all(|t| t < n.duree), "{debut} {fin}");
            for t in [debut.max(100), fin - 1] {
                assert_eq!(c.teinte(t - 100), n.teinte(t - debut), "{debut} {fin} {t}");
            }
            p.appliquer(Action::ModifierCalque { calque: n }).unwrap();
        }
    }

    #[test]
    fn un_calque_rogne_puis_rendu_garde_ses_losanges_restants() {
        let (_, c) = calque();
        let mut n = c.clone();
        n.rogner(120, 130);
        n.rogner(100, 150);
        assert_eq!(n.x.cles.iter().map(|k| k.t).collect::<Vec<_>>(), [20.0, 50.0, 90.0]);
        assert_eq!(n.couleurs.iter().map(|k| k.t).collect::<Vec<_>>(), [20, 60]);
        // Coupé avant tous ses losanges : la valeur devient fixe.
        n.rogner(100, 10);
        assert!(n.x.cles.is_empty() && n.couleurs.is_empty() && n.couleur == [0, 0, 0]);
    }

    #[test]
    fn raccourcir_une_scene_coupe_aussi_les_losanges() {
        let (mut p, c) = calque();
        let scene = c.scene;
        p.appliquer(Action::ModifierCalque { calque: c.clone() }).unwrap();
        p.appliquer(Action::EtirerScene { id: scene, duree: 30 }).unwrap();
        let n = &p.calques[0];
        assert!(n.duree == 30 && n.moments().all(|t| t < 30));
        assert!((n.x.a(25) - c.x.a(25)).abs() < 0.01);
    }
}
