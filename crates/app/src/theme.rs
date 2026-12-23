//! Couleurs, textes et boutons décrits dans DESIGN.md.

use rune::{Color, Cursor, El, Icon, IntoPressHandler, TextStyle, col, el, icon, row, text};
use rune_kit::{ControlSize, DialogMetrics, Kit, PaletteSeed, Radius, headless};

pub struct Theme {
    pub sombre: bool,
    pub fond: Color,
    pub panneau: Color,
    pub champ: Color,
    pub encre: Color,
    pub attenue: Color,
    pub bouton: Color,
    pub timeline: Color,
    pub piste: Color,
    pub ligne: Color,
    pub choix: Color,
    pub sur_choix: Color,
    pub titre: Color,
    pub sur_titre: Color,
    /// Cadre du clip choisi.
    pub cadre: Color,
    pub tete: Color,
    pub sur_tete: Color,
    pub ecran: Color,
    pub son: Color,
    pub musique: Color,
    pub motion: Color,
    pub exporter: Color,
    pub noir: Color,
    pub focus: Color,
    pub kit: Kit,
    /// Les mouvements sont réduits : dit à chaque vue.
    pub calme: std::cell::Cell<bool>,
}

impl Theme {
    /// Les couleurs d'un plugin. Celles des pistes et du focus restent : elles ont un sens.
    pub fn du_plugin(t: &plugins::ThemePlugin) -> Self {
        let c = crate::vue::rgb;
        let (panneau, encre, choix) = (c(t.panneau), c(t.encre), c(t.choix));
        Self {
            fond: c(t.fond),
            panneau,
            champ: c(t.champ),
            bouton: c(t.bouton),
            timeline: panneau,
            piste: c(t.piste),
            ligne: c(t.ligne),
            encre,
            attenue: c(t.attenue),
            choix,
            sur_choix: c(t.sur_choix),
            kit: kit(panneau, encre, choix),
            ..Self::nouveau(t.sombre)
        }
    }

    pub fn nouveau(sombre: bool) -> Self {
        let c = Color::srgb;
        let v = |s: u32, l: u32| c(if sombre { s } else { l });
        let (champ, encre, choix) = (v(0x2c2f37, 0xffffff), v(0xf3f4f6, 0x17181c), v(0xf9c80e, 0x17181c));
        let kit = kit(v(0x1f2127, 0xdfe4ea), encre, choix);
        Self {
            sombre,
            fond: v(0x0d0e11, 0xaeb6c1),
            panneau: v(0x1f2127, 0xdfe4ea),
            champ,
            encre,
            attenue: v(0xa9afbb, 0x464d59),
            bouton: v(0x33363f, 0xffffff),
            timeline: v(0x1f2127, 0xdfe4ea),
            piste: v(0x282b32, 0xf4f6f9),
            ligne: v(0x3b3f49, 0xcbd2db),
            choix,
            sur_choix: v(0x17181c, 0xffffff),
            titre: v(0x4b7bff, 0x1e50d8),
            sur_titre: v(0x17181c, 0xffffff),
            cadre: v(0xffffff, 0x17181c),
            tete: v(0xffffff, 0xe0102f),
            sur_tete: v(0x17181c, 0xffffff),
            ecran: v(0x121317, 0xbcc4cf),
            son: c(0x18a877),
            musique: c(0xf9c80e),
            motion: c(0xf49ac1),
            exporter: c(0xf2542d),
            noir: c(0x17181c),
            focus: v(0x1e8bff, 0x1e50d8),
            kit,
            calme: Default::default(),
        }
    }
}

fn kit(bg: Color, fg: Color, accent: Color) -> Kit {
    let mut kit = Kit::from_palette(PaletteSeed { bg, fg, accent });
    kit.radius = Radius::square();
    kit.elevation.overlay.clear();
    // La croix des fenêtres : assez grande pour être touchée du premier coup.
    kit.metrics.dialog = Some(DialogMetrics {
        close_button_size: Some(ControlSize::ExtraLarge),
        title: Some(TextStyle::new(19.0, 800.0)),
        padding: 20.0,
        ..DialogMetrics::kit(&kit)
    });
    for s in [&mut kit.ty.ui, &mut kit.ty.ui_medium, &mut kit.ty.ui_compact, &mut kit.ty.body] {
        (s.size, s.weight, s.line_height) = (15.0, 600.0, 0.0);
    }
    kit
}

pub fn mot(s: impl Into<String>, taille: f32, graisse: f32, couleur: Color) -> El {
    let style = TextStyle { features: "'tnum' 1", ..TextStyle::new(taille, graisse) };
    text(s.into()).font(style).color(couleur)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Allure {
    Normal,
    /// Action principale, ou élément choisi.
    Fort,
    Exporter,
}

/// Bouton à plat : icône et texte. `nom` vide laisse l'icône seule ; `aide` est alors lue à sa place.
pub struct Bouton<'a> {
    pub cle: &'a str,
    pub icone: Option<&'static Icon>,
    pub nom: &'a str,
    pub aide: &'a str,
    /// Raccourci clavier montré dans la bulle d'aide.
    pub touches: &'a [&'static str],
    pub allure: Allure,
    pub actif: bool,
}

