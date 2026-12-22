//! Dessine par-dessus une image RGBA déjà remplie (la vidéo), sans carte graphique.
//! L'aperçu et l'export passent par [`Moteur::dessiner`].

use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontWeight, Layout, LayoutContext,
    PositionedLayoutItem, StyleProperty,
};
use projet::{IMAGES_PAR_SECONDE, Images, Piste, Projet, Titre};
use std::sync::Arc;
use vello_cpu::kurbo::{Affine, Rect};
use vello_cpu::peniko::{Blob, color::AlphaColor, color::Srgb};
use vello_cpu::{Glyph, PixmapMut, RasterizerSettings, RenderContext, RenderMode, Resources, TargetInit};

/// Police de l'interface, et des titres par défaut.
pub const JOST: &[u8] = include_bytes!("../polices/Jost.ttf");
const FICHIERS: [&[u8]; 4] = [
    JOST,
    include_bytes!("../polices/Inter-SemiBold.ttf"),
    include_bytes!("../polices/BebasNeue.ttf"),
    include_bytes!("../polices/CaveatBrush.ttf"),
];
/// Noms des polices utilisables dans un titre, et nom montré à l'écran.
pub const POLICES: [(&str, &str); 4] =
    [("Jost", "Ronde"), ("Inter", "Simple"), ("Bebas Neue", "Affiche"), ("Caveat Brush", "À la main")];

/// Largeur maximale d'une ligne, en part de l'image.
const LARGEUR_LIGNE: f32 = 0.9;
const MISES_GARDEES: usize = 24;

struct MiseEnPage {
    texte: String,
    police: String,
    taille: f32,
    blocs: Layout<()>,
}

pub struct Moteur {
    contexte: RenderContext,
    ressources: Resources,
    polices: FontContext,
    mise_en_page: LayoutContext<()>,
    /// Mises en page déjà faites, la plus ancienne en premier.
    cache: Vec<MiseEnPage>,
    largeur: u16,
    hauteur: u16,
}

fn couleur([r, v, b]: [u8; 3], opacite: f64) -> AlphaColor<Srgb> {
    AlphaColor::from_rgba8(r, v, b, 255).with_alpha(opacite.clamp(0.0, 1.0) as f32)
}

impl Moteur {
    pub fn nouveau(largeur: u16, hauteur: u16) -> Self {
        let mut polices = FontContext::new();
        for f in FICHIERS {
            polices.collection.register_fonts(Blob::new(Arc::new(f)), None);
        }
        Self {
            contexte: RenderContext::new(largeur, hauteur),
            ressources: Resources::new(),
            polices,
            mise_en_page: LayoutContext::new(),
            cache: vec![],
            largeur,
            hauteur,
        }
    }

