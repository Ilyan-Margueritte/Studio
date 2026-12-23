//! Dessine par-dessus une image RGBA déjà remplie (la vidéo), sans carte graphique.
//! L'aperçu et l'export passent par [`Moteur::dessiner`].

mod autocollants;
mod formes;
mod matiere;
mod passer;

pub use passer::{filtrer, passer};

use anim::Mouvement;
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontWeight, Layout, LayoutContext,
    PositionedLayoutItem, StyleProperty,
};
use projet::{Calque, Forme, IMAGES_PAR_SECONDE, Id, Images, Piste, Projet, Titre, Vue};
use std::collections::HashMap;
use std::sync::Arc;
use vello_cpu::kurbo::{Affine, BezPath, Join, Point, Rect, Shape, Stroke};
use vello_cpu::peniko::{BlendMode, Blob, Compose, Gradient, ImageAlphaType, ImageSampler, Mix, color::AlphaColor, color::Srgb};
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
/// Le flou le plus fort, en part du petit côté de l'image.
const FLOU_MAX: f64 = 0.035;
/// Plus court, un déplacement ou un flou ne se voit pas : même unité.
const FLOU_MIN: f64 = 0.0012;
/// Écart entre deux copies d'un calque qui file, dans la même unité, et leur nombre au plus.
const PAS_COPIES: f64 = 0.004;
const COPIES_MAX: f64 = 14.0;

struct MiseEnPage {
    texte: String,
    police: String,
    taille: f32,
    /// Longueur maximale d'une ligne, en points.
    ligne: f32,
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
    /// Petites images à part, une par réduction. Faites au premier besoin.
    toiles: [Option<matiere::Toile>; matiere::REDUCTIONS],
    grain: Option<matiere::Grain>,
    largeur: u16,
    hauteur: u16,
}

/// Un calque à un moment donné, prêt à dessiner.
struct Pose {
    place: Affine,
    opacite: f64,
    mouvement: Mouvement,
    /// Ses moitiés, à la taille 1.
    demi: (f64, f64),
    /// Écart permis avec un vrai rond.
    finesse: f64,
}

/// Ce qui change l'encre d'un texte.
#[derive(Default)]
struct Encre {
    /// Dessine le tour des lettres, de cette épaisseur, au lieu de les remplir.
    tour: Option<f64>,
    /// Un seul dégradé pour tout le texte, posé à cette place.
    degrade: Option<(Affine, Gradient)>,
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
            toiles: [const { None }; matiere::REDUCTIONS],
            grain: None,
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

