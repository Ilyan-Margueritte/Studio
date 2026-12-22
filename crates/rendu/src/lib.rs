//! Dessine par-dessus une image RGBA déjà remplie (la vidéo), sans carte graphique.

use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, Layout, LayoutContext, PositionedLayoutItem,
    StyleProperty,
};
use std::sync::Arc;
use vello_cpu::kurbo::Affine;
use vello_cpu::peniko::{Blob, color::AlphaColor};
use vello_cpu::{
    Glyph, PixmapMut, RasterizerSettings, RenderContext, RenderMode, Resources, TargetInit,
};

const INTER: &[u8] = include_bytes!("../polices/Inter-SemiBold.ttf");

pub struct Moteur {
    contexte: RenderContext,
    ressources: Resources,
    polices: FontContext,
    mise_en_page: LayoutContext<()>,
    /// Mise en page du dernier texte, refaite seulement quand il change.
    cache: Option<(String, Layout<()>)>,
    largeur: u16,
    hauteur: u16,
}

impl Moteur {
    pub fn nouveau(largeur: u16, hauteur: u16) -> Self {
        let mut polices = FontContext::new();
        polices.collection.register_fonts(Blob::new(Arc::new(INTER)), None);
        Self {
            contexte: RenderContext::new(largeur, hauteur),
            ressources: Resources::new(),
            polices,
            mise_en_page: LayoutContext::new(),
            cache: None,
            largeur,
            hauteur,
        }
    }

    /// Écrit `texte` au centre de `image`, lettre par lettre avec un rebond, `t` secondes après
    /// le début du titre.
    ///
    /// `image` fait `largeur * hauteur * 4` octets et reste opaque.
    pub fn titre(&mut self, image: &mut [u8], texte: &str, t: f64) {
        let taille = f32::from(self.hauteur) / 7.0;
        if self.cache.as_ref().is_none_or(|(c, _)| c != texte) {
            let mut b = self.mise_en_page.ranged_builder(&mut self.polices, texte, 1.0, true);
            b.push_default(StyleProperty::FontFamily(FontFamily::named("Inter")));
            b.push_default(StyleProperty::FontSize(taille));
            let mut l = b.build(texte);
            l.set_alignment(Alignment::Center, AlignmentOptions::default());
            l.break_all_lines(Some(f32::from(self.largeur) * 0.9));
            self.cache = Some((texte.to_owned(), l));
        }
        let (_, mise) = self.cache.as_ref().expect("rempli juste au-dessus");
        let x0 = f64::from(self.largeur) * 0.05;
        let y0 = (f64::from(self.hauteur) - f64::from(mise.height())) / 2.0;

        self.contexte.reset();
        let mut rang = 0;
        for ligne in mise.lines() {
            for element in ligne.items() {
                let PositionedLayoutItem::GlyphRun(suite) = element else { continue };
                for g in suite.positioned_glyphs() {
                    let avance = anim::ressort(t - f64::from(rang) * 0.05, 2.2, 0.45);
                    rang += 1;
                    if avance <= 0.0 {
                        continue;
                    }
                    let (x, y) = (x0 + f64::from(g.x), y0 + f64::from(g.y));
                    let descente = (1.0 - avance) * f64::from(taille);
                    self.contexte.set_transform(Affine::translate((x, y + descente)));
                    let opacite = avance.clamp(0.0, 1.0) as f32;
                    self.contexte.set_paint(AlphaColor::from_rgba8(255, 255, 255, 255).with_alpha(opacite));
                    // Un caractère absent de la police ne doit pas arrêter la lecture.
                    let _ = self
                        .contexte
                        .glyph_run(&mut self.ressources, suite.run().font())
                        .font_size(suite.run().font_size())
                        .hint(false)
                        .fill_glyphs(std::iter::once(Glyph { id: g.id, x: 0.0, y: 0.0 }));
                }
            }
        }
        self.contexte.reset_transform();
        self.contexte.flush();
        let cible = PixmapMut::new(self.largeur, self.hauteur, image)
            .expect("l'image a la taille donnée à Moteur::nouveau");
        self.contexte.render_with(
            cible,
            &mut self.ressources,
            RasterizerSettings {
                render_mode: RenderMode::OptimizeSpeed,
                target_init: TargetInit::SrcOver,
                ..Default::default()
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fond() -> Vec<u8> {
        [10, 20, 30, 255].repeat(320 * 180)
    }

    #[test]
    fn rien_avant_le_debut_puis_du_blanc_sur_la_video() {
        let mut m = Moteur::nouveau(320, 180);
        let mut avant = fond();
        m.titre(&mut avant, "Salut", 0.0);
        assert_eq!(avant, fond(), "la vidéo est intacte avant l'animation");

        let mut apres = fond();
        m.titre(&mut apres, "Salut", 3.0);
        let blancs = apres.chunks_exact(4).filter(|p| p[0] > 240 && p[1] > 240).count();
        assert!(blancs > 100, "le texte se voit : {blancs} points blancs");
        assert_eq!(apres[..4], [10, 20, 30, 255], "le coin garde la vidéo");
        assert!(apres.chunks_exact(4).all(|p| p[3] == 255), "l'image reste opaque");
    }
}