    /// Finit l'image `n` du film : `image` contient déjà la vidéo, opaque, en
    /// `largeur * hauteur * 4` octets.
    pub fn dessiner(&mut self, projet: &Projet, n: Images, image: &mut [u8]) {
        if projet.active(Piste::Video)
            && let Some((_, c)) = projet.clip_a(n)
        {
            eclairer(image, c.lumiere);
        }
        if !projet.active(Piste::Titres) || projet.titres_a(n).next().is_none() {
            return;
        }
        self.contexte.reset();
        for t in projet.titres_a(n) {
            self.titre(t, f64::from(n - t.debut) / f64::from(IMAGES_PAR_SECONDE));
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

    fn mise(&mut self, t: &Titre, taille: f32) -> usize {
        let deja = (self.cache.iter())
            .position(|m| m.texte == t.texte && m.police == t.police && m.taille == taille);
        if let Some(i) = deja {
            return i;
        }
        let mut b = self.mise_en_page.ranged_builder(&mut self.polices, &t.texte, 1.0, true);
        b.push_default(StyleProperty::FontFamily(FontFamily::named(&t.police)));
        b.push_default(StyleProperty::FontSize(taille));
        // Seule Jost a plusieurs graisses ; les autres gardent la leur.
        if t.police == "Jost" {
            b.push_default(StyleProperty::FontWeight(FontWeight::new(800.0)));
        }
        let mut blocs = b.build(&t.texte);
        blocs.set_alignment(Alignment::Center, AlignmentOptions::default());
        blocs.break_all_lines(Some(f32::from(self.largeur) * LARGEUR_LIGNE));
        if self.cache.len() == MISES_GARDEES {
            self.cache.remove(0);
        }
        self.cache.push(MiseEnPage { texte: t.texte.clone(), police: t.police.clone(), taille, blocs });
        self.cache.len() - 1
    }

    fn titre(&mut self, t: &Titre, temps: f64) {
        let (l, h) = (f64::from(self.largeur), f64::from(self.hauteur));
        // Sur une image verticale, la hauteur donnerait un texte trop large : on suit le petit côté.
        let taille = t.taille * f32::from(self.largeur.min(self.hauteur));
        let i = self.mise(t, taille);
        let blocs = &self.cache[i].blocs;
        let duree = f64::from(t.duree) / f64::from(IMAGES_PAR_SECONDE);
        let centre = (l * f64::from(t.position.0), h * f64::from(t.position.1));
        let taille = f64::from(taille);
        let lettres: usize = (blocs.lines().flat_map(|l| l.items()))
            .map(|e| match e {
                PositionedLayoutItem::GlyphRun(s) => s.glyphs().count(),
                _ => 0,
            })
            .sum();
        // Tout tourne autour du milieu du texte.
        let (ox, oy) = (l * f64::from(LARGEUR_LIGNE) / 2.0, f64::from(blocs.height()) / 2.0);
        let place = |p: anim::Pose| {
            Affine::translate((centre.0 + p.dx * taille, centre.1 + p.dy * taille)) * Affine::scale(p.echelle.max(0.0))
        };
        if let Some(fond) = t.fond {
            let p = t.animation.pose(temps, duree, 0, lettres);
            let demi = f64::from(blocs.width()) / 2.0 + taille * 0.35;
            self.contexte.set_transform(place(p));
            self.contexte.set_paint(couleur(fond, p.opacite));
            self.contexte.fill_rect(&Rect::new(-demi, -oy - taille * 0.06, demi, oy + taille * 0.06));
        }
        let mut rang = 0;
        for element in blocs.lines().flat_map(|l| l.items()) {
            let PositionedLayoutItem::GlyphRun(suite) = element else { continue };
            // La graisse choisie, dans le format attendu par vello.
            let graisse: Vec<i16> = suite.run().normalized_coords().iter().map(|c| c.to_bits()).collect();
            for g in suite.positioned_glyphs() {
                let p = t.animation.pose(temps, duree, rang, lettres);
                rang += 1;
                if p.opacite <= 0.0 || p.echelle <= 0.0 {
                    continue;
                }
                self.contexte.set_transform(place(p) * Affine::translate((f64::from(g.x) - ox, f64::from(g.y) - oy)));
                self.contexte.set_paint(couleur(t.couleur, p.opacite));
                // Un caractère absent de la police ne doit pas arrêter la lecture.
                let _ = (self.contexte.glyph_run(&mut self.ressources, suite.run().font()))
                    .font_size(suite.run().font_size())
                    .normalized_coords(&graisse)
                    .hint(false)
                    .fill_glyphs(std::iter::once(Glyph { id: g.id, x: 0.0, y: 0.0 }));
            }
        }
    }
}

fn eclairer(image: &mut [u8], lumiere: f32) {
    if lumiere == 1.0 {
        return;
    }
    let table: [u8; 256] = std::array::from_fn(|v| (v as f32 * lumiere).round().min(255.0) as u8);
    for p in image.as_chunks_mut::<4>().0 {
        for v in &mut p[..3] {
            *v = table[usize::from(*v)];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::{Action, Format, Genre, StyleTitre};

    const L: usize = 320;
    const H: usize = 180;

    fn film(style: StyleTitre) -> Projet {
        let mut p = Projet::nouveau(Format::Paysage);
        let v = Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree: 90, a_du_son: false, bruitage: None };
        p.appliquer(v).unwrap();
        p.appliquer(Action::AjouterTitre { debut: 0, texte: "Salut".into(), style }).unwrap();
        p
    }
    fn dessine(p: &Projet, n: Images) -> Vec<u8> {
        let mut image = [10, 20, 30, 255].repeat(L * H);
        Moteur::nouveau(L as u16, H as u16).dessiner(p, n, &mut image);
        image
    }
    fn blancs(i: &[u8]) -> usize {
        i.chunks_exact(4).filter(|p| p[0] > 240 && p[1] > 240 && p[2] > 240).count()
    }

    #[test]
    fn le_titre_arrive_puis_se_lit_au_milieu() {
        let p = film(StyleTitre::Grand);
        assert_eq!(dessine(&p, 0), [10, 20, 30, 255].repeat(L * H), "rien avant l'animation");
        let i = dessine(&p, 60);
        assert!(blancs(&i) > 150, "{} points blancs", blancs(&i));
        assert!(blancs(&i[..L * 4 * 50]) == 0 && blancs(&i[L * 4 * 130..]) == 0, "le texte est au milieu");
        assert!(i.chunks_exact(4).all(|p| p[3] == 255), "l'image reste opaque");
    }

    #[test]
    fn bandeau_lumiere_et_piste_masquee() {
        let mut p = film(StyleTitre::Bandeau);
        let jaunes = |i: &[u8]| i.chunks_exact(4).filter(|p| p[0] > 240 && p[1] > 190 && p[2] < 30).count();
        assert!(jaunes(&dessine(&p, 60)) > 500);
        let id = p.clips[0].id;
        p.appliquer(Action::ReglerClip { id, zoom: 1.0, lumiere: 1.5 }).unwrap();
        p.appliquer(Action::CouperPiste { piste: Piste::Titres, coupee: true }).unwrap();
        assert_eq!(dessine(&p, 60), [15, 30, 45, 255].repeat(L * H));
    }

    #[test]
    fn toutes_les_polices_dessinent_quelque_chose_de_different() {
        let mut p = film(StyleTitre::Grand);
        let mut vues = vec![];
        for (police, _) in POLICES {
            let mut titre = p.titres[0].clone();
            titre.police = police.into();
            p.appliquer(Action::ModifierTitre { titre }).unwrap();
            let i = dessine(&p, 60);
            assert!(blancs(&i) > 80, "{police}");
            assert!(!vues.contains(&i), "{police} ressemble à une autre");
            vues.push(i);
        }
    }
}
