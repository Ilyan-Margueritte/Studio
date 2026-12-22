//! Dessine par-dessus une image RGBA déjà remplie (la vidéo), sans carte graphique.
//! L'aperçu et l'export passent par [`Moteur::dessiner`].

use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontWeight, Layout, LayoutContext,
    PositionedLayoutItem, StyleProperty,
};
use projet::{Calque, Forme, IMAGES_PAR_SECONDE, Images, Piste, Projet, Titre};
use std::sync::Arc;
use vello_cpu::kurbo::{Affine, Circle, Point, Rect, Shape};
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
/// Taille de mise en page des calques de texte, en part du petit côté de l'image.
const TEXTE_BASE: f64 = 0.16;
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
        let titres = || projet.titres_a(n).filter(|_| projet.active(Piste::Titres));
        if titres().next().is_none() && projet.calques_a(n).next().is_none() {
            return;
        }
        self.contexte.reset();
        for c in projet.calques_a(n) {
            self.calque(c, n - c.debut);
        }
        for t in titres() {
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

    fn mise(&mut self, texte: &str, police: &str, taille: f32) -> usize {
        let deja = (self.cache.iter())
            .position(|m| m.texte == texte && m.police == police && m.taille == taille);
        if let Some(i) = deja {
            return i;
        }
        let mut b = self.mise_en_page.ranged_builder(&mut self.polices, texte, 1.0, true);
        b.push_default(StyleProperty::FontFamily(FontFamily::named(police)));
        b.push_default(StyleProperty::FontSize(taille));
        // Seule Jost a plusieurs graisses ; les autres gardent la leur.
        if police == "Jost" {
            b.push_default(StyleProperty::FontWeight(FontWeight::new(800.0)));
        }
        let mut blocs = b.build(texte);
        blocs.set_alignment(Alignment::Center, AlignmentOptions::default());
        blocs.break_all_lines(Some(f32::from(self.largeur) * LARGEUR_LIGNE));
        if self.cache.len() == MISES_GARDEES {
            self.cache.remove(0);
        }
        self.cache.push(MiseEnPage { texte: texte.into(), police: police.into(), taille, blocs });
        self.cache.len() - 1
    }

    fn titre(&mut self, t: &Titre, temps: f64) {
        let (l, h) = (f64::from(self.largeur), f64::from(self.hauteur));
        // Sur une image verticale, la hauteur donnerait un texte trop large : on suit le petit côté.
        let taille = t.taille * f32::from(self.largeur.min(self.hauteur));
        let i = self.mise(&t.texte, &t.police, taille);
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
        self.lettres(i, || {
            let p = t.animation.pose(temps, duree, rang, lettres);
            rang += 1;
            (place(p) * Affine::translate((-ox, -oy)), couleur(t.couleur, p.opacite))
        });
    }

    /// Dessine chaque lettre d'une mise en page. `pose` donne, dans l'ordre, sa place et sa couleur.
    fn lettres(&mut self, i: usize, mut pose: impl FnMut() -> (Affine, AlphaColor<Srgb>)) {
        for element in self.cache[i].blocs.lines().flat_map(|l| l.items()) {
            let PositionedLayoutItem::GlyphRun(suite) = element else { continue };
            // La graisse choisie, dans le format attendu par vello.
            let graisse: Vec<i16> = suite.run().normalized_coords().iter().map(|c| c.to_bits()).collect();
            for g in suite.positioned_glyphs() {
                let (place, couleur) = pose();
                // Une taille nulle écrase tout sur un point : rien à dessiner.
                if couleur.components[3] <= 0.0 || place.determinant().abs() < 1e-9 {
                    continue;
                }
                self.contexte.set_transform(place * Affine::translate((f64::from(g.x), f64::from(g.y))));
                self.contexte.set_paint(couleur);
                // Un caractère absent de la police ne doit pas arrêter la lecture.
                let _ = (self.contexte.glyph_run(&mut self.ressources, suite.run().font()))
                    .font_size(suite.run().font_size())
                    .normalized_coords(&graisse)
                    .hint(false)
                    .fill_glyphs(std::iter::once(Glyph { id: g.id, x: 0.0, y: 0.0 }));
            }
        }
    }

    /// Les quatre coins d'un calque, en part de la largeur et de la hauteur de l'image.
    pub fn cadre(&mut self, c: &Calque, t: Images) -> [(f64, f64); 4] {
        let (l, h) = (f64::from(self.largeur), f64::from(self.hauteur));
        let cote = l.min(h);
        let (a, b) = match c.forme {
            Forme::Texte => {
                let i = self.mise(&c.texte, "Jost", (cote * TEXTE_BASE) as f32);
                let blocs = &self.cache[i].blocs;
                (f64::from(blocs.width()) / TEXTE_BASE, f64::from(blocs.height()) / TEXTE_BASE)
            }
            Forme::Fond => (l, h),
            Forme::Rond | Forme::Carre => (cote, cote),
        };
        let taille = c.taille.a(t).max(0.0) / 2.0;
        let place = Affine::translate((l * c.x.a(t), h * c.y.a(t))) * Affine::rotate(c.rotation.a(t).to_radians());
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
            let p = place * Point::new(x * a * taille, y * b * taille);
            (p.x / l, p.y / h)
        })
    }

    /// `t` : images depuis le début du calque.
    fn calque(&mut self, c: &Calque, t: Images) {
        let (l, h) = (f64::from(self.largeur), f64::from(self.hauteur));
        let (cote, taille, opacite) = (l.min(h), c.taille.a(t).max(0.0), c.opacite.a(t));
        if taille < 1e-4 || opacite <= 0.0 {
            return;
        }
        let place = Affine::translate((l * c.x.a(t), h * c.y.a(t))) * Affine::rotate(c.rotation.a(t).to_radians());
        let couleur = couleur(c.couleur, opacite);
        if c.forme == Forme::Texte {
            // Mis en page une seule fois, puis agrandi : changer la taille ne recoupe pas les lignes.
            let base = cote * TEXTE_BASE;
            let i = self.mise(&c.texte, "Jost", base as f32);
            let (ox, oy) = (l * f64::from(LARGEUR_LIGNE) / 2.0, f64::from(self.cache[i].blocs.height()) / 2.0);
            let place = place * Affine::scale(taille * cote / base) * Affine::translate((-ox, -oy));
            return self.lettres(i, || (place, couleur));
        }
        self.contexte.set_transform(place);
        self.contexte.set_paint(couleur);
        let demi = taille * cote / 2.0;
        match c.forme {
            Forme::Rond => self.contexte.fill_path(&Circle::new((0.0, 0.0), demi).to_path(0.1)),
            Forme::Fond => self.contexte.fill_rect(&Rect::new(-l * taille / 2.0, -h * taille / 2.0, l * taille / 2.0, h * taille / 2.0)),
            Forme::Carre | Forme::Texte => self.contexte.fill_rect(&Rect::new(-demi, -demi, demi, demi)),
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

    #[test]
    fn les_calques_se_dessinent_tournent_et_suivent_leurs_images_cles() {
        use projet::Propriete;
        let mut p = Projet::nouveau(Format::Paysage);
        let id = p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Carre }).unwrap().unwrap();
        let bleus = |i: &[u8]| i.chunks_exact(4).filter(|p| p[2] > 240).count();
        let point = |i: &[u8], x: usize, y: usize| i[(y * L + x) * 4 + 2] > 240;
        let regler = |propriete, valeur, image| Action::ReglerCalque { id, propriete, valeur, image };
        let i = dessine(&p, 0);
        assert!((bleus(&i) as i32 - 72 * 72).abs() < 300, "{}", bleus(&i));
        assert!(!point(&i, 160, 45), "au-dessus du carré");
        let coin = Moteur::nouveau(L as u16, H as u16).cadre(&p.calques[0], 0)[0];
        assert!((coin.0 - 124.0 / 320.0).abs() < 1e-6 && (coin.1 - 0.3).abs() < 1e-6, "{coin:?}");
        p.appliquer(regler(Propriete::Rotation, 45.0, None)).unwrap();
        assert!(point(&dessine(&p, 0), 160, 45), "la pointe du carré tourné");
        p.appliquer(regler(Propriete::X, 0.0, Some(0))).unwrap();
        p.appliquer(regler(Propriete::X, 1.0, Some(20))).unwrap();
        assert!(point(&dessine(&p, 0), 2, 90) && point(&dessine(&p, 20), 317, 90) && point(&dessine(&p, 10), 160, 90));
        p.appliquer(regler(Propriete::Opacite, 0.0, None)).unwrap();
        assert_eq!(bleus(&dessine(&p, 10)), 0);
        p.appliquer(Action::Supprimer { id }).unwrap();

        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Fond }).unwrap();
        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Texte }).unwrap();
        let i = dessine(&p, 0);
        assert!(i[0] > 240 && i[2] < 30, "le fond va jusqu'au coin");
        assert!(blancs(&i) > 300, "le texte est au-dessus : {}", blancs(&i));
        p.calques[1].taille.base = 0.32;
        assert!(blancs(&dessine(&p, 0)) > 2 * blancs(&i), "deux fois plus grand");
    }
}
