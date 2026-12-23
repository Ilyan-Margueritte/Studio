//! Les scènes animées dans Médias : leur image, les poser dans le montage, en prendre une toute prête.

use crate::apporter::{Quoi, attrapable};
use crate::etat::{Etat, Fenetre, Page};
use crate::modeles::MODELES;
use crate::icones as ic;
use crate::theme::{Allure, appuyable, bouton, mot, temps};
use crate::timeline::nom_scene;
use crate::travaux::Fait;
use projet::{Action, Calque, Format, Id, Images, Projet, ScenePrete};
use rune::{El, Pixels, SurfaceFit, col, el, row, spacer};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock};

pub static PRETES: LazyLock<Vec<ScenePrete>> = LazyLock::new(projet::pretes);

/// Largeur d'une tuile de Médias, la même que pour une vidéo.
const TUILE: f32 = 118.0;

/// De qui est une petite image : une scène du film, ou une scène toute prête.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sujet {
    Scene(Id),
    Prete(usize),
    Modele(usize),
}

#[derive(Default)]
pub struct Vignettes {
    /// Avec l'empreinte de ce qui est dessiné : elle change, l'image se refait.
    faites: HashMap<Sujet, (u64, Pixels)>,
    en_cours: bool,
}

impl Vignettes {
    /// Un autre film s'ouvre : les scènes toutes prêtes, elles, ne changent pas.
    pub fn oublier(&mut self) {
        self.faites.retain(|s, _| !matches!(s, Sujet::Scene(_)));
    }
}

/// Celles de Studio, puis celles des plugins.
fn toutes(s: &Etat) -> Vec<&ScenePrete> {
    PRETES.iter().chain(s.plugins.scenes()).collect()
}

fn empreinte(calques: &[Calque], format: Format) -> u64 {
    let mut h = DefaultHasher::new();
    format!("{calques:?}{format:?}").hash(&mut h);
    h.finish()
}

/// La scène toute prête, seule dans un film.
fn essayer(prete: &ScenePrete, format: Format) -> Option<(Projet, Id)> {
    let mut p = Projet::nouveau(format);
    let id = p.appliquer(prete.creer(format)).ok()??;
    Some((p, id))
}

impl Etat {
    /// Dessine la prochaine petite image qui manque, une à la fois, et seulement si on peut la voir.
    pub fn preparer_vignettes(&mut self) {
        let Some(t) = &self.travaux else { return };
        if self.vignettes.en_cours {
            return;
        }
        let p = self.vu();
        let a_jour = |s: Sujet, e: u64| self.vignettes.faites.get(&s).is_some_and(|v| v.0 == e);
        let scenes = || {
            let sujets = p.scenes_de_medias().into_iter().map(|s| (Sujet::Scene(s.cle()), s.id));
            sujets.map(|(s, id)| (s, empreinte(&p.contenu(id), p.format), id)).find(|(s, e, _)| !a_jour(*s, *e)).map(|(s, e, id)| (s, e, p.scene_seule(id), id))
        };
        let pretes = || toutes(self).into_iter().enumerate().find_map(|(i, x)| {
            let (seul, id) = essayer(x, p.format)?;
            let (s, e) = (Sujet::Prete(i), empreinte(&seul.contenu(id), p.format));
            (!a_jour(s, e)).then(|| (s, e, seul.scene_seule(id), id))
        });
        let modeles = || (0..MODELES.len()).find_map(|i| {
            let (seul, id) = essayer(MODELES[i].scenes.first()?, MODELES[i].format)?;
            (!a_jour(Sujet::Modele(i), 0)).then(|| (Sujet::Modele(i), 0, seul.scene_seule(id), id))
        });
        let suivante = if self.accueil {
            modeles()
        } else if self.fenetre == Some(Fenetre::Pretes) || self.page == Page::Ia && p.duree() == 0 {
            pretes().or_else(scenes)
        } else if self.page != Page::Motion {
            scenes()
        } else {
            None
        };
        let Some((sujet, e, seul, id)) = suivante else { return };
        t.a_part(move || {
            let ((debut, duree), (l, h)) = (seul.bornes(id), seul.format.taille_apercu());
            let taille = (l / 4, h / 4);
            // Un peu après le milieu : tout est arrivé, rien n'est encore parti.
            let rgba = film::Apercu::nouveau(taille).image(&seul, &film::origine(), debut + duree * 3 / 5);
            Fait::Scene(sujet, e, taille, rgba)
        });
        self.vignettes.en_cours = true;
    }

