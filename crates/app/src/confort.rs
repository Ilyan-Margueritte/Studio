//! Ce qui rend Studio agréable partout : clavier, bulles d'aide, messages, petits mouvements.

use crate::dossier::Gouts;
use crate::etat::{Etat, Fenetre};
use crate::theme::{Theme, bouton, mot};
use partage::versions::Version;
use projet::Format;
use rune::tok::motion::{SETTLE, SNAP};
use rune::{Cx, El, HelpLook, Spring, TextEdit, TextStyle, Transition, Tx, el, row};
use std::cell::Cell;
use std::time::Duration;

/// Les deux seuls ressorts de l'interface. Ce qui suit un clic : un choix qui glisse.
pub const VIF: Spring = SNAP;
/// Ce qui arrive ou s'en va : fenêtre, message, tuile.
pub const POSE: Spring = SETTLE;
/// Secondes qu'une bonne nouvelle reste à l'écran.
const LIRE: f64 = 6.0;

#[derive(Default)]
pub struct Confort {
    /// Bonne nouvelle, et le moment où elle s'en va toute seule.
    pub annonce: Option<(String, Option<f64>)>,
    /// Problème montré dans la fenêtre ouverte.
    pub erreur: Option<String>,
    /// Nom donné à la version à garder.
    pub texte: TextEdit,
    pub versions: Vec<Version>,
    /// Octets que prennent les copies légères, une fois comptés.
    pub place: Option<u64>,
    /// Thème du PC, connu quand la vue se dessine.
    pub pc_sombre: Cell<Option<bool>>,
    /// Les goûts viennent du disque : leurs changements y retournent.
    gouts_lus: bool,
}

impl Etat {
    pub fn ouvrir_fenetre(&mut self, f: Fenetre) {
        (self.confort.erreur, self.fenetre) = (None, Some(f));
    }

    pub fn fermer_fenetre(&mut self) {
        (self.confort.erreur, self.fenetre) = (None, None);
    }

    /// Dit que tout va bien. Le message part tout seul ; `dire` sert aux problèmes, qui restent.
    pub fn annoncer(&mut self, m: impl Into<String>) {
        self.message = None;
        self.confort.annonce = Some((m.into(), None));
    }

    pub fn reprendre_les_gouts(&mut self) {
        self.gouts = Gouts::lire();
        self.ouvrir_les_plugins(self.sans_plugins);
        (self.aimant, self.leger) = (self.gouts.aimant, self.gouts.leger);
        self.format_neuf = if self.gouts.vertical { Format::Portrait } else { Format::Paysage };
        self.confort.gouts_lus = true;
    }

    pub fn choisir_theme(&mut self, sombre: bool, comme_le_pc: bool) {
        (self.gouts.sombre, self.gouts.comme_le_pc) = (sombre, comme_le_pc);
        // Clair et sombre sont ceux de Studio : ils remplacent les couleurs d'un plugin.
        self.prendre_le_theme(None);
        self.gouts.garder();
    }

    pub fn battre_confort(&mut self, t: f64, tx: &mut Tx) -> bool {
        let mut change = false;
        if let Some((_, fin)) = &mut self.confort.annonce {
            let fin = *fin.get_or_insert(t + LIRE);
            if t >= fin {
                self.confort.annonce = None;
                tx.animated();
                change = true;
            } else {
                tx.wake_after(Duration::from_secs_f64(fin - t));
            }
        }
        if let Some(pc) = self.confort.pc_sombre.get().filter(|pc| self.gouts.comme_le_pc && *pc != self.gouts.sombre) {
            self.gouts.sombre = pc;
            self.gouts.garder();
            self.remettre_le_theme();
            change = true;
        }
        if self.confort.gouts_lus {
            let ici = (self.aimant, self.leger, self.format_neuf == Format::Portrait);
            let g = &mut self.gouts;
            if ici != (g.aimant, g.leger, g.vertical) {
                (g.aimant, g.leger, g.vertical) = ici;
                g.garder();
            }
        }
        change
    }
}

