//! Les modèles de l'accueil : un film déjà animé, où il ne reste que les textes à changer.

use crate::etat::{Etat, Page};
use crate::scenes::PRETES;
use projet::{Action, Format, Forme, ScenePrete};
use std::sync::LazyLock;

pub struct Modele {
    pub nom: &'static str,
    pub phrase: &'static str,
    pub format: Format,
    pub scenes: Vec<ScenePrete>,
}

pub static MODELES: LazyLock<[Modele; 3]> = LazyLock::new(|| {
    let prises = |noms: &[&str]| noms.iter().filter_map(|n| PRETES.iter().find(|s| s.nom == *n).cloned()).collect();
    [
        Modele { nom: "Intro", phrase: "Votre titre arrive en grand.", format: Format::Paysage, scenes: prises(&["Affiche"]) },
        Modele { nom: "Réel vertical", phrase: "Trois écrans pour le téléphone.", format: Format::Portrait, scenes: prises(&["Soleil", "Liste", "Merci"]) },
        Modele { nom: "Anniversaire", phrase: "Le prénom et l'âge à changer.", format: Format::Paysage, scenes: serde_json::from_str(include_str!("anniversaire.json")).expect("vérifié par un essai") },
    ]
});

/// Les scènes d'un modèle, l'une après l'autre dans le montage.
fn actions(m: &Modele) -> Vec<Action> {
    let mut debut = 0;
    m.scenes.iter().map(|s| {
        let mut a = s.creer(m.format);
        if let Action::CreerScene { debut: ou, .. } = &mut a {
            *ou = Some(debut);
        }
        debut += s.calques.iter().map(|c| c.debut + c.duree).max().unwrap_or(0);
        a
    }).collect()
}

impl Etat {
    /// Un film neuf à partir d'un modèle, ouvert sur le grand texte de sa première scène.
    pub fn partir_du_modele(&mut self, m: &Modele) {
        self.nouveau_film(m.format, Page::Montage);
        // Le film d'avant n'a pas pu être enregistré : on est resté sur l'accueil.
        if self.accueil {
            return;
        }
        self.agir_tous(actions(m));
        let p = self.projet();
        // Celui qu'on veut changer d'abord : le titre, le bonjour, l'âge.
        let premiere = p.calques.first().map(|c| c.scene);
        let grand = p.calques.iter().filter(|c| Some(c.scene) == premiere && c.forme == Forme::Texte).max_by(|a, b| a.taille.base.total_cmp(&b.taille.base));
        let Some((texte, scene, milieu)) = grand.map(|c| (c.id, c.scene, c.debut + c.duree / 2)) else { return };
        self.ouvrir_scene(scene);
        self.choisir(Some(texte));
        self.voir_tout();
        self.aller(milieu);
        self.annoncer("C'est prêt. Changez le texte à droite, puis cliquez sur les autres textes.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn chaque_modele_donne_un_film_ouvert_sur_un_texte() {
        crate::etat::tests::dossier_d_essai();
        for (m, (scenes, texte)) in MODELES.iter().zip([(1, "MON FILM"), (3, "Bonjour"), (1, "10 ans")]) {
            let mut s = Etat::nouveau(Arc::default());
            s.accueil = true;
            s.partir_du_modele(m);
            let p = s.projet();
            assert_eq!((p.format, p.scenes_posees().count(), s.accueil), (m.format, scenes, false), "{}", m.nom);
            let mut bornes: Vec<_> = p.scenes.iter().map(|x| p.bornes(x.id)).collect();
            bornes.sort_unstable();
            assert!(bornes.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0), "{} : les scènes se suivent", m.nom);
            let choisi = p.calques.iter().find(|c| Some(c.id) == s.choix).expect("un calque est choisi");
            assert!(choisi.texte == texte && s.page == Page::Motion, "{}", m.nom);
        }
    }
}
