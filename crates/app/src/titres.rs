//! Les animations d'un titre du montage : les mêmes que celles de la page Motion.

use crate::etat::Etat;
use crate::icones as ic;
use crate::motion::{onglets, tuile_effet};
use crate::theme::{Curseur, Unite, bouton};
use projet::{Action, Effet, Moment, Titre};
use rune::{El, col, row, spacer};

/// Tuiles montrées avant « Toutes les animations » : trois rangées.
const PREMIERES: usize = 9;

impl Etat {
    /// Un titre n'a pas d'effet continu : l'onglet ouvert sur la page Motion ne compte pas.
    pub fn moment_titre(&self) -> Moment {
        if self.motion.moment == Moment::Sortie { Moment::Sortie } else { Moment::Entree }
    }

    fn animer_titre(&mut self, effet: Option<Effet>) {
        let moment = self.moment_titre();
        let Some(id) = self.titre_choisi().map(|t| t.id) else { return };
        self.agir(Action::AnimerCalque { id, moment, effet, duree: None });
        if effet.is_some() {
            self.montrer_titre();
        }
    }

    /// Joue l'arrivée ou le départ du titre choisi, le temps de voir son animation.
    pub fn montrer_titre(&mut self) {
        let Some(t) = self.titre_choisi() else { return };
        let (debut, fin) = (t.debut, t.debut + t.duree);
        let depuis = match self.moment_titre() {
            Moment::Sortie => fin.saturating_sub(t.sortie.map_or(9, |p| p.duree).min(t.duree / 2) + 15).max(debut),
            _ => debut,
        };
        self.revoir(depuis, (fin - 1 - depuis).min(crate::vue::REVOIR), self.position);
    }
}

pub fn animations(s: &Etat, t: &Titre) -> El {
    let th = &s.theme;
    let (id, moment, actuel) = (t.id, s.moment_titre(), t.effet(s.moment_titre()));
    let nombre = t.texte.contains(|c: char| c.is_ascii_digit());
    let effets = moment.effets().iter().copied().enumerate()
        .filter(|(i, e)| actuel == Some(*e) || (s.motion.tous || *i < PREMIERES) && (nombre || *e != Effet::Compteur));
    let tuiles = row().w_full().flex_wrap().gap(6.0)
        .children(effets.map(|(_, e)| tuile_effet(s, e, moment, actuel == Some(e), |s, e| {
            // Un second clic l'enlève, comme sur la page Motion.
            let neuf = (s.effet_en_place() != Some(e)).then_some(e);
            s.animer_titre(neuf);
        })));
    let boutons = row().w_full().gap(6.0)
        .child(bouton("titre/sans", None, "Aucune").fort_si(actuel.is_none()).el(th, |s: &mut Etat| s.animer_titre(None)))
        .child(spacer())
        .child(bouton("titre/revoir", Some(&ic::LIRE), "Revoir").aide("Revoir l'animation").el(th, |s: &mut Etat| s.montrer_titre()));
    let toutes = if s.motion.tous { ("Moins d'animations", &ic::HAUT) } else { ("Toutes les animations", &ic::BAS) };
    let mut c = col().w_full().gap(10.0).child(onglets(s, moment, &[(Moment::Entree, "Entrée", t.effet(Moment::Entree).is_some()), (Moment::Sortie, "Sortie", t.effet(Moment::Sortie).is_some())])).child(boutons);
    // La durée passe après les tuiles : poser un effet ne les déplace pas.
    c = c.child(tuiles).child(bouton("titre/toutes", Some(toutes.1), toutes.0).el(th, |s: &mut Etat| s.motion.tous = !s.motion.tous));
    let passage = if moment == Moment::Sortie { t.sortie } else { t.entree };
    if let Some(p) = passage.filter(|p| p.duree > 0) {
        // Au-delà de la moitié du titre, une durée ne change plus rien.
        let max = ((t.duree / 2) as f32 / 30.0).clamp(0.2, 3.0);
        c = c.child(Curseur { cle: "titre/duree", nom: "Durée", valeur: (p.duree as f32 / 30.0).min(max), min: 0.1, max, unite: Unite::Secondes, repos: None }
            .el(th, s.dedans(), move |s: &mut Etat, v: f32, fini| {
                let duree = Some((v * 30.0).round() as u32);
                s.regler(id, "durée de l'effet", Action::AnimerCalque { id, moment, effet: Some(p.effet), duree }, fini);
                if fini {
                    s.montrer_titre();
                }
            }));
    }
    c
}
