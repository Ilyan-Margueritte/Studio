//! La transition entre deux clips, dans la timeline et dans les réglages.

use crate::elements::{Volet, reglage_de_la_transition};
use crate::etat::Etat;
use crate::icones as ic;
use crate::theme::{Curseur, Unite, appuyable, mot};
use projet::{Action, Id, Images, Place};
use rune::{El, Shape, col, el, icon};

/// Longueur posée d'un clic : une seconde.
const LONGUEUR: Images = 30;
/// Le plus long réglable à la souris : cinq secondes.
const LONGUEUR_MAX: Images = 150;
const COTE: f32 = 24.0;

impl Etat {
    /// Pose un fondu entre ce clip et celui d'avant, s'il n'y en a pas. Choisit le clip : sa durée est dans ses réglages.
    fn poser_un_fondu(&mut self, id: Id) {
        let p = self.projet();
        if p.place_du_clip(id).is_some_and(|x| x.entree == 0) {
            let duree = LONGUEUR.min(p.enchaine_max(id)).max(1);
            self.agir(Action::Enchainer { id, duree });
        }
        self.choisir(Some(id));
        // De quoi en changer, juste à côté.
        self.voir_les_elements(Volet::Transitions);
    }
}

/// À la jointure d'un clip avec celui d'avant : le fondu, et de quoi le poser. `h` : hauteur de la piste, posée à `y`.
pub fn jointure(s: &Etat, p: &Place, y: f32, h: f32) -> Vec<El> {
    let (th, id) = (&s.theme, p.clip.id);
    let (x, l) = (s.x(p.debut), p.entree as f32 * s.echelle);
    if s.glisse.is_some() || p.debut + p.entree == 0 || x + l < 0.0 || x > s.largeur.get() {
        return vec![];
    }
    let mut v = vec![];
    if p.entree > 0 {
        // Le premier clip s'en va pendant que le second arrive.
        let h = h - 2.0;
        let blanc = crate::vue::rgb([255; 3]);
        let croix = Shape::new().rect([0.0, 0.0, l, h], th.noir.alpha(0.3))
            .stroke([[0.0, h], [l, 0.0]], 2.0, blanc).stroke([[0.0, 0.0], [l, h]], 2.0, blanc);
        v.push(el().absolute(x, y + 1.0).size(l, h).shape(croix));
    }
    // En bas de la piste : les bords des clips restent faciles à attraper au-dessus.
    if (p.clip.duree - p.entree) as f32 * s.echelle >= 60.0 && s.projet().enchaine_max(id) > 0 {
        let aide = if p.entree > 0 { "Régler cette transition" } else { "Transition : passer d'un clip à l'autre en douceur" };
        let e = el().size(COTE, COTE).center().fill(if p.entree > 0 { th.choix } else { th.bouton })
            .child(icon(&ic::ENCHAINE, 16.0).color(if p.entree > 0 { th.sur_choix } else { th.encre }));
        v.push(el().absolute(x + (l - COTE) / 2.0, y + h - COTE - 1.0).size(COTE, COTE)
            .child(appuyable(e, &format!("clip/{id}/enchainer"), aide, true, th, move |s: &mut Etat| s.poser_un_fondu(id)).help(aide)));
    }
    v
}

/// Dans les réglages d'un clip qui en suit un autre.
pub fn reglage(s: &Etat, p: &Place) -> Option<El> {
    let (th, id) = (&s.theme, p.clip.id);
    let max = s.projet().enchaine_max(id).min(LONGUEUR_MAX).max(p.entree);
    if max == 0 {
        return None;
    }
    let duree = p.entree as f32 / 30.0;
    let curseur = Curseur { cle: "reglage/enchaine", nom: "Durée de la transition", valeur: duree, min: 0.0, max: max as f32 / 30.0, unite: Unite::Secondes, repos: Some(0.0) }
        .el(th, s.dedans(), move |s: &mut Etat, v: f32, fini| {
            let r = s.film.reprendre(id, "enchaine", Action::Enchainer { id, duree: ((v * 30.0).round() as Images).min(max) });
            s.apres(r, true);
            if fini {
                s.film.finir();
            }
        });
    let secondes = format!("{duree:.1}").replace('.', ",");
    let dit = if p.entree > 0 {
        format!("Les deux clips se chevauchent : le film dure {secondes} s de moins.")
    } else {
        "Sans transition, ce clip arrive d'un coup.".into()
    };
    Some(col().w_full().gap(4.0).child(reglage_de_la_transition(s, p)).child(curseur).child(mot(dit, 14.0, 500.0, th.attenue).wrap()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::tests::dossier_d_essai;
    use projet::Genre;
    use std::sync::Arc;

    #[test]
    fn un_clic_pose_un_fondu_et_une_annulation_l_enleve() {
        dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        for duree in [100, 200, 13] {
            s.agir(Action::Importer { chemin: "x".into(), genre: Genre::Video, duree, a_du_son: true, bruitage: None, proportion: 0.0, calque: None });
        }
        let ids: Vec<_> = s.projet().clips.iter().map(|c| c.id).collect();
        s.poser_un_fondu(ids[1]);
        assert_eq!((s.projet().duree(), s.choix), (283, Some(ids[1])));
        s.poser_un_fondu(ids[1]);
        assert_eq!(s.projet().duree(), 283, "déjà là : il se règle");
        s.poser_un_fondu(ids[2]);
        assert_eq!(s.projet().duree(), 273, "un clip court a un fondu court");
        s.annuler();
        s.annuler();
        assert_eq!(s.projet().duree(), 313);
    }
}