    pub fn vignette_de_scene(&mut self, sujet: Sujet, e: u64, (l, h): (u32, u32), rgba: Vec<u8>) {
        self.vignettes.en_cours = false;
        self.vignettes.faites.insert(sujet, (e, Pixels::from_rgba(l, h, rgba)));
        self.preparer_vignettes();
    }

    /// Pose une scène à la tête de lecture. Si elle y est déjà, à la suite.
    pub fn poser_scene(&mut self, id: Id) {
        self.poser_scene_a(id, place_libre(self.projet(), id, self.position));
    }

    pub fn poser_scene_a(&mut self, id: Id, debut: Images) {
        let premier = self.projet().duree() == 0;
        let Some(posee) = self.agir(Action::PoserScene { id, debut }) else { return };
        self.choisir(Some(posee));
        if premier {
            self.voir_tout();
        }
        self.amener(debut);
    }

    /// Depuis Motion : retourne au montage, là où on l'a laissé, et y pose la scène ouverte.
    pub fn poser_la_scene_ouverte(&mut self) {
        let Some(id) = self.scene else { return };
        let ou = self.motion.montage;
        self.ouvrir_page(Page::Montage);
        self.position = ou;
        self.poser_scene(id);
    }

    pub fn voir_les_pretes(&mut self) {
        self.jouer(false);
        self.ouvrir_fenetre(Fenetre::Pretes);
        self.preparer_vignettes();
    }

    /// Ajoute une scène toute prête au film. Elle va dans Médias, comme les autres.
    pub fn prendre_prete(&mut self, prete: &ScenePrete) {
        self.fenetre = None;
        let Some(id) = self.agir(prete.creer(self.projet().format)) else { return };
        if self.page == Page::Motion {
            return self.ouvrir_scene(id);
        }
        self.onglet = crate::etat::Onglet::Medias;
        self.annoncer(format!("« {} » est dans Médias. Cliquez dessus pour la poser, ou sur « Modifier » pour changer ses textes.", prete.nom));
        self.preparer_vignettes();
    }

    /// Une scène de Médias qui n'est pas dans le montage ne se choisit pas dans la timeline.
    pub fn hors_du_montage(&self, id: Id) -> bool {
        self.page != Page::Motion && self.projet().est_rangee(id)
    }
}

/// `debut`, ou la fin des copies de cette scène qui l'occupent déjà.
fn place_libre(p: &Projet, id: Id, mut debut: Images) -> Images {
    let mut prises: Vec<_> = p.copies(id).filter(|s| !s.rangee).map(|s| p.bornes(s.id)).collect();
    prises.sort_unstable();
    for (d, l) in prises {
        if (d..d + l).contains(&debut) {
            debut = d + l;
        }
    }
    debut
}

/// « 4 s, posée 2 fois ».
fn mesure(p: &Projet, id: Id) -> String {
    let duree = temps(p.bornes(id).1, false);
    match p.copies(id).filter(|s| !s.rangee).count() {
        0 => format!("{duree}, à poser"),
        1 => format!("{duree}, posée"),
        n => format!("{duree}, posée {n} fois"),
    }
}

pub fn image(s: &Etat, sujet: Sujet, l: f32, h: f32) -> El {
    let e = el().size(l, h).fill(s.theme.ecran);
    match s.vignettes.faites.get(&sujet) {
        // Une scène verticale se voit entière.
        Some((_, v)) => e.pixels_fit(v, SurfaceFit::Fit),
        None => e,
    }
}

