//! Ce qui rend Studio agréable partout : clavier, bulles d'aide.

use crate::etat::Etat;
use crate::theme::Theme;
use rune::{Cx, HelpLook, TextStyle};

/// Réglages de toute la fenêtre, à redire à chaque vue.
pub fn regler(s: &Etat, cx: &mut Cx<Etat>) {
    // Un clic ne garde pas le clavier : Espace lance la lecture au lieu de réappuyer sur le bouton.
    // Tab atteint toujours chaque bouton.
    cx.keyboard_focus_only();
    cx.help_look(bulles(&s.theme));
}

fn bulles(th: &Theme) -> HelpLook {
    HelpLook::system(th.sombre)
        .fill(th.encre)
        .ink(th.panneau)
        .ring(0.0, th.encre)
        .radius(0.0)
        .padding(10.0, 7.0)
        .font(TextStyle::new(14.0, 600.0))
        .keycaps(th.panneau, th.encre, TextStyle::new(13.0, 700.0), false)
        .keycap_shape(20.0, 6.0, 0.0, 4.0, 10.0)
        .shadows([])
        .arrow(0.0)
        .delay(0.5)
        .on_focus(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{App, AppSpec, Env, Key, Runtime};
    use std::sync::Arc;

    fn studio(scene: &str) -> Runtime<Etat> {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        crate::demo::SCENES.iter().find(|x| x.0 == scene).expect("scène connue").1(&mut s);
        let spec = AppSpec { setup: None, poll: None, ..crate::programme() };
        let mut rt = App::new_with(spec, move || s).headless_runtime((1366.0, 768.0), Env::default());
        rt.frame(0.0);
        rt
    }

    fn cliquer(rt: &mut Runtime<Etat>, cle: &str) {
        let (x, y) = rt.find(cle).unwrap_or_else(|| panic!("« {cle} » est introuvable"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.1);
    }

    #[test]
    fn espace_lit_le_film_meme_apres_un_clic_sur_un_bouton() {
        let mut rt = studio("montage");
        assert!(rt.state.aimant);
        cliquer(&mut rt, "outil/aimant");
        assert!(!rt.state.aimant);
        rt.key(Key::Text(" ".into()).into());
        rt.frame(0.1);
        assert!(rt.state.joue && !rt.state.aimant, "Espace lance la lecture, sans réappuyer sur l'aimant");
        rt.key(Key::Text(" ".into()).into());
        rt.frame(0.1);
        assert!(!rt.state.joue);
        // Au clavier, Tab puis Espace appuie toujours sur le bouton atteint.
        rt.key(Key::Tab.into());
        rt.frame(0.1);
        assert!(rt.elements().iter().any(|e| e.focused && e.role == "button"));
        rt.key(Key::Text(" ".into()).into());
        assert!(!rt.state.joue, "Espace a servi au bouton");
    }

    #[test]
    fn un_bouton_sans_texte_a_une_bulle() {
        for scene in ["montage", "motion", "motion-texte", "accueil"] {
            let rt = studio(scene);
            let tous = rt.elements();
            for e in tous.iter().filter(|e| e.role == "button" && e.target[2] > 0.0) {
                let muet = !tous.iter().any(|t| t.path.starts_with(&e.path) && t.text.as_ref().is_some_and(|t| !t.is_empty()));
                assert!(!muet || e.help.is_some(), "{scene} : « {} » n'a ni texte ni bulle", e.label.as_deref().unwrap_or("?"));
            }
        }
    }
}