/// Le message du moment, à poser par-dessus la page : il ne pousse rien.
pub fn avis(s: &Etat) -> Option<El> {
    let th = &s.theme;
    let (texte, probleme) = match (&s.message, &s.confort.annonce) {
        (Some(m), _) => (m, true),
        (None, Some((m, _))) => (m, false),
        (None, None) => return None,
    };
    Some(row().key("message").items_stretch().fill(th.encre).role(if probleme { "alert" } else { "status" })
        .child(el().w(6.0).shrink_by(0.0).fill(if probleme { th.exporter } else { th.son }))
        .child(row().grow(1.0).min_w(0.0).pl(14.0).pr(8.0).py(8.0).gap(12.0).items_center()
            .child(mot(texte.as_str(), 15.0, 600.0, th.panneau).wrap().grow(1.0).min_w(0.0))
            .child(bouton("message/fermer", None, "D'accord").el(th, |s: &mut Etat| (s.message, s.confort.annonce) = (None, None))))
        .transition(arrivee(-12.0)).motion(POSE))
}

/// Arrive d'un peu plus loin en apparaissant, repart de même.
pub fn arrivee(y: f32) -> Transition {
    Transition::offset(0.0, y).combined(Transition::opacity())
}

/// Ce qui se déplie sous un bouton descend en apparaissant. Refermé, il part d'un coup : ce qui
/// remonte ne passe pas à travers.
pub fn deplie(th: &Theme, e: El, cle: &str) -> El {
    // Mouvements réduits : Rune garderait le délai, on n'anime donc rien du tout.
    if th.calme.get() {
        return d_un_coup(e, cle.to_owned());
    }
    // Ce qui était dessous lui laisse d'abord la place : sinon les deux se liraient l'un sur l'autre.
    e.key(cle.to_owned()).transition(Transition::asymmetric(arrivee(-8.0), Transition::none())).motion(POSE).enter_delay(0.12)
}

/// Une partie de la fenêtre qui en remplace une autre d'un coup : sans cela, les deux se
/// mélangent le temps d'un fondu.
pub fn d_un_coup(e: El, cle: String) -> El {
    e.key(cle).transition(Transition::none())
}

/// Une ligne de problème dans une fenêtre.
pub fn erreur(s: &Etat) -> Option<El> {
    let th = &s.theme;
    s.confort.erreur.as_ref().map(|m| {
        row().w_full().px(12.0).py(8.0).fill(th.exporter).role("alert").child(mot(m.as_str(), 15.0, 600.0, th.noir).wrap())
    })
}

/// Réglages de toute la fenêtre, à redire à chaque vue.
pub fn regler(s: &Etat, cx: &mut Cx<Etat>) {
    // Un clic ne garde pas le clavier : Espace lance la lecture au lieu de réappuyer sur le bouton.
    // Tab atteint toujours chaque bouton.
    cx.keyboard_focus_only();
    cx.help_look(bulles(&s.theme));
    let calme = cx.system_reduced_motion() || s.gouts.calme;
    cx.reduced_motion(calme);
    s.theme.calme.set(calme);
    let pc = Some(cx.system_dark());
    if s.confort.pc_sombre.replace(pc) != pc && s.gouts.comme_le_pc {
        // `battre` changera le thème.
        (s.reveil)();
    }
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
        for scene in ["montage", "motion", "motion-texte", "accueil", "parametres", "versions", "plugins-installes", "plugins-onglet", "ia-proposition", "ia-assistants", "montage-zoom", "motion-zoom", "bruitages", "sons-en-ligne"] {
            let rt = studio(scene);
            let tous = rt.elements();
            // Un losange est une marque à tirer, et son nom est écrit au début de sa ligne. La croix vient de la bibliothèque.
            for e in tous.iter().filter(|e| e.role == "button" && !e.key.as_ref().is_some_and(|c| c.starts_with("losange/") || c == "close")) {
                let muet = !tous.iter().any(|t| t.path.starts_with(&e.path) && t.text.as_ref().is_some_and(|t| !t.is_empty()));
                assert!(!muet || e.help.is_some(), "{scene} : « {} » n'a ni texte ni bulle", e.label.as_deref().unwrap_or("?"));
            }
        }
    }
}
