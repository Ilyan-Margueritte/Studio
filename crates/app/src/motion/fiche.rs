//! La colonne de droite de la page Motion : la fiche du calque choisi, ou celle de la scène.

use super::apercu::pastille;
use super::calques::courbe;
use super::panneaux::{animations, reglages_calque};
use super::nom_calque;
use crate::etat::{Etat, Fenetre, Page};
use crate::icones as ic;
use crate::theme::{appuyable, bouton, mot};
use crate::timeline::nom_scene;
use projet::{Action, Calque, Forme, Id};
use rune::{El, ScrollSpec, TextEdit, col, row};

/// La moitié de la largeur utile, au départ.
const MOITIE: f32 = 120.0;
const SECONDE: projet::Images = 30;

pub fn fiche(s: &Etat) -> El {
    let th = &s.theme;
    let colonne = col().key("motion/fiche").w(s.cotes.get().1).shrink_by(0.0).min_h(0.0).fill(th.panneau);
    let Some(k) = s.calque_choisi() else {
        return colonne.child(scene(s).w_full().padding(12.0).gap(12.0));
    };
    let anime = k.entree.is_some() || k.sortie.is_some() || k.continu.is_some() || k.moments().next().is_some();
    let onglet = |animation: bool, titre: &'static str| {
        let choisi = s.motion.animation == animation;
        let marque = animation && anime;
        let e = row().grow(1.0).h(38.0).gap(7.0).items_center().justify_center()
            .border_sides([0.0, 0.0, 4.0, 0.0], if choisi { th.choix } else { th.ligne })
            .child(mot(titre, 17.0, 700.0, if choisi { th.encre } else { th.attenue }))
            .children(marque.then(|| pastille(s)));
        let aide = if marque { "Animation, ce calque bouge" } else { titre };
        appuyable(e, &format!("fiche/{titre}"), aide, true, th, move |s: &mut Etat| s.motion.animation = animation).role("tab")
    };
    let tete = col().w_full().shrink_by(0.0).px(12.0).pt(8.0).gap(6.0)
        .child(nom(s, k.id, nom_calque(k)))
        .child(actions(s, k))
        .children((k.forme != Forme::Camera).then(|| row().w_full().child(onglet(false, "Réglages")).child(onglet(true, "Animation"))));
    let tenu = s.motion.cle.is_some();
    let contenu = if k.forme == Forme::Camera {
        // Ses losanges sont son seul mouvement : pas d'effet d'entrée ni de sortie.
        col().children((tenu && s.motion.animation).then(|| courbe(s))).child(super::matiere::camera(s, k).w_full().gap(14.0))
    } else if !s.motion.animation {
        reglages_calque(s, k, col())
    } else if tenu {
        // Le losange qu'on vient de choisir passe devant les effets.
        col().child(courbe(s)).child(animations(s))
    } else {
        // Les losanges se posent dans Motion, où la timeline les montre.
        col().child(animations(s)).children((s.page != Page::Montage).then(|| courbe(s)))
    };
    // Une clé par contenu : chacun garde sa place dans la liste.
    let cle = if !s.motion.animation { "motion/reglages" } else if tenu { "motion/mouvement" } else { "motion/animation" };
    colonne.child(tete).child(
        crate::confort::d_un_coup(col(), cle.into()).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(contenu.w_full().padding(12.0).gap(14.0)),
    )
}

/// Le nom, et de quoi le changer.
fn nom(s: &Etat, id: Id, nom: &str) -> El {
    let th = &s.theme;
    row().w_full().h(38.0).gap(8.0).items_center()
        .child(mot(nom, 19.0, 800.0, th.encre).truncate().grow(1.0).min_w(0.0))
        .child(bouton("fiche/renommer", None, "Renommer").el(th, move |s: &mut Etat| s.demander_nom(id)))
}