pub fn bouton<'a>(cle: &'a str, icone: Option<&'static Icon>, nom: &'a str) -> Bouton<'a> {
    Bouton { cle, icone, nom, aide: nom, touches: &[], allure: Allure::Normal, actif: true }
}

impl<'a> Bouton<'a> {
    pub fn aide(self, aide: &'static str) -> Self {
        Self { aide, ..self }
    }
    pub fn touches(self, touches: &'a [&'static str]) -> Self {
        Self { touches, ..self }
    }
    pub fn allure(self, allure: Allure) -> Self {
        Self { allure, ..self }
    }
    pub fn fort_si(self, oui: bool) -> Self {
        if oui { self.allure(Allure::Fort) } else { self }
    }
    pub fn actif(self, actif: bool) -> Self {
        Self { actif, ..self }
    }

    pub fn el<M>(self, th: &Theme, action: impl IntoPressHandler<M>) -> El {
        let (fond, encre) = match self.allure {
            Allure::Normal => (th.bouton, th.encre),
            Allure::Fort => (th.choix, th.sur_choix),
            Allure::Exporter => (th.exporter, th.noir),
        };
        let mut b = row().h(38.0).px(12.0).gap(8.0).items_center().justify_center().fill(fond);
        if let Some(i) = self.icone {
            b = b.child(icon(i, 18.0).color(encre));
        }
        if !self.nom.is_empty() {
            b = b.child(mot(self.nom, 15.0, 600.0, encre));
        }
        let b = appuyable(b, self.cle, self.aide, self.actif, th, action);
        // Un texte qui dit déjà tout n'a pas besoin d'une bulle.
        if self.nom.is_empty() || self.aide != self.nom || !self.touches.is_empty() {
            b.help(self.aide).help_keys(self.touches.iter().copied())
        } else {
            b
        }
    }
}

/// Rend n'importe quel élément appuyable, à la souris comme au clavier.
pub fn appuyable<M>(e: El, cle: &str, aide: &str, actif: bool, th: &Theme, action: impl IntoPressHandler<M>) -> El {
    let e = e.key(cle.to_owned()).role("button").label(aide);
    if !actif {
        return e.disabled(true).opacity(0.45);
    }
    // Le survol s'allume et s'éteint en douceur, seulement pendant que la souris passe.
    let e = if th.calme.get() { e } else { e.hover_motion(crate::confort::VIF, crate::confort::VIF) };
    e.focusable(true)
        .cursor(Cursor::Pointer)
        .hover(th.encre.alpha(0.1))
        .press(th.encre.alpha(0.2))
        .press_scale(0.97)
        .focus_ring(3.0, 0.0, th.focus)
        .on_press(action)
}

/// Un réglage : nom, valeur, curseur à poignée rectangulaire.
pub struct Curseur<'a> {
    pub cle: &'a str,
    pub nom: &'a str,
    pub valeur: f32,
    pub min: f32,
    pub max: f32,
    pub unite: Unite,
    /// Valeur normale : un clic sur la valeur y revient.
    pub repos: Option<f32>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Unite {
    Pourcent,
    /// S'arrête tout seul sur 0, 45, 90…
    Degres,
    Secondes,
    /// Un nombre rond.
    Nombre,
}

/// Colle à un angle droit ou à sa moitié quand on en est tout près.
pub fn aimanter(degres: f64) -> f64 {
    let rond = (degres / 45.0).round() * 45.0;
    if (degres - rond).abs() <= 5.0 { rond } else { degres }
}

/// Teinte, vivacité et clarté, de 0 à 1, vers rouge, vert, bleu.
pub fn tvc_rvb([t, v, c]: [f32; 3]) -> [u8; 3] {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + t * 6.0) % 6.0;
        ((c - c * v * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    })
}

pub fn rvb_tvc(rvb: [u8; 3]) -> [f32; 3] {
    let [r, v, b] = rvb.map(|x| f32::from(x) / 255.0);
    let (haut, bas) = (r.max(v).max(b), r.min(v).min(b));
    let d = haut - bas;
    if d == 0.0 {
        return [0.0, 0.0, haut];
    }
    let t = if haut == r { (v - b) / d } else if haut == v { 2.0 + (b - r) / d } else { 4.0 + (r - v) / d };
    [(t / 6.0).rem_euclid(1.0), d / haut, haut]
}