/// Les scènes du film, sous les fichiers de Médias.
pub fn dans_medias(s: &Etat) -> El {
    let (th, p) = (&s.theme, s.projet());
    let scenes = p.scenes_de_medias();
    let c = col().w_full().gap(10.0)
        .child(mot("Scènes animées", 18.0, 700.0, th.encre))
        .child(bouton("scenes/pretes", Some(&ic::ANIMATION), "Scènes toutes prêtes").el(th, |s: &mut Etat| s.voir_les_pretes()).w_full());
    if scenes.is_empty() {
        return c.child(mot("Créez les vôtres dans la page Motion : elles arrivent ici.", 14.0, 500.0, th.attenue).wrap());
    }
    let mut grille = row().w_full().flex_wrap().gap(10.0);
    for x in scenes {
        let (id, nom) = (x.id, nom_scene(s, x.id));
        let vide = p.bornes(id).1 == 0;
        let e = col().w(TUILE).gap(3.0).pb(4.0)
            .child(image(s, Sujet::Scene(x.cle()), TUILE, 66.0))
            .child(mot(&nom, 14.0, 600.0, th.encre).max_w(TUILE).truncate())
            .child(mot(if vide { "Vide".into() } else { mesure(p, id) }, 13.0, 500.0, th.attenue).max_w(TUILE).truncate());
        let poser = appuyable(e, &format!("scene/{id}"), &format!("Poser {nom} à la tête de lecture"), !vide, th, move |s: &mut Etat| s.poser_scene(id));
        let boutons = row().gap(4.0)
            .child(bouton(&format!("scene/{id}/modifier"), None, "Modifier").aide("Ouvrir cette scène dans Motion").el(th, move |s: &mut Etat| s.ouvrir_scene(id)).w(TUILE - 42.0))
            .child(bouton(&format!("scene/{id}/supprimer"), Some(&ic::CORBEILLE), "").aide("Supprimer cette scène").el(th, move |s: &mut Etat| s.demander_supprimer_scene(id)).px(0.0).w(38.0));
        grille = grille.child(col().w(TUILE).gap(4.0).child(if vide { poser } else { attrapable(poser, Quoi::Scene(id)) }).child(boutons));
    }
    c.child(grille).child(mot("Cliquez sur une scène, ou glissez-la dans la timeline, autant de fois que vous voulez.", 14.0, 500.0, th.attenue).wrap())
}

/// Dit que cette scène a des copies, et permet de l'en séparer.
pub fn liens(s: &Etat, id: Id) -> Option<El> {
    let (th, p) = (&s.theme, s.projet());
    let n = p.copies(id).count();
    (n > 1).then(|| {
        col().w_full().gap(8.0)
            .child(mot(format!("Posée {n} fois. Modifier cette scène change toutes ses copies."), 15.0, 500.0, th.attenue).wrap())
            .child(row().child(bouton("scene/detacher", None, "Rendre indépendante").aide("Ne plus suivre les autres copies")
                .el(th, move |s: &mut Etat| {
                    s.agir(Action::DetacherScene { id });
                    // Un refus a déjà dit pourquoi.
                    if s.message.is_none() {
                        s.annoncer("Cette scène change maintenant toute seule.");
                    }
                })))
    })
}

/// Poser la scène ouverte dans Motion. En avant tant qu'elle n'est nulle part dans le film.
pub fn bouton_poser(s: &Etat, large: bool) -> Option<El> {
    let (id, p) = (s.scene?, s.projet());
    let nulle_part = p.copies(id).all(|x| x.rangee);
    let b = bouton("scene/poser", Some(&ic::FILM), if large { "Poser dans le montage" } else { "Poser" }).aide("Poser cette scène dans le montage");
    let b = if nulle_part { b.allure(Allure::Fort) } else { b };
    Some(b.actif(p.bornes(id).1 > 0).el(&s.theme, |s: &mut Etat| s.poser_la_scene_ouverte()))
}

/// La fenêtre des scènes toutes prêtes.
pub fn galerie(s: &Etat) -> El {
    let th = &s.theme;
    const L: f32 = 150.0;
    let mut grille = row().w_full().flex_wrap().gap(12.0);
    for (i, x) in toutes(s).into_iter().enumerate() {
        let prete = x.clone();
        let e = col().w(L).gap(4.0).pb(4.0)
            .child(image(s, Sujet::Prete(i), L, 84.0))
            .child(mot(&x.nom, 15.0, 600.0, th.encre).max_w(L).truncate());
        grille = grille.child(appuyable(e, &format!("prete/{i}"), &format!("Ajouter la scène {}", x.nom), true, th, move |s: &mut Etat| s.prendre_prete(&prete)));
    }
    col().w_full().gap(14.0)
        .child(mot("Choisissez une scène : elle s'ajoute à Médias. Les textes, les couleurs et les animations se changent ensuite dans Motion.", 16.0, 500.0, th.encre).wrap())
        .child(grille)
        .child(row().child(spacer()).child(bouton("pretes/fermer", None, "Fermer").el(th, |s: &mut Etat| s.fermer_fenetre())))
}

/// Le montage est vide, mais des scènes attendent : on le dit au lieu de demander une vidéo.
pub fn attendent(s: &Etat) -> bool {
    s.projet().duree() == 0 && s.projet().scenes.iter().any(|x| s.projet().bornes(x.id).1 > 0)
}

