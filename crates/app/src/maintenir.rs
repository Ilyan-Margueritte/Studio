//! Le bouton « Maintenir pour supprimer » : trois secondes d'appui, à la souris ou au clavier.
//! Relâcher annule. Un clic court ne supprime rien.

use crate::etat::{Etat, Fenetre};
use crate::icones as ic;
use crate::theme::{appuyable, bouton, mot};
use rune::{Anim, Color, El, Key, KeyEvent, Live, LiveText, Spring, Tx, el, icon, row};
use std::time::Duration;

pub const DUREE: f64 = 3.0;
const LARGE: f32 = 260.0;
const REPOS: &str = "Maintenir pour supprimer";

pub struct Maintien {
    tenu: bool,
    /// Heure du premier battement de l'appui.
    depuis: Option<f64>,
    /// Part remplie du bouton, de 0 à 1.
    part: Live<f32>,
    texte: LiveText,
    /// La touche qui vient de supprimer est encore enfoncée : ses répétitions ne font plus rien.
    avale: bool,
}

impl Default for Maintien {
    fn default() -> Self {
        Self { tenu: false, depuis: None, part: Live::new(0.0), texte: LiveText::new(REPOS), avale: false }
    }
}

impl Maintien {
    fn tenir(&mut self, tenu: bool) {
        (self.tenu, self.depuis) = (tenu, None);
        if !tenu {
            self.part.snap(0.0);
            self.texte.set_instant(REPOS);
        }
    }

    /// `part` : ce qui est déjà rempli, de 0 à 1.
    pub fn montrer(&self, part: f32) {
        self.part.snap(part);
        // Le compte à rebours dit la même chose à qui a coupé les animations.
        self.texte.set_instant(format!("Encore {:.0} s…", ((1.0 - f64::from(part)) * DUREE).ceil()));
    }
}

/// À chaque image de la fenêtre. Rend vrai quand l'appui a assez duré : c'est fait.
pub fn battre(s: &mut Etat, t: f64, tx: &mut Tx) -> bool {
    let m = &mut s.maintien;
    if !m.tenu {
        return false;
    }
    let passe = t - *m.depuis.get_or_insert(t);
    if passe < DUREE && matches!(s.fenetre, Some(Fenetre::Jeter(_) | Fenetre::JeterScene(_) | Fenetre::JeterGroupe(_))) {
        m.montrer((passe / DUREE) as f32);
        tx.wake_after(Duration::from_millis(33));
        return false;
    }
    m.tenir(false);
    match s.fenetre.take() {
        Some(Fenetre::Jeter(nom)) => s.jeter(&nom),
        Some(Fenetre::JeterScene(id)) => s.supprimer_scene(id),
        Some(Fenetre::JeterGroupe(ids)) => s.supprimer_tous(ids),
        // Fermée en route, avec Échap par exemple.
        autre => s.fenetre = autre,
    }
    s.maintien.avale = true;
    true
}

/// À appeler avant toute autre touche.
pub fn avaler(s: &mut Etat, e: &KeyEvent, tx: &mut Tx) -> bool {
    s.maintien.avale &= tx.key_repeat();
    s.maintien.avale && est_appui(e)
}

fn est_appui(e: &KeyEvent) -> bool {
    e.key == Key::Enter || matches!(&e.key, Key::Text(t) if t == " ")
}