/// Tout ce qu'on fait au calque entier, sans défiler.
fn actions(s: &Etat, k: &Calque) -> El {
    let th = &s.theme;
    let id = k.id;
    // Devant et derrière : parmi les calques de la même scène.
    let siens: Vec<_> = s.projet().calques.iter().enumerate().filter(|(_, c)| c.scene == k.scene).map(|(i, c)| (i, c.id)).collect();
    let ici = siens.iter().position(|x| x.1 == id).unwrap_or(0);
    let (devant, derriere) = (siens.get(ici + 1).map(|x| x.0), ici.checked_sub(1).map(|i| siens[i].0));
    let ordre = |cle: &'static str, titre: &'static str, rang: Option<usize>| {
        bouton(cle, None, titre).actif(rang.is_some()).el(th, move |s: &mut Etat| {
            if let Some(rang) = rang {
                s.agir(Action::OrdonnerCalque { id, rang });
            }
        }).px(4.0).w(MOITIE)
    };
    let c = row().w_full().flex_wrap().gap(6.0)
        .child(bouton("calque/dupliquer", Some(&ic::COPIER), "Dupliquer").el(th, |s: &mut Etat| s.dupliquer()).px(4.0).w(MOITIE))
        .child(bouton("calque/supprimer", Some(&ic::CORBEILLE), "Supprimer").el(th, |s: &mut Etat| s.supprimer()).px(4.0).w(MOITIE));
    if k.forme == Forme::Camera {
        // Une seule par scène, et son rang ne change rien.
        return row().w_full().child(bouton("calque/supprimer", Some(&ic::CORBEILLE), "Supprimer").el(th, |s: &mut Etat| s.supprimer()).px(4.0).w(MOITIE));
    }
    if s.page == Page::Montage {
        // Un élément est seul dans sa scène : rien devant ni derrière.
        return c;
    }
    c.child(ordre("calque/devant", "Vers l'avant", devant)).child(ordre("calque/derriere", "Vers l'arrière", derriere))
}

/// Rien n'est choisi : la fiche montre la scène ouverte.
fn scene(s: &Etat) -> El {
    let th = &s.theme;
    let phrase = |t: &'static str| mot(t, 15.0, 500.0, th.attenue).wrap();
    let Some(id) = s.scene else {
        return col().child(mot("Aucune scène", 19.0, 800.0, th.encre))
            .child(phrase("Ajoutez un fond, un texte ou une forme avec les boutons de gauche : une scène se crée toute seule."));
    };
    let p = s.projet();
    let (duree, plein) = (p.bornes(id).1, p.calques.iter().any(|c| c.scene == id));
    let durer = |cle: &'static str, titre: &'static str, aide: &'static str, neuve: projet::Images, actif: bool| {
        bouton(cle, None, titre).aide(aide).actif(actif && plein).el(th, move |s: &mut Etat| _ = s.agir(Action::EtirerScene { id, duree: neuve }))
    };
    let c = col()
        .child(nom(s, id, &nom_scene(s, id)))
        .child(row().w_full().gap(6.0)
            .child(bouton("fiche/scene-dupliquer", Some(&ic::COPIER), "Dupliquer").el(th, |s: &mut Etat| s.dupliquer_scene()).px(4.0).w(MOITIE))
            .child(bouton("fiche/scene-supprimer", Some(&ic::CORBEILLE), "Supprimer").el(th, move |s: &mut Etat| s.demander_supprimer_scene(id)).px(4.0).w(MOITIE)));
    if !plein {
        return c.child(phrase("Cette scène est vide. Ajoutez un fond, un texte ou une forme avec les boutons de gauche."));
    }
    c.child(row().w_full().h(38.0).gap(6.0).items_center()
            .child(mot("Durée", 15.0, 600.0, th.encre).grow(1.0))
            .child(durer("fiche/moins", "− 1 s", "Raccourcir la scène d'une seconde", duree.saturating_sub(SECONDE), duree > SECONDE))
            .child(mot(format!("{:.1} s", duree as f32 / 30.0), 15.0, 700.0, th.encre))
            .child(durer("fiche/plus", "+ 1 s", "Allonger la scène d'une seconde", duree + SECONDE, true)))
        .children(crate::scenes::liens(s, id))
        .child(phrase("Cliquez sur un calque, dans l'image ou dans la liste du bas, pour le régler et l'animer."))
}

impl Etat {
    /// L'effet du calque ou du titre choisi, dans l'onglet ouvert.
    pub fn effet_en_place(&self) -> Option<projet::Effet> {
        if let Some(t) = self.titre_choisi() {
            return t.effet(self.moment_titre());
        }
        match self.motion.moment {
            projet::Moment::Continu => self.calque_choisi()?.continu,
            _ => self.passage().map(|p| p.effet),
        }
    }