impl Curseur<'_> {
    pub fn el<S: 'static>(self, th: &Theme, large: f32, change: impl Fn(&mut S, f32, bool) + Clone + 'static) -> El {
        const POIGNEE: f32 = 16.0;
        let (pas, texte) = match self.unite {
            Unite::Pourcent => (0.01, format!("{:.0} %", self.valeur * 100.0)),
            Unite::Degres => (1.0, format!("{:.0}°", self.valeur)),
            Unite::Nombre => (1.0, format!("{:.0}", self.valeur)),
            Unite::Secondes => (0.1, format!("{:.1} s", self.valeur)),
        };
        let revenir = self.repos.filter(|r| (r - self.valeur).abs() > pas / 2.0);
        let valeur = match revenir {
            None => mot(texte.clone(), 15.0, 700.0, th.encre),
            Some(repos) => {
                let change = change.clone();
                let e = row().h(32.0).px(8.0).gap(5.0).items_center().fill(th.bouton)
                    .child(icon(&crate::icones::ANNULER, 14.0).color(th.encre)).child(mot(texte.clone(), 15.0, 700.0, th.encre));
                appuyable(e, &format!("{}/repos", self.cle), &format!("Remettre {} comme au départ", self.nom), true, th, move |s: &mut S| change(s, repos, true))
                    .help("Remettre comme au départ")
            }
        };
        let degres = self.unite == Unite::Degres;
        let part = ((self.valeur - self.min) / (self.max - self.min)).clamp(0.0, 1.0);
        let dessin = el()
            .size(large, 24.0)
            .child(el().absolute(0.0, 9.0).size(large, 6.0).fill(th.ligne))
            .child(el().absolute(part * (large - POIGNEE), 2.0).size(POIGNEE, 20.0).fill(th.choix));
        let curseur = headless::Slider::new(self.cle, self.valeur)
            .range(self.min..=self.max)
            .step(pas)
            .keyboard_step(if degres { 15.0 } else { pas * 5.0 })
            .knob_size(POIGNEE)
            .label(self.nom)
            .value_text(texte)
            .on_change(move |s: &mut S, v: f32, fini: bool| change(s, if degres { aimanter(f64::from(v)) as f32 } else { v }, fini))
            .content(dessin)
            .build()
            .focus_ring(3.0, 2.0, th.focus);
        col().w(large).gap(2.0).child(
            row().w(large).h(24.0).items_center().justify_between()
                .child(mot(self.nom, 15.0, 600.0, th.encre))
                .child(valeur),
        ).child(curseur)
    }
}

/// « 01:23:15 » : minutes, secondes, images. Sans les images : « 01:23 ».
pub fn temps(images: u32, precis: bool) -> String {
    let s = images / 30;
    let court = format!("{:02}:{:02}", s / 60, s % 60);
    if precis { format!("{court}:{:02}", images % 30) } else { court }
}

#[cfg(test)]
mod tests {
    #[test]
    fn la_rotation_colle_aux_angles_ronds() {
        assert_eq!([3.0, -4.0, 12.0, 47.0, 176.0, -91.0].map(super::aimanter), [0.0, 0.0, 12.0, 45.0, 180.0, -90.0]);
    }

    #[test]
    fn les_couleurs_font_l_aller_retour() {
        for c in [[255, 255, 255], [0, 0, 0], [249, 200, 14], [75, 123, 255], [24, 168, 119], [244, 154, 193]] {
            assert_eq!(super::tvc_rvb(super::rvb_tvc(c)), c);
        }
    }

    /// Contraste entre deux couleurs, comme le demandent les règles d'accessibilité.
    fn contraste(a: rune::Color, b: rune::Color) -> f32 {
        // `Color` est déjà en lumière linéaire.
        let l = |c: rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b + 0.05;
        (l(a) / l(b)).max(l(b) / l(a))
    }

    #[test]
    fn les_textes_et_le_cadre_du_clavier_se_voient() {
        for sombre in [true, false] {
            let t = super::Theme::nouveau(sombre);
            for fond in [t.panneau, t.timeline, t.piste, t.champ, t.ecran] {
                assert!(contraste(t.encre, fond) >= 4.5 && contraste(t.attenue, fond) >= 4.5, "texte, sombre : {sombre}");
                assert!(contraste(t.focus, fond) >= 3.0, "cadre du clavier, sombre : {sombre}");
            }
        }
    }

    #[test]
    fn avec_les_mouvements_reduits_le_survol_ne_s_anime_pas() {
        let t = super::Theme::nouveau(true);
        let bouton = || super::appuyable(rune::el(), "x", "x", true, &t, |_: &mut ()| {});
        assert!(bouton().hover_motion_curves().is_some());
        t.calme.set(true);
        assert!(bouton().hover_motion_curves().is_none());
    }

    #[test]
    fn temps() {
        assert_eq!(super::temps(30 * 83 + 15, true), "01:23:15");
        assert_eq!(super::temps(29, false), "00:00");
    }
}