    /// Finit l'image `n` du film : `image` contient déjà la vidéo, éclairée et opaque, en
    /// `largeur * hauteur * 4` octets.
    pub fn dessiner(&mut self, projet: &Projet, n: Images, image: &mut [u8]) {
        let titres = || projet.titres_a(n).filter(|_| projet.active(Piste::Titres));
        if titres().next().is_none() && projet.calques_a(n).next().is_none() {
            return;
        }
        self.contexte.reset();
        for c in projet.calques_a(n).filter(|c| c.forme != Forme::Camera) {
            self.calque(projet, c, n - c.debut);
        }
        for t in titres() {
            self.titre(t, n - t.debut);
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
        let force = (projet.calques_a(n).map(|c| c.grain).fold(0.0, f64::max) * 255.0) as u8;
        if force > 0 {
            let point = (usize::from(self.cote()) + 270) / 540;
            let grain = self.grain.take().filter(|g| g.va(force, point.max(1))).unwrap_or_else(|| matiere::Grain::nouveau(force, point.max(1)));
            grain.poser(image, self.largeur.into(), n);
            self.grain = Some(grain);
        }
    }

    /// Le petit côté de l'image.
    fn cote(&self) -> u16 {
        self.largeur.min(self.hauteur)
    }

    /// Dessine sur une petite image à part. `dessin` place tout avec la transformation qu'on lui donne.
    fn a_part(&mut self, reduction: usize, fin: bool, dessin: impl FnOnce(&mut Self, Affine)) -> Pixmap {
        let mut toile = self.toiles[reduction - 1].take().unwrap_or_else(|| matiere::Toile::nouvelle((self.largeur, self.hauteur), reduction));
        std::mem::swap(&mut self.contexte, &mut toile.contexte);
        std::mem::swap(&mut self.ressources, &mut toile.ressources);
        self.contexte.reset();
        let m = f64::from(matiere::marge(self.cote()));
        dessin(self, Affine::scale(1.0 / f64::from(1 << reduction)) * Affine::translate((m, m)));
        std::mem::swap(&mut self.contexte, &mut toile.contexte);
        std::mem::swap(&mut self.ressources, &mut toile.ressources);
        let image = toile.peindre(fin);
        self.toiles[reduction - 1] = Some(toile);
        image
    }

    /// Floute une image faite à part, puis la pose à sa place, décalée de `(dx, dy)`. `appret` la
    /// change entre les deux.
    fn etaler(&mut self, mut image: Pixmap, reduction: usize, rayon: f64, (dx, dy): (f64, f64), opacite: f64, appret: impl FnOnce(&mut Pixmap)) {
        let Some(zone) = matiere::occupe(&image) else { return };
        let (e, m) = (f64::from(1 << reduction), f64::from(matiere::marge(self.cote())));
        let zone = matiere::flouter(&mut image, zone, rayon / e);
        appret(&mut image);
        let [g, h, d, b] = zone.map(|v| v as f64 * e - m);
        let cadre = Rect::new(0.0, 0.0, self.largeur.into(), self.hauteur.into());
        let ici = Rect::new(g - e + dx, h - e + dy, d + e + dx, b + e + dy).intersect(cadre);
        if ici.width() <= 0.0 || ici.height() <= 0.0 {
            return;
        }
        self.contexte.reset_transform();
        self.contexte.set_paint_transform(Affine::translate((dx - m, dy - m)) * Affine::scale(e));
        let sampler = ImageSampler { alpha: opacite.clamp(0.0, 1.0) as f32, ..Default::default() };
        self.contexte.set_paint(Image { image: ImageSource::Pixmap(Arc::new(image)), sampler });
        self.contexte.fill_rect(&ici);
        self.contexte.reset_paint_transform();
    }

    fn mise(&mut self, texte: &str, police: &str, taille: f32, ligne: f32) -> usize {
        let deja = (self.cache.iter())
            .position(|m| m.texte == texte && m.police == police && m.taille == taille && m.ligne == ligne);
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
        blocs.break_all_lines(Some(ligne));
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
        self.cache.push(MiseEnPage { texte: texte.into(), police: police.into(), taille, ligne, blocs, mots });
        self.cache.len() - 1
    }

    /// `n` : images depuis le début du titre.
    fn titre(&mut self, t: &Titre, n: Images) {
        let rayon = t.passages().mouvement(n).flou * FLOU_MAX * f64::from(self.cote());
        if rayon <= FLOU_MIN * f64::from(self.cote()) {
            return self.titre_net(t, n, Affine::IDENTITY);
        }
        let reduction = matiere::reduction(rayon);
        let image = self.a_part(reduction, false, |s, base| s.titre_net(t, n, base));
        self.etaler(image, reduction, rayon, (0.0, 0.0), 1.0, |_| {});
    }

    fn titre_net(&mut self, t: &Titre, n: Images, base: Affine) {
        let temps = f64::from(n) / f64::from(IMAGES_PAR_SECONDE);
        let (l, h) = (f64::from(self.largeur), f64::from(self.hauteur));
        // Sur une image verticale, la hauteur donnerait un texte trop large : on suit le petit côté.
        let taille = t.taille * f32::from(self.largeur.min(self.hauteur));
        let passages = t.passages();
        let compte = passages.compte(n);
        let i = self.mise(compte.as_deref().unwrap_or(&t.texte), &t.police, taille, l as f32 * LARGEUR_LIGNE);
        let blocs = &self.cache[i].blocs;
        let duree = f64::from(t.duree) / f64::from(IMAGES_PAR_SECONDE);
        let centre = (l * f64::from(t.position.0), h * f64::from(t.position.1));
        let taille = f64::from(taille);
        let (lettres, mots) = (self.cache[i].mots.len(), t.texte.split_whitespace().count());
        // Tout tourne autour du milieu du texte.
        let (ox, oy) = (l * f64::from(LARGEUR_LIGNE) / 2.0, f64::from(blocs.height()) / 2.0);
        let demi = f64::from(blocs.width()) / 2.0 + taille * 0.35;
        // Ses effets d'arrivée et de départ remplacent chacun un bout de l'ancienne animation.
        let pose = |rang| {
            let mut p = if t.entree.is_some() { anim::Pose::POSEE } else { t.animation.arrivee(temps, duree, rang, lettres) };
            if t.sortie.is_none() {
                p.opacite *= t.animation.depart(temps, duree);
            }
            p
        };
        let m = passages.mouvement(n);
        if m.absent() {
            return self.oublier(i, compte);
        }
        let haut = oy + taille * 0.06;
        let bords = [(centre.0 - demi) / l, (centre.1 - haut) / h, (centre.0 + demi) / l, (centre.1 + haut) / h];
        let (dx, dy) = pousser(m, bords);
        let place = |p: anim::Pose| {
            base * Affine::translate((centre.0 + p.dx * taille + dx * l, centre.1 + p.dy * taille + dy * h))
                * Affine::rotate(m.rotation.to_radians())
                * Affine::scale_non_uniform(p.echelle.max(0.0) * m.large, p.echelle.max(0.0) * m.haut)
        };
        let bande = self.decouper(m, place(anim::Pose::POSEE), demi, haut);
        if let Some(fond) = t.fond {
            let p = pose(0);
            self.contexte.set_transform(place(p));
            self.contexte.set_paint(couleur(fond, p.opacite * m.opacite * passages.fond(n)));
            self.contexte.fill_rect(&Rect::new(-demi, -haut, demi, haut));
        }
        let texte = Affine::translate((-ox, -oy));
        let curseur = passages.curseur(n, lettres).map(|c| (c, place(pose(0)) * texte, couleur(t.couleur, m.opacite)));
        self.lettres(i, curseur, &Encre::default(), |rang, mot| {
            let p = pose(rang);
            let lettre = passages.morceau(n, (rang, lettres), (mot, mots));
            (place(p) * texte, couleur(t.couleur, p.opacite * m.opacite * lettre.opacite), lettre)
        });
        if bande {
            self.contexte.pop_clip();
        }
        self.oublier(i, compte);
    }

    /// Un compteur change de texte à chaque image : sa mise en page ne doit pas chasser les autres.
    fn oublier(&mut self, i: usize, compte: Option<String>) {
        if compte.is_some() {
            self.cache.remove(i);
        }
    }

    /// Ne laisse voir que la bande découverte d'un élément de `2a` sur `2b`. Vrai s'il faudra rendre le reste.
    fn decouper(&mut self, m: Mouvement, place: Affine, a: f64, b: f64) -> bool {
        let (debut, fin) = m.bande;
        if (debut, fin) == (0.0, 1.0) {
            return false;
        }
        // Un peu plus haut et plus large que lui : une lettre peut déborder de sa boîte.
        let (a, b) = (a * 1.04, b * 1.2);
        self.contexte.set_transform(place);
        self.contexte.push_clip_rect(&Rect::new(a * (2.0 * debut - 1.0), -b, a * (2.0 * fin - 1.0), b));
        true
    }

    /// Dessine chaque lettre d'une mise en page. `pose` donne sa place, sa couleur et son propre
    /// mouvement d'après son rang et celui de son mot. `curseur` : un trait après tant de lettres.
    fn lettres(&mut self, i: usize, curseur: Option<(usize, Affine, AlphaColor<Srgb>)>, encre: &Encre, pose: impl Fn(usize, usize) -> (Affine, AlphaColor<Srgb>, Mouvement)) {
        let corps = f64::from(self.cache[i].taille);
        let apres = curseur.map(|c| c.0);
        let mut bout = None;
        let mut rang = 0;
        for element in self.cache[i].blocs.lines().flat_map(|l| l.items()) {
            let PositionedLayoutItem::GlyphRun(suite) = element else { continue };
            // La graisse choisie, dans le format attendu par vello.
            let graisse: Vec<i16> = suite.run().normalized_coords().iter().map(|c| c.to_bits()).collect();
            for g in suite.positioned_glyphs() {
                let (place, couleur, m) = pose(rang, self.cache[i].mots.get(rang).copied().unwrap_or(0));
                let (x, y, large) = (f64::from(g.x), f64::from(g.y), f64::from(g.advance));
                if rang == 0 {
                    bout = Some((x, y));
                }
                rang += 1;
                if apres == Some(rang) {
                    bout = Some((x + large, y));
                }
                let mut place = place * Affine::translate((x + m.dx * corps, y + m.dy * corps));
                if (m.large, m.haut, m.rotation) != (1.0, 1.0, 0.0) {
                    // Une lettre tourne et grandit autour de son milieu.
                    let milieu = (large / 2.0, -0.35 * corps);
                    place = place * Affine::translate(milieu) * Affine::rotate(m.rotation.to_radians())
                        * Affine::scale_non_uniform(m.large, m.haut) * Affine::translate((-milieu.0, -milieu.1));
                }
                // Une taille nulle écrase tout sur un point : rien à dessiner.
                if couleur.components[3] <= 0.0 || place.determinant().abs() < 1e-9 {
                    continue;
                }
                self.contexte.set_transform(place);
                match &encre.degrade {
                    None => self.contexte.set_paint(couleur),
                    // Chaque lettre a sa place : sans ce calcul, le dégradé recommencerait à chacune.
                    Some((bloc, degrade)) => {
                        self.contexte.set_paint(degrade.clone().multiply_alpha(couleur.components[3]));
                        self.contexte.set_paint_transform(place.inverse() * *bloc);
                    }
                }
                if let Some(tour) = encre.tour {
                    self.contexte.set_stroke(Stroke::new(tour).with_join(Join::Round));
                }
                let lettre = (self.contexte.glyph_run(&mut self.ressources, suite.run().font()))
                    .font_size(suite.run().font_size())
                    .normalized_coords(&graisse)
                    .hint(false);
                let une = std::iter::once(Glyph { id: g.id, x: 0.0, y: 0.0 });
                // Un caractère absent de la police ne doit pas arrêter la lecture.
                let _ = if encre.tour.is_some() { lettre.stroke_glyphs(une) } else { lettre.fill_glyphs(une) };
            }
        }
        if encre.degrade.is_some() {
            self.contexte.reset_paint_transform();
        }
        if let (Some((_, place, couleur)), Some((x, y))) = (curseur, bout) {
            self.contexte.set_transform(place);
            self.contexte.set_paint(couleur);
            self.contexte.fill_rect(&Rect::new(x + 0.05 * corps, y - 0.76 * corps, x + 0.12 * corps, y + 0.14 * corps));
        }
    }

    /// Longueur d'une ligne d'un calque de texte, à la taille de mise en page.
    /// Elle suit la taille de base, pas ses losanges : grandir ne recoupe pas les lignes.
    fn ligne(&self, c: &Calque) -> f32 {
        let plus = if c.colonne > 0.0 { c.colonne * TEXTE_BASE / c.taille.base.max(0.01) } else { f64::from(LARGEUR_LIGNE) };
        f32::from(self.largeur) * plus as f32
    }

    /// Largeur et hauteur d'un calque de taille 1, sans étirement.
    fn boite(&mut self, projet: &Projet, c: &Calque) -> (f64, f64) {
        let (l, h) = (f64::from(self.largeur), f64::from(self.hauteur));
        let cote = l.min(h);
        match c.forme {
            Forme::Texte => {
                let i = self.mise(&c.texte, &c.police, (cote * TEXTE_BASE) as f32, self.ligne(c));
                let blocs = &self.cache[i].blocs;
                (f64::from(blocs.width()) / TEXTE_BASE, f64::from(blocs.height()) / TEXTE_BASE)
            }
            Forme::Fond => (l, h),
            Forme::Trait => (cote, cote * c.epaisseur()),
            Forme::Image => {
                let p = c.media.and_then(|m| projet.media(m)).map_or(0.0, |m| m.proportion);
                (cote * if p > 0.0 { p } else { 1.0 }, cote)
            }
            forme => (cote * formes::proportion(forme), cote),
        }
    }

    /// Le milieu d'un calque vu par la caméra, en pixels.
    fn centre(&self, c: &Calque, t: Images, vue: Vue) -> (f64, f64) {
        let (x, y) = vue.ecran((c.x.a(t), c.y.a(t)));
        (f64::from(self.largeur) * x, f64::from(self.hauteur) * y)
    }

    /// Les quatre coins d'un calque à sa place, sans ses effets, vus par la caméra, en part de la largeur et de la
    /// hauteur de l'image.
    pub fn cadre(&mut self, projet: &Projet, c: &Calque, t: Images) -> [(f64, f64); 4] {
        self.coins(projet, c, t, Mouvement::POSE)
    }

    /// Les mêmes coins, agrandis et tournés par `m`.
    fn coins(&mut self, projet: &Projet, c: &Calque, t: Images, m: Mouvement) -> [(f64, f64); 4] {
        let (a, b) = self.boite(projet, c);
        let vue = projet.vue(c, c.debut + t);
        let taille = c.taille.a(t).max(0.0) / 2.0 * vue.echelle;
        let place = Affine::translate(self.centre(c, t, vue)) * Affine::rotate((c.rotation.a(t) + m.rotation).to_radians());
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
            let p = place * Point::new(x * a * taille * c.largeur.a(t) * m.large, y * b * taille * m.haut);
            (p.x / f64::from(self.largeur), p.y / f64::from(self.hauteur))
        })
    }

    /// De combien agrandir un calque qui couvre toute l'image pour que son effet continu ou la
    /// caméra ne découvre jamais un bord. Toujours la même valeur : l'image ne respire pas.
    fn couvrir(&mut self, projet: &Projet, c: &Calque, t: Images) -> f64 {
        let camera = projet.camera(c.scene).filter(|_| c.forme == Forme::Image);
        if c.continu.is_none() && camera.is_none() || !matches!(c.forme, Forme::Fond | Forme::Image) {
            return 1.0;
        }
        let (l, h) = (f64::from(self.largeur), f64::from(self.hauteur));
        let (a, b) = self.boite(projet, c);
        let taille = c.taille.a(t).max(0.0) / 2.0;
        let (a, b, penche) = (a * taille * c.largeur.a(t), b * taille, c.rotation.a(t));
        // Agrandissement qui fait entrer les quatre coins de l'image dans le calque.
        let besoin = |m: Mouvement, vue: Vue| {
            let (cx, cy) = self.centre(c, t, vue);
            let (sin, cos) = (penche + m.rotation).to_radians().sin_cos();
            [(0.0, 0.0), (l, 0.0), (0.0, h), (l, h)].into_iter().map(|(x, y)| {
                let (x, y) = (x - cx - m.dx * l, y - cy - m.dy * h);
                ((x * cos + y * sin).abs() / (a * m.large * vue.echelle)).max((y * cos - x * sin).abs() / (b * m.haut * vue.echelle))
            }).fold(1.0, f64::max)
        };
        if besoin(Mouvement::POSE, Vue::NEUTRE) > 1.001 {
            return 1.0;
        }
        // Trois secondes font le tour de tous les effets.
        let plus = (0..90).chain([t]).map(|i| besoin(c.continuer(i), Vue::NEUTRE)).fold(1.0, f64::max);
        let trajet = camera.map_or(1.0, |k| (0..=12).map(|i| besoin(Mouvement::POSE, projet.vue(c, k.debut + k.duree * i / 12))).fold(1.0, f64::max));
        // Une photo qui tourne sur elle-même perdrait la moitié de son image.
        let plus = if plus > 1.3 && c.forme == Forme::Image { 1.0 } else { plus } * trajet.min(2.0);
        if plus == 1.0 { 1.0 } else { plus * 1.002 }
    }

    /// `t` : images depuis le début du calque. `None` : rien à dessiner.
    fn pose(&mut self, projet: &Projet, c: &Calque, t: Images) -> Option<Pose> {
        let mut m = c.mouvement(t);
        let opacite = c.opacite.a(t) * m.opacite;
        if m.absent() || opacite <= 0.0 {
            return None;
        }
        let plus = self.couvrir(projet, c, t);
        (m.large, m.haut) = (m.large * plus, m.haut * plus);
        let (l, h) = (f64::from(self.largeur), f64::from(self.hauteur));
        let vue = projet.vue(c, c.debut + t);
        let taille = c.taille.a(t).max(0.0) * vue.echelle;
        let (large, haut) = (taille * c.largeur.a(t) * m.large, taille * m.haut);
        // Écrasé sur une ligne : rien à dessiner.
        if large.min(haut) < 1e-4 {
            return None;
        }
        (m.dx, m.dy) = (m.dx * vue.echelle, m.dy * vue.echelle);
        if m.hors != (0.0, 0.0) {
            let q = self.coins(projet, c, t, m);
            let bord = |f: fn(f64, f64) -> f64, y: bool| q.iter().map(|p| if y { p.1 } else { p.0 }).reduce(f).unwrap_or(0.0);
            let bords = [bord(f64::min, false), bord(f64::min, true), bord(f64::max, false), bord(f64::max, true)];
            (m.dx, m.dy) = pousser(m, bords);
        }
        let (cx, cy) = self.centre(c, t, vue);
        let place = Affine::translate((cx + m.dx * l, cy + m.dy * h))
            * Affine::rotate((c.rotation.a(t) + m.rotation).to_radians())
            * Affine::scale_non_uniform(large, haut);
        let (a, b) = self.boite(projet, c);
        Some(Pose { place, opacite, mouvement: m, demi: (a / 2.0, b / 2.0), finesse: 0.1 / large.max(haut) })
    }

    fn calque(&mut self, projet: &Projet, c: &Calque, t: Images) {
        let Some(p) = self.pose(projet, c, t) else { return };
        let cote = f64::from(self.cote());
        // Un fond flou serait transparent sur ses bords, et une lueur n'a pas de détail à perdre.
        let ambiance = matches!(c.forme, Forme::Fond | Forme::Lueur);
        let rayon = if ambiance { 0.0 } else { (c.flou + p.mouvement.flou + projet.flou_de_distance(c, c.debut + t)).min(1.0) * FLOU_MAX * cote };
        let places = self.trainee(projet, c, t, &p);
        // L'ombre et le halo suivent la traînée : plus flous, moins de copies leur suffisent.
        let quelques: Vec<_> = places.iter().step_by((places.len() / 4).max(1)).copied().collect();
        let (ombre, halo) = if ambiance { (0.0, 0.0) } else { (c.ombre, c.halo) };
        // À moitié transparent, il s'efface d'un bloc : son ombre ne se voit pas à travers lui.
        let voile = p.opacite < 1.0 && ombre + halo > 0.0;
        if voile {
            self.contexte.push_opacity_layer(p.opacite.max(0.0) as f32);
        }
        let opacite = if voile { 1.0 } else { p.opacite };
        if ombre > 0.0 {
            let r = (cote * (0.01 + 0.025 * ombre)).hypot(rayon);
            let reduction = matiere::reduction(r);
            let image = self.a_part(reduction, quelques.len() > 1, |s, base| s.copies(c, t, &p, base, &quelques));
            self.etaler(image, reduction, r, (0.0, cote * (0.006 + 0.03 * ombre)), 0.8 * ombre.sqrt(), |i| matiere::teinter(i, [0, 0, 0]));
        }
        if halo > 0.0 {
            let r = (cote * (0.012 + 0.028 * halo)).hypot(rayon);
            let reduction = matiere::reduction(r);
            let image = self.a_part(reduction, quelques.len() > 1, |s, base| s.copies(c, t, &p, base, &quelques));
            self.etaler(image, reduction, r, (0.0, 0.0), (1.5 * halo).min(1.0), |i| matiere::renforcer(i, (16.0 * (1.0 + 2.0 * halo)) as u16));
        }
        if rayon <= FLOU_MIN * cote && places.len() == 1 {
            self.corps(c, t, &p, p.place, opacite);
        } else {
            // Ce qui file très vite n'a plus de détail : deux fois plus petit, quatre fois moins cher.
            let reduction = matiere::reduction(rayon).max(if places.len() >= 12 { 2 } else { 1 });
            let image = self.a_part(reduction, places.len() > 1, |s, base| s.copies(c, t, &p, base, &places));
            self.etaler(image, reduction, rayon, (0.0, 0.0), opacite, |_| {});
        }
        if voile {
            self.contexte.pop_layer();
        }
    }

    /// La moyenne du calque à toutes ces places.
    fn copies(&mut self, c: &Calque, t: Images, p: &Pose, base: Affine, places: &[Affine]) {
        if let [une] = places {
            return self.corps(c, t, p, base * *une, 1.0);
        }
        for place in places {
            self.contexte.push_layer(None, Some(BlendMode::new(Mix::Normal, Compose::Plus)), Some(1.0 / places.len() as f32), None, None);
            self.corps(c, t, p, base * *place, 1.0);
            self.contexte.pop_layer();
        }
    }

    /// Les places d'un calque pendant que l'image est prise. Une seule s'il ne file pas.
    /// shortcut: les lettres qui bougent une à une ne laissent pas de traînée ; les poser ici
    /// aussi si cela se voit un jour.
    fn trainee(&mut self, projet: &Projet, c: &Calque, t: Images, p: &Pose) -> Vec<Affine> {
        let force = projet.camera(c.scene).map_or(0.0, |k| k.flou_mouvement).max(c.flou_mouvement);
        if force <= 0.0 {
            return vec![p.place];
        }
        let voisines = [t.checked_sub(1), Some(t + 1).filter(|t| *t < c.duree)];
        let voisines = voisines.map(|t| t.and_then(|t| self.pose(projet, c, t)).map(|v| v.place));
        let (a, b) = p.demi;
        let coin = |m: Affine, (x, y): (f64, f64)| m * Point::new(x * a, y * b);
        let loin = |m: Affine| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|q| coin(m, q).distance(coin(p.place, q))).into_iter().fold(0.0, f64::max);
        let ecarts: Vec<_> = voisines.iter().flatten().map(|m| loin(*m)).collect();
        let pas = PAS_COPIES * f64::from(self.cote());
        let long = force * ecarts.iter().sum::<f64>() / ecarts.len().max(1) as f64;
        if long < pas {
            return vec![p.place];
        }
        let n = (long / pas).ceil().clamp(3.0, COPIES_MAX);
        (0..n as usize).map(|i| {
            let u = ((i as f64 + 0.5) / n - 0.5) * force;
            let vers = voisines[usize::from(u > 0.0)].unwrap_or(p.place).as_coeffs();
            let ici = p.place.as_coeffs();
            Affine::new(std::array::from_fn(|i| ici[i] + (vers[i] - ici[i]) * u.abs()))
        }).collect()
    }

    /// Le calque seul, sans ombre ni flou.
    fn corps(&mut self, c: &Calque, t: Images, p: &Pose, place: Affine, opacite: f64) {
        let bande = self.decouper(p.mouvement, place, p.demi.0, p.demi.1);
        self.remplir(c, t, place, p.demi, opacite, p.finesse);
        if bande {
            self.contexte.pop_clip();
        }
    }

    /// Le dessin d'un calque, à une place déjà calculée. `a` et `b` : ses moitiés, à la taille 1.
    fn remplir(&mut self, c: &Calque, t: Images, place: Affine, (a, b): (f64, f64), opacite: f64, finesse: f64) {
        let teinte = c.teinte(t);
        if c.forme == Forme::Texte {
            // Mis en page une seule fois, puis agrandi : changer la taille ne recoupe pas les lignes.
            let base = f64::from(self.largeur.min(self.hauteur)) * TEXTE_BASE;
            let ligne = self.ligne(c);
            let passages = c.passages();
            let compte = passages.compte(t);
            let i = self.mise(compte.as_deref().unwrap_or(&c.texte), &c.police, base as f32, ligne);
            let (ox, oy) = (f64::from(ligne) / 2.0, f64::from(self.cache[i].blocs.height()) / 2.0);
            let place = place * Affine::scale(1.0 / TEXTE_BASE) * Affine::translate((-ox, -oy));
            let (lettres, mots) = (self.cache[i].mots.len(), c.texte.split_whitespace().count());
            let curseur = passages.curseur(t, lettres).map(|n| (n, place, couleur(teinte, opacite)));
            let pose = |encre: [u8; 3]| move |lettre, mot| {
                let m = c.morceau(t, (lettre, lettres), (mot, mots));
                (place, couleur(encre, opacite * m.opacite), m)
            };
            // Le tour d'abord : les lettres gardent leur graisse par-dessus.
            if let Some(tour) = tour(c) {
                // Vide : le dedans s'efface ensuite, sinon les traits d'une lettre s'y croisent.
                let fois = if c.vide {
                    self.contexte.push_layer(None, None, None, None, None);
                    2.0
                } else {
                    1.0
                };
                self.lettres(i, None, &Encre { tour: Some(tour * base * fois), degrade: None }, pose(c.contour_couleur));
                if c.vide {
                    self.contexte.push_layer(None, Some(BlendMode::new(Mix::Normal, Compose::DestOut)), None, None, None);
                    self.lettres(i, None, &Encre::default(), |lettre, mot| {
                        let m = c.morceau(t, (lettre, lettres), (mot, mots));
                        (place, couleur([0; 3], if m.absent() { 0.0 } else { 1.0 }), m)
                    });
                    self.contexte.pop_layer();
                    self.contexte.pop_layer();
                }
            }
            if !c.vide {
                let demi = (f64::from(self.cache[i].blocs.width()) / 2.0, oy);
                let degrade = c.degrade.map(|vers| (place * Affine::translate((ox, oy)), degrade(c, teinte, vers, 1.0, demi)));
                self.lettres(i, curseur, &Encre { tour: None, degrade }, pose(teinte));
            }
            return self.oublier(i, compte);
        }
        let boite = Rect::new(-a, -b, a, b);
        if let Some(morceaux) = autocollants::morceaux(c.forme, f64::from(t) / f64::from(IMAGES_PAR_SECONDE)) {
            return self.autocollant(&morceaux, teinte, place * Affine::scale_non_uniform(a / 50.0, b / 50.0), opacite);
        }
        self.contexte.set_transform(place);
        // L'épaisseur et les coins restent les mêmes partout quand la forme est étirée en largeur.
        let etire = c.largeur.a(t);
        let (bord, rayon) = (c.epaisseur() * 2.0 * b, c.arrondi * b.min(a * etire));
        let trace = formes::trace(c.forme, a, b, (bord / etire, bord), finesse, (rayon / etire, rayon));
        if c.forme == Forme::Image {
            let Some(photo) = c.media.and_then(|m| self.photos.get(&m)).cloned() else { return };
            let echelle = (2.0 * a / f64::from(photo.width()), 2.0 * b / f64::from(photo.height()));
            self.contexte.set_paint_transform(Affine::translate((-a, -b)) * Affine::scale_non_uniform(echelle.0, echelle.1));
            let sampler = ImageSampler { alpha: opacite.min(1.0) as f32, ..Default::default() };
            self.contexte.set_paint(Image { image: ImageSource::Pixmap(photo), sampler });
        } else if c.forme == Forme::Lueur {
            self.contexte.set_paint(lueur(teinte, c.degrade.unwrap_or(teinte), opacite, a));
        } else if let Some(vers) = c.degrade {
            self.contexte.set_paint(degrade(c, teinte, vers, opacite, (a, b)));
        } else {
            self.contexte.set_paint(couleur(teinte, opacite));
        }
        if !c.vide || c.forme == Forme::Lueur {
            match &trace {
                Some(trace) => self.contexte.fill_path(trace),
                None => self.contexte.fill_rect(&boite),
            }
        }
        self.contexte.reset_paint_transform();
        if let Some(tour) = tour(c).filter(|_| !matches!(c.forme, Forme::Lueur | Forme::Fond)) {
            let droit = Affine::scale_non_uniform(etire, 1.0) * trace.unwrap_or_else(|| boite.to_path(0.1));
            self.contexte.set_transform(place * Affine::scale_non_uniform(1.0 / etire, 1.0));
            self.contexte.set_stroke(Stroke::new(tour * 2.0 * b));
            self.contexte.set_paint(couleur(c.contour_couleur, opacite));
            self.contexte.stroke_path(&droit);
        }
    }

    fn autocollant(&mut self, morceaux: &[(Affine, &str, autocollants::Teinte)], teinte: [u8; 3], place: Affine, opacite: f64) {
        use autocollants::Teinte;
        // À moitié transparent, il s'efface d'un bloc : ses morceaux ne se voient pas l'un à travers l'autre.
        let voile = opacite < 1.0;
        if voile {
            self.contexte.push_opacity_layer(opacite as f32);
        }
        let traces: Vec<_> = (morceaux.iter())
            .map(|(m, d, c)| (place * *m, BezPath::from_svg(d).expect("vérifié par un essai"), *c))
            .collect();
        // Le bord blanc de tous les morceaux d'abord : il ne passe jamais sur le dessin.
        self.contexte.set_stroke(Stroke::new(2.0 * autocollants::BORD));
        self.contexte.set_paint(couleur([255; 3], 1.0));
        for (m, trace, _) in &traces {
            self.contexte.set_transform(*m);
            self.contexte.stroke_path(trace);
        }
        for (m, trace, c) in &traces {
            let c = match *c {
                Teinte::Corps => teinte,
                Teinte::Clair => teinte.map(|v| v + ((255 - u16::from(v)) * 11 / 20) as u8),
                Teinte::Fixe(c) => c,
            };
            self.contexte.set_transform(*m);
            self.contexte.set_paint(couleur(c, 1.0));
            self.contexte.fill_path(trace);
        }
        if voile {
            self.contexte.pop_layer();
        }
    }
}

