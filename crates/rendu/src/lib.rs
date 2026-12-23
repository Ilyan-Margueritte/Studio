//! Dessine par-dessus une image RGBA déjà remplie (la vidéo), sans carte graphique.
//! L'aperçu et l'export passent par [`Moteur::dessiner`].

use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontWeight, Layout, LayoutContext,
    PositionedLayoutItem, StyleProperty,
};
use projet::{Calque, Forme, IMAGES_PAR_SECONDE, Id, Images, Piste, Projet, Titre};
use std::collections::HashMap;
use std::sync::Arc;
use vello_cpu::kurbo::{Affine, BezPath, Circle, Point, Rect, Shape};
use vello_cpu::peniko::{Blob, ImageAlphaType, ImageSampler, color::AlphaColor, color::Srgb};
use vello_cpu::{Glyph, Image, ImageSource, PixelMetadata, Pixmap, PixmapMut, RasterizerSettings, RenderContext, RenderMode, Resources, TargetInit};

/// Police de l'interface, et des titres par défaut.
pub const JOST: &[u8] = include_bytes!("../polices/Jost.ttf");
const FICHIERS: [&[u8]; 5] = [
    JOST,
    include_bytes!("../polices/Inter-SemiBold.ttf"),
    include_bytes!("../polices/BebasNeue.ttf"),
    include_bytes!("../polices/CaveatBrush.ttf"),
    include_bytes!("../polices/DMSerifDisplay-Italic.ttf"),
];
/// Noms des polices utilisables dans un titre, et nom montré à l'écran.
pub const POLICES: [(&str, &str); 5] =
    [("Jost", "Ronde"), ("Inter", "Simple"), ("Bebas Neue", "Affiche"), ("DM Serif Display", "Élégante"), ("Caveat Brush", "À la main")];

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
    /// Pour chaque lettre, dans l'ordre du dessin, le rang de son mot.
    mots: Vec<usize>,
}

/// Une image prête à dessiner. La copier ne coûte rien.
pub type Photo = Arc<Pixmap>;

/// `rgba` : couleurs non multipliées par la transparence. `None` si les tailles ne vont pas ensemble.
pub fn photo(largeur: u32, hauteur: u32, rgba: Vec<u8>) -> Option<Photo> {
    let (l, h) = (u16::try_from(largeur).ok()?, u16::try_from(hauteur).ok()?);
    if l == 0 || h == 0 || rgba.len() != usize::from(l) * usize::from(h) * 4 {
        return None;
    }
    // `from_parts` exige une réserve multiple de 4.
    let rgba = rgba.into_boxed_slice().into_vec();
    Some(Arc::new(Pixmap::from_parts(rgba, l, h, PixelMetadata::new(ImageAlphaType::Alpha, true))))
}