/// Dessine tout de suite les petites images, pour les captures.
pub fn dessiner_pour_la_demo(s: &mut Etat) {
    let format = s.projet().format;
    let mut tous: Vec<_> = s.vu().scenes_de_medias().into_iter().map(|x| (Sujet::Scene(x.cle()), s.vu().scene_seule(x.id), x.id)).collect();
    tous.extend(toutes(s).into_iter().enumerate().filter_map(|(i, x)| essayer(x, format).map(|(p, id)| (Sujet::Prete(i), p.scene_seule(id), id))));
    tous.extend(MODELES.iter().enumerate().filter_map(|(i, m)| essayer(m.scenes.first()?, m.format).map(|(p, id)| (Sujet::Modele(i), p.scene_seule(id), id))));
    for (sujet, p, id) in tous {
        let (l, h) = p.format.taille_apercu();
        let (l, h) = (l / 4, h / 4);
        let mut image = [0, 0, 0, 255].repeat((l * h) as usize);
        let (d, duree) = p.bornes(id);
        rendu::Moteur::nouveau(l as u16, h as u16).dessiner(&p, d + duree * 3 / 5, &mut image);
        s.vignettes.faites.insert(sujet, (0, Pixels::from_rgba(l, h, image)));
    }
}

/// Ce que l'aperçu montre pour une scène qui n'est pas dans le montage : elle seule.
pub fn seule(p: &Projet, scene: Option<Id>) -> Option<Arc<Projet>> {
    scene.filter(|id| p.est_rangee(*id)).map(|id| Arc::new(p.scene_seule(id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::Forme;

    fn etat() -> Etat {
        crate::etat::tests::dossier_d_essai();
        Etat::nouveau(Arc::default())
    }

    #[test]
    fn une_scene_va_dans_medias_puis_se_pose_autant_de_fois_qu_on_veut() {
        let mut s = etat();
        s.ouvrir_page(Page::Motion);
        s.nouvelle_scene();
        s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: s.scene, media: None });
        let (id, long) = (s.scene.unwrap(), s.projet().bornes(s.scene.unwrap()).1);
        assert!(s.projet().duree() == 0 && s.projet().est_rangee(id), "rien n'est entré dans le montage");
        assert_eq!((s.limites(), s.a_l_ecran().duree()), ((0, long), long), "elle se regarde quand même");
        s.poser_la_scene_ouverte();
        assert_eq!((s.page == Page::Montage, s.projet().duree(), s.choix), (true, long, Some(id)));
        s.position = 5;
        s.poser_scene(id);
        s.poser_scene(id);
        assert_eq!(s.projet().scenes_posees().map(|x| s.projet().bornes(x.id).0).collect::<Vec<_>>(), [0, long, 2 * long], "elles ne se cachent pas");
        assert_eq!(s.projet().scenes_de_medias().len(), 1);
        // Suppr l'enlève du montage, pas de Médias.
        for reste in [2, 1, 0] {
            let premiere = s.projet().scenes_posees().next().map(|x| x.id);
            s.choisir(premiere);
            s.supprimer();
            assert_eq!((s.projet().scenes_posees().count(), s.projet().scenes_de_medias().len(), s.choix), (reste, 1, None));
        }
        s.annuler();
        assert_eq!(s.projet().scenes_posees().count(), 1);
    }

    #[test]
    fn une_photo_choisie_dans_motion_va_dans_la_scene_ouverte() {
        let mut s = etat();
        s.ouvrir_page(Page::Motion);
        s.nouvelle_scene();
        let photo = Action::Importer { chemin: "p.png".into(), genre: projet::Genre::Image, duree: 0, a_du_son: false, bruitage: None, proportion: 1.5, calque: Some(0) };
        let id = s.importer_dans_la_scene(photo).unwrap();
        let p = s.projet();
        let c = p.calques.iter().find(|c| c.id == id).unwrap();
        assert_eq!((Some(c.scene), c.forme, p.calques.len(), p.scenes.len(), p.medias.len()), (s.scene, Forme::Image, 1, 1, 1));
        assert!(p.duree() == 0 && c.media == Some(p.medias[0].id));
        s.annuler();
        assert!(s.projet().medias.is_empty() && s.projet().calques.is_empty(), "un seul Annuler");
    }

    #[test]
    fn une_scene_prete_s_ouvre_dans_motion_ou_attend_dans_medias() {
        let mut s = etat();
        s.prendre_prete(&PRETES[0]);
        assert!(s.confort.annonce.is_some() && s.page == Page::Montage && attendent(&s));
        s.ouvrir_page(Page::Motion);
        s.prendre_prete(&PRETES[1]);
        assert_eq!(s.scene, s.projet().scenes.last().map(|x| x.id));
        assert!(s.position > 0, "on la voit une fois en place");
    }
}