/// Épaisseur du contour, en part de la hauteur. Une forme vide en a toujours un.
fn tour(c: &Calque) -> Option<f64> {
    let e = if c.vide && c.contour == 0.0 { 0.03 } else { c.contour };
    (e > 0.0).then_some(e)
}

/// D'une couleur à l'autre, dans une boîte de moitiés `a` et `b` centrée sur zéro.
fn degrade(c: &Calque, de: [u8; 3], vers: [u8; 3], opacite: f64, (a, b): (f64, f64)) -> Gradient {
    let g = if c.degrade_rond {
        Gradient::new_radial((0.0, 0.0), a.hypot(b) as f32)
    } else {
        let (sin, cos) = c.degrade_angle.to_radians().sin_cos();
        let long = (a * cos).abs() + (b * sin).abs();
        Gradient::new_linear((-cos * long, -sin * long), (cos * long, sin * long))
    };
    g.with_stops([couleur(de, opacite), couleur(vers, opacite)])
}

/// Une lumière pleine au milieu, éteinte à `rayon`, sans bord visible.
fn lueur(de: [u8; 3], vers: [u8; 3], opacite: f64, rayon: f64) -> Gradient {
    let points: [(f32, AlphaColor<Srgb>); 9] = std::array::from_fn(|i| {
        let x = i as f64 / 8.0;
        let teinte = std::array::from_fn(|k| (f64::from(de[k]) + (f64::from(vers[k]) - f64::from(de[k])) * x).round() as u8);
        // Une cloche, ramenée à zéro au bord.
        let force = ((-4.0 * x * x).exp() - (-4.0_f64).exp()) / (1.0 - (-4.0_f64).exp());
        (x as f32, couleur(teinte, opacite * force))
    });
    Gradient::new_radial((0.0, 0.0), rayon as f32).with_stops(points)
}