pub struct Moteur {
    contexte: RenderContext,
    ressources: Resources,
    polices: FontContext,
    mise_en_page: LayoutContext<()>,
    /// Mises en page déjà faites, la plus ancienne en premier.
    cache: Vec<MiseEnPage>,
    photos: HashMap<Id, Photo>,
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
            photos: HashMap::new(),
            largeur,
            hauteur,
        }
    }

    /// Donne la photo d'un fichier du film. Sans elle, ses calques ne se voient pas.
    pub fn donner(&mut self, media: Id, photo: Photo) {
        self.photos.insert(media, photo);
    }

    /// Rend les photos données : un film qui en a cent ne les garde pas toutes en mémoire.
    pub fn oublier_les_photos(&mut self) {
        self.photos.clear();
    }

    /// Finit l'image `n` du film : `image` contient déjà la vidéo, opaque, en
    /// `largeur * hauteur * 4` octets.
    pub fn dessiner(&mut self, projet: &Projet, n: Images, image: &mut [u8]) {
        if projet.active(Piste::Video)
            && let Some((debut, c)) = projet.clip_a(n)
        {
            eclairer(image, c.lumiere * projet::fondu(n - debut, c.duree, c.fondu));
        }
        let titres = || projet.titres_a(n).filter(|_| projet.active(Piste::Titres));
        if titres().next().is_none() && projet.calques_a(n).next().is_none() {
            return;
        }
        self.contexte.reset();
        for c in projet.calques_a(n) {
            self.calque(projet, c, n - c.debut);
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
        let mot = |octet: usize| {
            let avant = &texte[..octet];
            let dedans = avant.chars().next_back().is_some_and(|c| !c.is_whitespace());
            avant.split_whitespace().count().saturating_sub(usize::from(dedans))
        };
        let morceaux = blocs.lines().flat_map(|l| l.runs().flat_map(|r| r.visual_clusters()));
        let mots = morceaux.flat_map(|c| std::iter::repeat_n(mot(c.text_range().start), c.glyphs().count())).collect();
        self.cache.push(MiseEnPage { texte: texte.into(), police: police.into(), taille, blocs, mots });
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
        let lettres = self.cache[i].mots.len();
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
        self.lettres(i, |rang, _| {
            let p = t.animation.pose(temps, duree, rang, lettres);
            (place(p) * Affine::translate((-ox, -oy)), couleur(t.couleur, p.opacite))
        });
    }

    /// Dessine chaque lettre d'une mise en page. `pose` donne sa place et sa couleur
    /// d'après son rang et celui de son mot.
    fn lettres(&mut self, i: usize, pose: impl Fn(usize, usize) -> (Affine, AlphaColor<Srgb>)) {
        let mut rang = 0;
        for element in self.cache[i].blocs.lines().flat_map(|l| l.items()) {
            let PositionedLayoutItem::GlyphRun(suite) = element else { continue };
            // La graisse choisie, dans le format attendu par vello.
            let graisse: Vec<i16> = suite.run().normalized_coords().iter().map(|c| c.to_bits()).collect();
            for g in suite.positioned_glyphs() {
                let (place, couleur) = pose(rang, self.cache[i].mots.get(rang).copied().unwrap_or(0));
                rang += 1;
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

    /// Largeur et hauteur d'un calque de taille 1, sans étirement.
    fn boite(&mut self, projet: &Projet, c: &Calque) -> (f64, f64) {
        let (l, h) = (f64::from(self.largeur), f64::from(self.hauteur));
        let cote = l.min(h);
        match c.forme {
            Forme::Texte => {
                let i = self.mise(&c.texte, &c.police, (cote * TEXTE_BASE) as f32);
                let blocs = &self.cache[i].blocs;
                (f64::from(blocs.width()) / TEXTE_BASE, f64::from(blocs.height()) / TEXTE_BASE)
            }
            Forme::Fond => (l, h),
            Forme::Fleche => (cote * FLECHE, cote),
            Forme::Image => {
                let p = c.media.and_then(|m| projet.media(m)).map_or(0.0, |m| m.proportion);
                (cote * if p > 0.0 { p } else { 1.0 }, cote)
            }
            Forme::Rond | Forme::Carre | Forme::Triangle | Forme::Etoile => (cote, cote),
        }
    }

    fn centre(&self, c: &Calque, t: Images) -> (f64, f64) {
        (f64::from(self.largeur) * c.x.a(t), f64::from(self.hauteur) * c.y.a(t))
    }

    /// Les quatre coins d'un calque à sa place, sans ses effets, en part de la largeur et de la
    /// hauteur de l'image.
    pub fn cadre(&mut self, projet: &Projet, c: &Calque, t: Images) -> [(f64, f64); 4] {
        let (a, b) = self.boite(projet, c);
        let taille = c.taille.a(t).max(0.0) / 2.0;
        let place = Affine::translate(self.centre(c, t)) * Affine::rotate(c.rotation.a(t).to_radians());
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
            let p = place * Point::new(x * a * taille * c.largeur.a(t), y * b * taille);
            (p.x / f64::from(self.largeur), p.y / f64::from(self.hauteur))
        })
    }

    /// `t` : images depuis le début du calque.
    fn calque(&mut self, projet: &Projet, c: &Calque, t: Images) {
        let m = c.mouvement(t);
        let (l, h) = (f64::from(self.largeur), f64::from(self.hauteur));
        let taille = c.taille.a(t).max(0.0);
        let (large, haut) = (taille * c.largeur.a(t) * m.large, taille * m.haut);
        let opacite = c.opacite.a(t) * m.opacite;
        // Écrasé sur une ligne : rien à dessiner.
        if large.min(haut) < 1e-4 || opacite <= 0.0 {
            return;
        }
        let (cx, cy) = self.centre(c, t);
        let place = Affine::translate((cx + m.dx * l, cy + m.dy * h))
            * Affine::rotate((c.rotation.a(t) + m.rotation).to_radians())
            * Affine::scale_non_uniform(large, haut);
        let teinte = c.teinte(t);
        let peinture = couleur(teinte, opacite);
        if c.forme == Forme::Texte {
            // Mis en page une seule fois, puis agrandi : changer la taille ne recoupe pas les lignes.
            let base = l.min(h) * TEXTE_BASE;
            let i = self.mise(&c.texte, &c.police, base as f32);
            let (ox, oy) = (l * f64::from(LARGEUR_LIGNE) / 2.0, f64::from(self.cache[i].blocs.height()) / 2.0);
            let place = place * Affine::scale(1.0 / TEXTE_BASE) * Affine::translate((-ox, -oy));
            let (lettres, mots) = (self.cache[i].mots.len(), c.texte.split_whitespace().count());
            return self.lettres(i, |lettre, mot| {
                let m = c.morceau(t, (lettre, lettres), (mot, mots));
                (place * Affine::translate((m.dx * base, m.dy * base)), couleur(teinte, opacite * m.opacite))
            });
        }
        let (a, b) = self.boite(projet, c);
        let (a, b) = (a / 2.0, b / 2.0);
        let boite = Rect::new(-a, -b, a, b);
        self.contexte.set_transform(place);
        if c.forme == Forme::Image {
            let Some(photo) = c.media.and_then(|m| self.photos.get(&m)).cloned() else { return };
            let echelle = (2.0 * a / f64::from(photo.width()), 2.0 * b / f64::from(photo.height()));
            self.contexte.set_paint_transform(Affine::translate((-a, -b)) * Affine::scale_non_uniform(echelle.0, echelle.1));
            let sampler = ImageSampler { alpha: opacite.min(1.0) as f32, ..Default::default() };
            self.contexte.set_paint(Image { image: ImageSource::Pixmap(photo), sampler });
            self.contexte.fill_rect(&boite);
            return self.contexte.reset_paint_transform();
        }
        self.contexte.set_paint(peinture);
        match c.forme {
            Forme::Rond => self.contexte.fill_path(&Circle::new((0.0, 0.0), a).to_path(0.1 / large.max(haut))),
            Forme::Triangle => self.contexte.fill_path(&polygone(&[(0.0, -b), (a, b), (-a, b)])),
            Forme::Etoile => {
                let branches: Vec<_> = (0..10).map(|i| {
                    let (sin, cos) = (f64::from(i) * std::f64::consts::PI / 5.0).sin_cos();
                    let r = if i % 2 == 0 { 1.0 } else { 0.42 };
                    (a * r * sin, -b * r * cos)
                }).collect();
                self.contexte.fill_path(&polygone(&branches));
            }
            Forme::Fleche => {
                let (corps, tete) = (b * 0.36, a * 0.2);
                self.contexte.fill_path(&polygone(&[(-a, -corps), (tete, -corps), (tete, -b), (a, 0.0), (tete, b), (tete, corps), (-a, corps)]));
            }
            _ => self.contexte.fill_rect(&boite),
        }
    }
}

/// Largeur d'une flèche pour une hauteur de 1.
const FLECHE: f64 = 1.6;

fn polygone(points: &[(f64, f64)]) -> BezPath {
    let mut p = BezPath::new();
    for (i, point) in points.iter().enumerate() {
        if i == 0 { p.move_to(*point) } else { p.line_to(*point) }
    }
    p.close_path();
    p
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
        let v = Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree: 90, a_du_son: false, bruitage: None, proportion: 0.0, calque: None };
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
        p.appliquer(Action::Fondre { id, debut: 30, fin: 0 }).unwrap();
        assert_eq!(dessine(&p, 0), [0, 0, 0, 255].repeat(L * H), "part du noir");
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
        let id = p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Carre, scene: None, media: None }).unwrap().unwrap();
        let bleus = |i: &[u8]| i.chunks_exact(4).filter(|p| p[2] > 240).count();
        let point = |i: &[u8], x: usize, y: usize| i[(y * L + x) * 4 + 2] > 240;
        let regler = |propriete, valeur, image| Action::ReglerCalque { id, propriete, valeur, image };
        let i = dessine(&p, 0);
        assert!((bleus(&i) as i32 - 72 * 72).abs() < 300, "{}", bleus(&i));
        assert!(!point(&i, 160, 45), "au-dessus du carré");
        let coin = Moteur::nouveau(L as u16, H as u16).cadre(&p, &p.calques[0], 0)[0];
        assert!((coin.0 - 124.0 / 320.0).abs() < 1e-6 && (coin.1 - 0.3).abs() < 1e-6, "{coin:?}");
        p.appliquer(regler(Propriete::Rotation, 45.0, None)).unwrap();
        assert!(point(&dessine(&p, 0), 160, 45), "la pointe du carré tourné");
        p.appliquer(regler(Propriete::X, 0.0, Some(0))).unwrap();
        p.appliquer(regler(Propriete::X, 1.0, Some(20))).unwrap();
        assert!(point(&dessine(&p, 0), 2, 90) && point(&dessine(&p, 20), 317, 90) && point(&dessine(&p, 10), 160, 90));
        p.appliquer(regler(Propriete::Opacite, 0.0, None)).unwrap();
        assert_eq!(bleus(&dessine(&p, 10)), 0);
        p.appliquer(Action::Supprimer { id }).unwrap();

        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Fond, scene: None, media: None }).unwrap();
        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Texte, scene: None, media: None }).unwrap();
        let i = dessine(&p, 0);
        assert!(i[0] > 240 && i[2] < 30, "le fond va jusqu'au coin");
        assert!(blancs(&i) > 300, "le texte est au-dessus : {}", blancs(&i));
        p.calques[1].taille.base = 0.32;
        assert!(blancs(&dessine(&p, 0)) > 2 * blancs(&i), "deux fois plus grand");
    }

    #[test]
    fn les_mots_arrivent_un_par_un_et_les_polices_changent() {
        use projet::{Effet, Moment};
        let mut p = Projet::nouveau(Format::Paysage);
        let id = p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Texte, scene: None, media: None }).unwrap().unwrap();
        p.appliquer(Action::AnimerCalque { id, moment: Moment::Entree, effet: Some(Effet::Mots), duree: Some(30) }).unwrap();
        let cote = |n, droite: bool| {
            let i = dessine(&p, n);
            i.as_chunks::<4>().0.iter().enumerate().filter(|(k, p)| p[0] > 200 && (k % L > L / 2) == droite).count()
        };
        assert_eq!(cote(0, false), 0);
        assert!(cote(8, false) > 30 && cote(8, true) < cote(60, true) / 3, "le premier mot seulement");
        let mut vues = vec![];
        for (police, _) in POLICES {
            p.calques[0].police = police.into();
            let i = dessine(&p, 60);
            assert!(blancs(&i) > 80 && !vues.contains(&i), "{police}");
            vues.push(i);
        }
    }

    #[test]
    fn une_photo_garde_sa_transparence_et_chaque_forme_se_voit() {
        let mut p = Projet::nouveau(Format::Paysage);
        let a = Action::Importer { chemin: "p.png".into(), genre: Genre::Image, duree: 0, a_du_son: false, bruitage: None, proportion: 2.0, calque: Some(0) };
        p.appliquer(a).unwrap();
        // Rouge à gauche, transparent à droite.
        let rgba = [[255, 0, 0, 255], [255, 255, 255, 0]].concat().repeat(1);
        let mut m = Moteur::nouveau(L as u16, H as u16);
        m.donner(p.medias[0].id, photo(2, 1, rgba).unwrap());
        assert!(photo(2, 2, vec![0; 4]).is_none());
        let mut image = [10, 20, 30, 255].repeat(L * H);
        m.dessiner(&p, 0, &mut image);
        let point = |x: usize| image[(90 * L + x) * 4..][..4].to_vec();
        assert_eq!((point(60), point(270), point(20)), (vec![255, 0, 0, 255], vec![10, 20, 30, 255], vec![10, 20, 30, 255]));
        for forme in [Forme::Triangle, Forme::Etoile, Forme::Fleche] {
            let mut p = Projet::nouveau(Format::Paysage);
            p.appliquer(Action::AjouterCalque { debut: 0, forme, scene: None, media: None }).unwrap();
            let change = dessine(&p, 0).as_chunks::<4>().0.iter().filter(|p| **p != [10, 20, 30, 255]).count();
            assert!((800..5000).contains(&change), "{forme:?} {change}");
        }
    }
}