/// « Maintenir pour supprimer », et « Garder » qui a le focus à l'ouverture.
pub fn boutons(s: &Etat) -> El {
    let th = &s.theme;
    let plein = el().absolute(0.0, 0.0).size(LARGE, 44.0).fill(Color::srgb(0xffffff).alpha(0.5)).origin(0.0, 0.5)
        .live_w_frac(s.maintien.part.smooth_with(Anim::INSTANT).rest_with(Spring::new(0.2, 0.0)));
    let b = row().size(LARGE, 44.0).px(14.0).gap(10.0).items_center().fill(th.exporter).clip_soft(0.0)
        .child(plein)
        .child(icon(&ic::CORBEILLE, 18.0).color(th.noir))
        .child(mot(REPOS, 15.0, 700.0, th.noir).live_text(&s.maintien.texte));
    let b = appuyable(b, "maintenir", "Maintenir trois secondes pour supprimer", true, th, |_: &mut Etat| {})
        .on_pressing_change(|s: &mut Etat, tenu, _| s.maintien.tenir(tenu))
        .on_key(|s: &mut Etat, e, tx| {
            if est_appui(e) && !tx.key_repeat() {
                s.maintien.tenir(true);
            }
            est_appui(e)
        })
        .on_key_up(|s: &mut Etat, e, _| {
            if est_appui(e) {
                s.maintien.tenir(false);
            }
            est_appui(e)
        })
        .on_focus_lost(|s: &mut Etat, _| s.maintien.tenir(false));
    row().gap(8.0).items_center().child(b)
        .child(bouton("jeter/non", None, "Garder").el(th, |s: &mut Etat| s.fenetre = None).h(44.0).autofocus())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::Page;
    use projet::{Action, Forme};
    use rune::{Env, Runtime};
    use std::sync::Arc;

    fn ouvrir() -> Runtime<Etat> {
        crate::etat::tests::dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None });
        s.ouvrir_page(Page::Motion);
        let mut rt = Runtime::new(s, crate::vue::vue, (1366.0, 768.0), Env::new(true, 1.0));
        rt.window_focus(true);
        rt.frame(0.02);
        demander(&mut rt);
        rt
    }

    fn demander(rt: &mut Runtime<Etat>) {
        rt.update(|s, _| s.demander_supprimer_scene(s.scene.unwrap()));
        for _ in 0..30 {
            rt.frame(1.0 / 30.0);
        }
    }

    /// Fait passer le temps. Rend le nombre de scènes qui restent.
    fn passer(rt: &mut Runtime<Etat>, de: f64, a: f64) -> usize {
        for i in 0..=10 {
            let t = de + (a - de) * f64::from(i) / 10.0;
            // Pas `s.battre` : il enregistrerait « Film 1 » dans le dossier que les autres essais partagent.
            rt.update(|s, tx| _ = battre(s, t, tx));
            rt.frame(0.02);
        }
        rt.state.projet().scenes.len()
    }

    #[test]
    fn seul_un_appui_de_trois_secondes_supprime_la_scene() {
        let mut rt = ouvrir();
        let (x, y) = rt.find("maintenir").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.02);
        assert_eq!(passer(&mut rt, 10.0, 12.8), 1);
        rt.pointer_up(x, y);
        rt.frame(0.02);
        assert_eq!(passer(&mut rt, 12.9, 20.0), 1, "relâché trop tôt");
        assert!(rt.state.fenetre.is_some());
        rt.pointer_down(x, y);
        rt.frame(0.02);
        assert_eq!(passer(&mut rt, 20.0, 23.1), 0);
        assert!(rt.state.fenetre.is_none());
        rt.pointer_up(x, y);
        rt.update(|s, _| s.annuler());
        assert_eq!(rt.state.projet().scenes.len(), 1, "elle revient");
    }

    #[test]
    fn un_groupe_qui_contient_une_scene_demande_le_meme_appui() {
        let mut rt = ouvrir();
        rt.update(|s, _| {
            s.fenetre = None;
            s.ouvrir_page(Page::Montage);
            let titre = s.agir(Action::AjouterTitre { debut: 0, texte: "a".into(), style: projet::StyleTitre::Simple }).unwrap();
            // La scène n'est pas en tête du groupe.
            s.prendre(s.projet().scenes[0].id, false);
            s.prendre(titre, true);
            s.supprimer();
        });
        for _ in 0..30 {
            rt.frame(1.0 / 30.0);
        }
        let (x, y) = rt.find("maintenir").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.02);
        assert_eq!((passer(&mut rt, 10.0, 12.8), rt.state.projet().titres.len()), (1, 1));
        assert_eq!((passer(&mut rt, 12.8, 13.1), rt.state.projet().titres.len()), (0, 0));
        rt.pointer_up(x, y);
        rt.update(|s, _| s.annuler());
        assert_eq!((rt.state.projet().scenes.len(), rt.state.projet().titres.len()), (1, 1), "un seul Annuler remet tout");
    }

    #[test]
    fn la_touche_tenue_supprime_une_fois_et_ne_fait_rien_d_autre() {
        let touche = |key| KeyEvent { key, mods: Default::default() };
        let mut rt = ouvrir();
        // « Garder » a le focus : Espace ferme sans rien supprimer.
        rt.update(|_, tx| assert_eq!(tx.focused(), Some("jeter/non")));
        rt.key(touche(Key::Text(" ".into())));
        rt.key_up(touche(Key::Text(" ".into())));
        rt.frame(0.02);
        assert!(rt.state.fenetre.is_none() && rt.state.projet().scenes.len() == 1);
        demander(&mut rt);
        rt.update(|_, tx| tx.focus("maintenir", true));
        rt.frame(0.02);
        rt.key(touche(Key::Text(" ".into())));
        rt.frame(0.02);
        rt.repeat_key(touche(Key::Text(" ".into())));
        assert_eq!(passer(&mut rt, 10.0, 12.0), 1);
        rt.key_up(touche(Key::Text(" ".into())));
        rt.frame(0.02);
        assert_eq!(passer(&mut rt, 12.0, 20.0), 1, "relâchée trop tôt");
        rt.key(touche(Key::Text(" ".into())));
        rt.frame(0.02);
        // Une autre fenêtre du PC passe devant : la touche relâchée là-bas ne se voit pas.
        rt.window_focus(false);
        rt.window_focus(true);
        assert_eq!(passer(&mut rt, 20.0, 28.0), 1, "abandonnée");
        rt.key_up(touche(Key::Text(" ".into())));
        rt.key(touche(Key::Text(" ".into())));
        rt.frame(0.02);
        assert_eq!(passer(&mut rt, 30.0, 33.1), 0);
    }
}