/// Déplacement en part de l'image. `bords` : gauche, haut, droite et bas de l'élément à sa place ;
/// un glissement le mène juste dehors, où qu'il soit et quelle que soit sa taille.
fn pousser(m: Mouvement, [gauche, haut, droite, bas]: [f64; 4]) -> (f64, f64) {
    // Une lettre peut déborder un peu de sa boîte.
    const MARGE: f64 = 0.01;
    let chemin = |part: f64, avant: f64, apres: f64| {
        part * if part < 0.0 { apres + MARGE } else { 1.0 - avant + MARGE }.max(0.0)
    };
    (m.dx + chemin(m.hors.0, gauche, droite), m.dy + chemin(m.hors.1, haut, bas))
}

/// Change la lumière d'une image. 0 : noir.
pub fn eclairer(image: &mut [u8], lumiere: f32) {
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

/// Agrandit une image depuis son centre, par fractions de pixel : un zoom lent avance sans à-coups.
pub fn agrandir(image: &[u8], largeur: usize, facteur: f32) -> Vec<u8> {
    let hauteur = image.len() / 4 / largeur;
    // Pixel d'avant, pixel d'après, et part de celui d'après sur 256.
    let points = |n: usize| -> Vec<(usize, usize, u32)> {
        (0..n).map(|i| {
            let milieu = n as f32 / 2.0;
            let x = (milieu + (i as f32 + 0.5 - milieu) / facteur - 0.5).clamp(0.0, (n - 1) as f32);
            (x as usize, (x as usize + 1).min(n - 1), (x.fract() * 256.0) as u32)
        }).collect()
    };
    let (colonnes, pas) = (points(largeur), largeur * 4);
    let mut sortie = vec![0; image.len()];
    let mut ligne = vec![0_u16; pas];
    for (cible, (a, b, part)) in sortie.chunks_exact_mut(pas).zip(points(hauteur)) {
        let part = part as u16;
        for ((l, a), b) in ligne.iter_mut().zip(&image[a * pas..][..pas]).zip(&image[b * pas..][..pas]) {
            *l = u16::from(*a) * (256 - part) + u16::from(*b) * part;
        }
        let (ligne, _) = ligne.as_chunks::<4>();
        for (p, (a, b, part)) in cible.as_chunks_mut::<4>().0.iter_mut().zip(&colonnes) {
            let (a, b) = (ligne[*a], ligne[*b]);
            for i in 0..4 {
                p[i] = ((u32::from(a[i]) * (256 - part) + u32::from(b[i]) * part + 32768) >> 16) as u8;
            }
        }
    }
    sortie
}

/// Fait apparaître `dessus` sur `image`, de 0 (rien) à 1 (entièrement).
pub fn meler(image: &mut [u8], dessus: &[u8], part: f32) {
    let k = (part.clamp(0.0, 1.0) * 256.0).round() as u16;
    for (a, b) in image.iter_mut().zip(dessus) {
        *a = ((u16::from(*a) * (256 - k) + u16::from(*b) * k + 128) >> 8) as u8;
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
    fn un_petit_texte_tient_sur_une_ligne_et_les_anciens_ne_bougent_pas() {
        let mut p = Projet::nouveau(Format::Portrait);
        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Texte, scene: None, media: None }).unwrap();
        let mut m = Moteur::nouveau(H as u16, L as u16);
        let mut c = p.calques[0].clone();
        (c.texte, c.taille.base) = ("Une histoire vraie".into(), 0.07);
        let ancien = m.boite(&p, &c).1;
        c.colonne = 0.9;
        let neuf = m.boite(&p, &c).1;
        assert!(neuf < ancien * 0.7, "{neuf} {ancien}");
        // À la taille d'origine, les deux règles se valent.
        c.taille.base = TEXTE_BASE;
        assert_eq!(m.boite(&p, &c).1, ancien);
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
    fn bandeau_et_piste_masquee() {
        let mut p = film(StyleTitre::Bandeau);
        let jaunes = |i: &[u8]| i.chunks_exact(4).filter(|p| p[0] > 240 && p[1] > 190 && p[2] < 30).count();
        assert!(jaunes(&dessine(&p, 60)) > 500);
        p.appliquer(Action::CouperPiste { piste: Piste::Titres, coupee: true }).unwrap();
        assert_eq!(dessine(&p, 60), [10, 20, 30, 255].repeat(L * H));
    }

    #[test]
    fn agrandir_part_du_centre() {
        let image: Vec<u8> = (0..L * H).flat_map(|i| [if (i % L).abs_diff(L / 2) < 40 { 255 } else { 0 }, (i / L) as u8, 7, 255]).collect();
        assert_eq!(agrandir(&image, L, 1.0), image);
        let g = agrandir(&image, L, 1.5);
        let rouges = |i: &[u8]| i[..L * 4].chunks_exact(4).filter(|p| p[0] > 127).count();
        assert!((rouges(&g) as f32 / rouges(&image) as f32 - 1.5).abs() < 0.03, "{} {}", rouges(&g), rouges(&image));
        assert!(g.chunks_exact(4).all(|p| p[2] == 7 && p[3] == 255), "les aplats ne changent pas");
        let milieu = |i: &[u8]| i[(H / 2 * L + L / 2) * 4 + 1];
        assert!(milieu(&g).abs_diff(milieu(&image)) <= 1);
    }

    #[test]
    fn la_lumiere_et_le_melange_de_deux_images() {
        let mut a = [10, 20, 30, 255].repeat(20);
        eclairer(&mut a, 1.5);
        assert_eq!(a, [15, 30, 45, 255].repeat(20));
        let avant = a.clone();
        meler(&mut a, &[255, 0, 45, 255].repeat(20), 0.0);
        assert_eq!(a, avant);
        meler(&mut a, &[255, 0, 45, 255].repeat(20), 0.5);
        assert_eq!(a, [135, 15, 45, 255].repeat(20));
        meler(&mut a, &[255, 0, 45, 255].repeat(20), 1.0);
        assert_eq!(a, [255, 0, 45, 255].repeat(20));
        eclairer(&mut a, 0.0);
        assert_eq!(a, [0, 0, 0, 255].repeat(20));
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
        for forme in [Forme::Triangle, Forme::Etoile, Forme::Fleche, Forme::Anneau, Forme::Cadre, Forme::Coeur, Forme::Bulle, Forme::Hexagone] {
            let mut p = Projet::nouveau(Format::Paysage);
            p.appliquer(Action::AjouterCalque { debut: 0, forme, scene: None, media: None }).unwrap();
            let change = dessine(&p, 0).as_chunks::<4>().0.iter().filter(|p| **p != [10, 20, 30, 255]).count();
            assert!((800..7000).contains(&change), "{forme:?} {change}");
        }
    }

    fn calque(forme: Forme) -> (Projet, Calque) {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::AjouterCalque { debut: 0, forme, scene: None, media: None }).unwrap();
        let c = p.calques[0].clone();
        (p, c)
    }
    fn change(p: &Projet, n: Images) -> usize {
        dessine(p, n).as_chunks::<4>().0.iter().filter(|p| **p != [10, 20, 30, 255]).count()
    }

    #[test]
    fn un_autocollant_bouge_prend_sa_couleur_et_s_efface_d_un_bloc() {
        for forme in Forme::AUTOCOLLANTS {
            let (mut p, c) = calque(forme);
            let n = change(&p, 30);
            assert!((800..6000).contains(&n), "{forme:?} {n}");
            assert!([33, 36, 45, 50].iter().any(|t| dessine(&p, *t) != dessine(&p, 30)), "{forme:?} ne bouge pas");
            let bleus = |p: &Projet| dessine(p, 30).as_chunks::<4>().0.iter().filter(|p| p[..3] == [0, 0, 255]).count();
            p.calques[0].couleur = [0, 0, 255];
            assert!(bleus(&p) > 200, "{forme:?} {}", bleus(&p));
            p.calques[0].opacite.base = 0.0;
            assert_eq!(change(&p, 30), 0, "{:?}", c.forme);
        }
        // Le bord blanc sous le jaune ne se devine pas quand il s'efface.
        let (mut p, _) = calque(Forme::Sourire);
        p.calques[0].opacite.base = 0.5;
        let i = dessine(&p, 30);
        let front = &i[(65 * L + 160) * 4..][..3];
        assert!(front[0].abs_diff(130) < 4 && front[1].abs_diff(110) < 4 && front[2].abs_diff(22) < 4, "{front:?}");
    }

    #[test]
    fn un_bord_garde_son_epaisseur_et_laisse_voir_le_milieu() {
        for forme in [Forme::Anneau, Forme::Cadre] {
            let (mut p, _) = calque(forme);
            let vide = |p: &Projet| dessine(p, 0)[(90 * L + 160) * 4..][..4] == [10, 20, 30, 255];
            assert!(vide(&p), "{forme:?}");
            p.calques[0].epaisseur = 0.5;
            assert!(!vide(&p), "{forme:?} plein");
        }
        let (mut p, _) = calque(Forme::Cadre);
        p.calques[0].largeur.base = 2.0;
        let i = dessine(&p, 0);
        let vu = |x: usize, y: usize| i[(y * L + x) * 4] > 200;
        let (en_travers, en_haut) = ((0..160).filter(|x| vu(*x, 90)).count(), (0..90).filter(|y| vu(160, *y)).count());
        assert!(en_haut > 3 && en_travers.abs_diff(en_haut) <= 1, "{en_travers} {en_haut}");
        let (p, _) = calque(Forme::Trait);
        assert!((150..500).contains(&change(&p, 0)), "un trait est fin : {}", change(&p, 0));
    }

    #[test]
    fn les_glissements_partent_juste_hors_de_l_image() {
        use projet::{Effet, Passage};
        for (effet, x, y) in [(Effet::Gauche, 0.9, 0.5), (Effet::Droite, 0.1, 0.5), (Effet::Haut, 0.5, 0.95), (Effet::Bas, 0.5, 0.05), (Effet::Tombe, 0.5, 0.9)] {
            for (forme, tourne) in [(Forme::Carre, 45.0), (Forme::Texte, 0.0)] {
                let (mut p, mut c) = calque(forme);
                (c.x.base, c.y.base, c.rotation.base, c.duree) = (x, y, tourne, 60);
                let duree = 30;
                (c.entree, c.sortie) = (Some(Passage { effet, duree, courbe: None }), Some(Passage { effet, duree: 12, courbe: None }));
                p.appliquer(Action::ModifierCalque { calque: c }).unwrap();
                assert_eq!((change(&p, 0), change(&p, 59)), (0, 0), "{effet:?} {forme:?}");
                // Trois images avant la fin, il se voit encore : le trajet n'est pas plus long qu'il ne faut.
                assert!(change(&p, 56) > 0 && change(&p, 30) > 100, "{effet:?} {forme:?}");
            }
        }
    }

    #[test]
    fn un_fond_anime_ne_decouvre_jamais_un_bord() {
        use projet::{Effet, Moment};
        for &e in Moment::Continu.effets().iter().filter(|e| **e != Effet::Clignote) {
            let (mut p, mut c) = calque(Forme::Fond);
            c.continu = Some(e);
            p.appliquer(Action::ModifierCalque { calque: c }).unwrap();
            for n in [0, 3, 8, 17, 41, 77, 140] {
                assert!(dessine(&p, n).as_chunks::<4>().0.iter().all(|p| *p == [249, 200, 14, 255]), "{e:?} {n}");
            }
        }
    }

    #[test]
    fn un_masque_decouvre_de_gauche_a_droite_et_rend_le_reste() {
        use projet::{Effet, Passage};
        for forme in [Forme::Carre, Forme::Texte] {
            let (mut p, mut c) = calque(forme);
            let entier = change(&p, 0);
            c.entree = Some(Passage { effet: Effet::Devoile, duree: 20, courbe: None });
            p.appliquer(Action::ModifierCalque { calque: c }).unwrap();
            p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Trait, scene: None, media: None }).unwrap();
            let trait_seul = 100;
            assert!(change(&p, 0) > trait_seul, "le calque suivant n'est pas coupé");
            p.calques.pop();
            let moitie = change(&p, 10);
            assert_eq!((change(&p, 0), change(&p, 20)), (0, entier));
            assert!(moitie > entier / 4 && moitie < entier * 3 / 4, "{moitie} sur {entier}");
        }
    }

    #[test]
    fn un_titre_joue_les_effets_de_motion_et_garde_son_bandeau() {
        use projet::{Effet, Moment};
        let mut p = film(StyleTitre::Bandeau);
        let id = p.titres[0].id;
        let vide = [10, 20, 30, 255].repeat(L * H);
        let pose = dessine(&p, 45);
        for &effet in Moment::Entree.effets() {
            for moment in [Moment::Entree, Moment::Sortie] {
                p.appliquer(Action::AnimerCalque { id, moment, effet: Some(effet), duree: None }).unwrap();
            }
            let fin = p.titres[0].duree - 1;
            // À la machine, seul le curseur se voit sur la première image.
            if effet != Effet::Curseur {
                assert!(dessine(&p, 0) == vide, "{effet:?} part de rien");
            }
            assert!(dessine(&p, fin) == vide, "{effet:?} finit vide");
            assert!(dessine(&p, 5) != vide, "{effet:?}");
            if effet != Effet::Curseur {
                let pareil = dessine(&p, 45).iter().zip(&pose).all(|(a, b)| a.abs_diff(*b) < 3);
                assert!(pareil, "{effet:?} : posé comme avant");
            }
        }
    }

    #[test]
    fn la_matiere_se_voit_et_reste_dans_les_limites() {
        let somme = |i: &[u8], (x, y): (usize, usize)| i[(y * L + x) * 4..][..3].iter().map(|v| u32::from(*v)).sum::<u32>();
        let avec = |forme, f: &dyn Fn(&mut Calque)| {
            let (mut p, mut c) = calque(forme);
            f(&mut c);
            p.appliquer(Action::ModifierCalque { calque: c }).unwrap();
            dessine(&p, 40)
        };
        let nu = avec(Forme::Carre, &|_| {});
        // Le carré va de 124 à 196 en large et de 54 à 126 en haut.
        let ombre = avec(Forme::Carre, &|c| c.ombre = 0.8);
        assert!(somme(&ombre, (160, 129)) < 40 && somme(&ombre, (160, 170)) == 60 && somme(&ombre, (160, 90)) == somme(&nu, (160, 90)));
        let halo = avec(Forme::Carre, &|c| c.halo = 0.8);
        assert!(somme(&halo, (160, 129)) > 100 && somme(&halo, (160, 90)) == somme(&nu, (160, 90)));
        let flou = avec(Forme::Carre, &|c| c.flou = 0.5);
        assert!(somme(&flou, (160, 90)).abs_diff(somme(&nu, (160, 90))) < 9 && somme(&flou, (160, 128)) > 90 && somme(&flou, (160, 52)) > 90);
        let rond = avec(Forme::Carre, &|c| c.arrondi = 1.0);
        assert!(somme(&rond, (127, 57)) == 60 && somme(&rond, (126, 90)) == somme(&nu, (160, 90)));
        let vide = avec(Forme::Carre, &|c| (c.vide, c.contour_couleur) = (true, [255; 3]));
        assert!(somme(&vide, (160, 90)) == 60 && blancs(&vide) > 200);
        for forme in [Forme::Carre, Forme::Texte] {
            let d = avec(forme, &|c| (c.texte, c.couleur, c.degrade, c.taille.base) = ("HHHH".into(), [255, 0, 0], Some([0, 0, 255]), 0.4));
            let lignes = |rouge: bool| d.chunks_exact(L * 4).map(|l| l.chunks_exact(4).filter(|p| if rouge { p[0] > 170 && p[2] < 90 } else { p[2] > 170 && p[0] < 90 }).count()).collect::<Vec<_>>();
            let (haut, bas) = (lignes(true), lignes(false));
            assert!(haut[..H / 2].iter().sum::<usize>() > 100 && haut[H / 2..].iter().sum::<usize>() == 0, "{forme:?}");
            assert!(bas[H / 2..].iter().sum::<usize>() > 100 && bas[..H / 2].iter().sum::<usize>() == 0, "{forme:?}");
        }
        let lueur = avec(Forme::Lueur, &|_| {});
        assert!(somme(&lueur, (160, 90)) > 400 && somme(&lueur, (160, 4)) < 75);
        assert_ne!(avec(Forme::Carre, &|c| c.grain = 0.5), nu);
        for i in [ombre, halo, flou, rond, vide, lueur] {
            assert!(i.chunks_exact(4).all(|p| p[3] == 255));
        }
    }

    #[test]
    fn un_calque_qui_file_laisse_une_trainee_sans_perdre_sa_couleur() {
        let (mut p, mut c) = calque(Forme::Carre);
        let plat = [75, 123, 255];
        c.flou_mouvement = 1.0;
        p.appliquer(Action::ModifierCalque { calque: c.clone() }).unwrap();
        let mut net = c.clone();
        net.flou_mouvement = 0.0;
        let immobile = dessine(&p, 30);
        p.appliquer(Action::ModifierCalque { calque: net }).unwrap();
        assert_eq!(immobile, dessine(&p, 30), "au repos, rien ne change");
        let droite = projet::Courbe::DROITE;
        c.x.cles = [(0.0, 0.0), (30.0, 1.0)].map(|(t, valeur)| projet::Cle { t, valeur, courbe: droite }).to_vec();
        p.appliquer(Action::ModifierCalque { calque: c }).unwrap();
        let i = dessine(&p, 15);
        let point = |x: usize| &i[(90 * L + x) * 4..][..3];
        assert!(point(160).iter().zip(plat).all(|(a, b)| a.abs_diff(b) < 3), "{:?}", point(160));
        // Dix points par image : le bord droit s'étale autour de 196.
        assert!((60..230).contains(&point(196)[2]) && point(210)[2] < 40, "{:?} {:?}", point(196), point(210));
    }

    #[test]
    fn la_camera_passe_et_rien_ne_se_decouvre() {
        use projet::Propriete;
        let (mut p, c) = calque(Forme::Carre);
        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Camera, scene: None, media: None }).unwrap();
        assert_eq!(dessine(&p, 10), { let q = calque(Forme::Carre).0; dessine(&q, 10) }, "au repos, rien ne change");
        let camera = p.calques[1].id;
        p.appliquer(Action::ReglerCalque { id: camera, propriete: Propriete::X, valeur: 0.6, image: None }).unwrap();
        let mut m = Moteur::nouveau(L as u16, H as u16);
        let x = |m: &mut Moteur, p: &Projet| m.cadre(p, &p.calques[0], 10)[0].0;
        let pres = x(&mut m, &p);
        assert!((pres - (0.3875 - 0.1)).abs() < 1e-6, "{pres}");
        p.appliquer(Action::ReglerCalque { id: c.id, propriete: Propriete::Profondeur, valeur: 1.0, image: None }).unwrap();
        assert!((x(&mut m, &p) - (0.3875 - 0.05)).abs() < 1e-6);
        // Une photo plein cadre au loin s'agrandit juste ce qu'il faut.
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::Importer { chemin: "p.png".into(), genre: Genre::Image, duree: 0, a_du_son: false, bruitage: None, proportion: 16.0 / 9.0, calque: Some(0) }).unwrap();
        p.calques[0].taille.base = 1.0;
        p.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Camera, scene: None, media: None }).unwrap();
        let camera = p.calques[1].id;
        for (image, valeur) in [(0, 0.42), (149, 0.58)] {
            p.appliquer(Action::ReglerCalque { id: camera, propriete: Propriete::X, valeur, image: Some(image) }).unwrap();
        }
        m.donner(p.medias[0].id, photo(2, 1, [255, 0, 0, 255].repeat(2)).unwrap());
        for n in [0, 70, 149] {
            let mut image = [10, 20, 30, 255].repeat(L * H);
            m.dessiner(&p, n, &mut image);
            assert!(image.chunks_exact(4).all(|p| p[0] > 250), "{n}");
        }
    }

    #[test]
    fn un_compteur_monte_et_ne_remplit_pas_la_reserve() {
        use projet::{Effet, Passage};
        let (mut p, mut c) = calque(Forme::Texte);
        c.texte = "250".into();
        c.entree = Some(Passage { effet: Effet::Compteur, duree: 40, courbe: None });
        p.appliquer(Action::ModifierCalque { calque: c }).unwrap();
        let mut m = Moteur::nouveau(L as u16, H as u16);
        let mut vues = vec![];
        for n in [10, 14, 60] {
            let mut image = [10, 20, 30, 255].repeat(L * H);
            m.dessiner(&p, n, &mut image);
            assert!(!vues.contains(&image), "{n}");
            vues.push(image);
        }
        assert_eq!(m.cache.len(), 1);
    }
}