    /// Ouvre la petite fenêtre qui change le nom d'un calque ou d'une scène.
    pub fn demander_nom(&mut self, id: Id) {
        let p = self.projet();
        let actuel = match p.calques.iter().find(|c| c.id == id) {
            Some(c) if c.nom.is_empty() && c.forme == Forme::Texte => String::new(),
            Some(c) => nom_calque(c).to_owned(),
            None => p.scenes.iter().find(|x| x.id == id).map(|x| x.nom.clone()).unwrap_or_default(),
        };
        self.jouer(false);
        // Un champ à part : celui du texte du calque reste comme il est.
        self.motion.nom = TextEdit::new(actuel);
        self.motion.nom.focused = true;
        self.ouvrir_fenetre(Fenetre::Nommer(id));
    }

    pub fn nommer(&mut self) {
        let Some(Fenetre::Nommer(id)) = self.fenetre else { return };
        self.agir(Action::Renommer { id, nom: self.motion.nom.text.clone() });
        // Un refus laisse la fenêtre ouverte, et s'y lit.
        self.confort.erreur = self.message.take();
        if self.confort.erreur.is_none() {
            self.fenetre = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::Page;
    use std::sync::Arc;

    #[test]
    fn un_nom_se_change_sans_toucher_au_texte() {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.ouvrir_page(Page::Motion);
        let id = s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Texte, scene: None, media: None }).unwrap();
        s.choisir(Some(id));
        s.demander_nom(id);
        s.motion.nom = TextEdit::new("Titre");
        s.nommer();
        assert!(s.fenetre.is_none() && s.texte.text == "Votre texte");
        assert_eq!(nom_calque(s.calque_choisi().unwrap()), "Titre");
        let scene = s.scene.or(s.projet().scenes.first().map(|x| x.id)).unwrap();
        s.demander_nom(scene);
        s.motion.nom = TextEdit::new("a".repeat(200));
        s.nommer();
        assert!(s.fenetre.is_some() && s.confort.erreur.is_some(), "un nom trop long est refusé");
        s.motion.nom = TextEdit::new("Intro");
        s.nommer();
        assert_eq!(nom_scene(&s, scene), "Intro");
        s.annuler();
        assert_eq!(nom_scene(&s, scene), "Scène 1 : Titre");
    }

    #[test]
    fn un_second_clic_enleve_l_effet() {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.ouvrir_page(Page::Motion);
        let id = s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None });
        s.choisir(id);
        s.motion.moment = projet::Moment::Continu;
        s.basculer_effet(projet::Effet::Flotte);
        assert_eq!(s.effet_en_place(), Some(projet::Effet::Flotte));
        s.basculer_effet(projet::Effet::Pulse);
        assert_eq!(s.effet_en_place(), Some(projet::Effet::Pulse));
        s.basculer_effet(projet::Effet::Pulse);
        assert_eq!(s.effet_en_place(), None);
    }

    #[test]
    fn supprimer_un_bloc_motion_du_montage_le_garde_dans_medias() {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        let calque = s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None });
        let scene = s.projet().scenes[0].id;
        s.ouvrir_page(Page::Montage);
        s.choisir(Some(scene));
        // Le bouton et la touche Suppr passent tous deux par là.
        s.supprimer();
        assert!(s.projet().est_rangee(scene) && s.projet().calques.len() == 1, "rien n'est perdu");
        assert!(s.fenetre.is_none() && s.choix.is_none() && s.confort.annonce.is_some());
        // Un calque seul part tout de suite.
        s.choisir(calque);
        s.supprimer();
        assert!(s.fenetre.is_none() && s.projet().calques.is_empty());
    }

    #[test]
    fn poser_un_effet_ne_deplace_pas_les_tuiles() {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.ouvrir_page(Page::Motion);
        let id = s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None });
        s.choisir(id);
        s.motion.animation = true;
        let mut rt = rune::Runtime::new(s, crate::vue::vue, (1366.0, 697.0), rune::Env::new(true, 1.0));
        for _ in 0..30 {
            rt.frame(1.0 / 30.0);
        }
        let (x, y) = rt.find("effet/Gauche").unwrap();
        // Deux clics au même endroit : le premier pose l'effet, le second l'enlève.
        for attendu in [Some(projet::Effet::Gauche), None] {
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.frame(0.02);
            rt.pointer_up(x, y);
            for _ in 0..30 {
                rt.frame(1.0 / 30.0);
            }
            assert_eq!(rt.state.effet_en_place(), attendu);
            assert_eq!(rt.find("effet/Gauche"), Some((x, y)));
        }
    }
}
