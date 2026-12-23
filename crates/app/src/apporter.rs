//! Poser dans le film ce que montre la colonne de gauche : d'un clic, ou en le glissant dans la timeline.

use crate::etat::{Etat, Page};
use crate::theme::{bouton, mot};
use projet::{Action, Genre, Id, Images, StyleFiltre, StyleTitre, Transition};
use rune::{Color, Drag, El, Phase, SurfaceFit, Tx, el};

/// Ce qu'on peut glisser. Une transition ou un filtre vide enlève ce qu'il y avait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quoi {
    Media(Id),
    Scene(Id),
    Titre(StyleTitre),
    /// Une forme ou un autocollant tout prêt, par son rang.
    Element(usize),
    Transition(Option<Transition>),
    Filtre(Option<StyleFiltre>),
}

/// Ce que la souris tient, entre le panneau de gauche et la timeline.
#[derive(Clone, Copy)]
pub struct Apporte {
    quoi: Quoi,
    /// La souris, dans la fenêtre.
    souris: [f32; 2],
    /// Moment du film où il tomberait, et le clip visé s'il en faut un. `None` : nulle part.
    ou: Option<(Images, Option<Id>)>,
}

impl Etat {
    fn est_un_son(&self, media: Id) -> bool {
        self.projet().media(media).is_some_and(|m| m.genre == Genre::Son)
    }

    /// Pose ce fichier à cette image, le choisit et le montre dans la timeline.
    pub fn poser_a(&mut self, media: Id, image: Images) {
        let id = self.agir(if self.est_un_son(media) {
            Action::Poser { media, debut: image, piste: self.projet().piste_du_son(media) }
        } else {
            Action::Inserer { media, image }
        });
        self.montrer_l_arrivee(id);
    }

    pub fn montrer_l_arrivee(&mut self, id: Option<Id>) {
        self.choisir(id);
        // Sur la page Motion, la timeline ne montre que la scène.
        if self.page != Page::Motion && let Some((debut, ..)) = id.and_then(|id| self.mesures(id)) {
            self.amener(debut);
        }
    }

    /// Il se pose n'importe où, pas seulement entre deux clips ou sur l'un d'eux.
    fn va_partout(&self, quoi: Quoi) -> bool {
        match quoi {
            Quoi::Media(m) => self.est_un_son(m),
            Quoi::Transition(_) | Quoi::Filtre(_) => false,
            Quoi::Scene(_) | Quoi::Titre(_) | Quoi::Element(_) => true,
        }
    }

    /// Où il tomberait si on le lâchait ici.
    fn viser(&self, quoi: Quoi, x: f32) -> Option<(Images, Option<Id>)> {
        let (t, p) = (self.image_a(x.max(0.0)), self.projet());
        match quoi {
            _ if self.va_partout(quoi) => {
                let colle = self.repere_pres(t, self.reperes(None).into_iter().chain([self.position]));
                Some((colle.unwrap_or(t), None))
            }
            Quoi::Transition(_) => {
                let id = self.jointure_pres(t)?;
                Some((p.place_du_clip(id)?.debut, Some(id)))
            }
            Quoi::Filtre(_) => p.places_a(t).last().map(|x| (x.debut, Some(x.clip.id))),
            _ => {
                let joints = p.clips_places().map(|(d, _)| d).chain([p.fin_des_clips()]);
                Some((joints.min_by_key(|j| j.abs_diff(t)).unwrap_or(0), None))
            }
        }
    }

    fn deposer(&mut self, quoi: Quoi, image: Images, clip: Option<Id>) {
        match quoi {
            Quoi::Media(m) => self.poser_a(m, image),
            Quoi::Scene(id) => self.poser_scene_a(id, image),
            Quoi::Titre(style) => self.ajouter_titre_a(style, image),
            Quoi::Element(i) => self.ajouter_element(i, image),
            Quoi::Transition(t) => self.poser_transition(t, clip),
            Quoi::Filtre(f) => self.poser_filtre(f, clip),
        }
    }

    fn apporter(&mut self, quoi: Quoi, d: &Drag, tx: &mut Tx) {
        let souris = d.window_point();
        let dedans = souris[1] >= self.haut_frise;
        match d.phase {
            Phase::Down => {}
            // Un clic qui tremble reste un clic.
            Phase::Move if self.apporte.is_none() && d.dx.hypot(d.dy) <= 6.0 => {}
            Phase::Move => {
                if dedans && souris[0] >= self.gauche_frise {
                    self.defiler_au_bord(d, tx);
                }
                let ou = if dedans { self.viser(quoi, souris[0] - self.gauche_frise) } else { None };
                self.guide = ou.filter(|_| self.va_partout(quoi)).map(|o| o.0);
                self.apporte = Some(Apporte { quoi, souris, ou });
            }
            Phase::Up => {
                self.guide = None;
                let Some(a) = self.apporte.take().filter(|_| !d.cancelled()) else { return };
                match a.ou {
                    Some((image, clip)) => self.deposer(quoi, image, clip),
                    None if dedans && matches!(quoi, Quoi::Transition(_)) => self.dire("Une transition se met entre deux clips : il en faut au moins deux dans le film."),
                    None => {}
                }
            }
        }
    }

    /// Où montrer le trait d'insertion d'une vidéo, d'une photo ou d'une transition qu'on apporte.
    pub fn trait_d_arrivee(&self) -> Option<Images> {
        let a = self.apporte.filter(|a| !self.va_partout(a.quoi) && !matches!(a.quoi, Quoi::Filtre(_)))?;
        a.ou.map(|o| o.0)
    }

    /// Début et durée du clip qui recevrait le filtre qu'on apporte.
    pub fn clip_vise(&self) -> Option<(Images, Images)> {
        let a = self.apporte.filter(|a| matches!(a.quoi, Quoi::Filtre(_)))?;
        self.projet().place_du_clip(a.ou?.1?).map(|p| (p.debut, p.clip.duree))
    }
}

/// Rend une tuile du panneau de gauche attrapable. Un simple clic garde son effet.
pub fn attrapable(e: El, quoi: Quoi) -> El {
    e.on_drag(move |s: &mut Etat, d: &mut Drag, tx: &mut Tx| s.apporter(quoi, d, tx))
}

pub fn bouton_ici(s: &Etat, media: Id, large: f32) -> El {
    bouton(&format!("media/{media}/ici"), None, "Poser ici").aide("Poser ce fichier à la barre de lecture")
        .el(&s.theme, move |s: &mut Etat| s.poser_a(media, s.position)).w(large)
}

/// La vignette qui suit la souris, à côté : le trait d'insertion reste visible.
pub fn fantome(s: &Etat) -> Option<El> {
    const L: f32 = 80.0;
    const H: f32 = 45.0;
    let (th, a) = (&s.theme, s.apporte?);
    let image = match a.quoi {
        Quoi::Media(id) => {
            let m = s.projet().media(id)?;
            let e = el().size(L, H).fill(if m.genre == Genre::Son { th.son } else { th.bouton });
            match s.fichiers.get(&m.chemin).and_then(|f| f.vignettes.first()) {
                Some(v) => e.pixels_fit(v, SurfaceFit::Fill),
                None => e,
            }
        }
        Quoi::Scene(id) => {
            let cle = s.projet().scenes.iter().find(|x| x.id == id)?.cle();
            crate::scenes::image(s, crate::scenes::Sujet::Scene(cle), L, H)
        }
        Quoi::Titre(_) => el().size(L, H).center().fill(Color::srgb(0x17181c)).child(mot("Titre", 18.0, 700.0, Color::srgb(0xffffff))),
        quoi => crate::elements::image(s, quoi, (L, H)),
    };
    let cadre = el().absolute(0.0, 0.0).size(L, H).border(3.0, th.cadre);
    Some(el().absolute(a.souris[0] + 10.0, a.souris[1] + 10.0).size(L, H).opacity(0.85).child(image).child(cadre))
}

/// Pour les captures : un morceau tenu au-dessus de la timeline.
pub fn demo(s: &mut Etat, quoi: Quoi, image: Images) {
    let ou = s.viser(quoi, s.x(image));
    s.guide = ou.filter(|_| s.va_partout(quoi)).map(|o| o.0);
    s.apporte = Some(Apporte { quoi, souris: [180.0 + s.x(image), 640.0], ou });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::tests::dossier_d_essai;
    use projet::Piste;
    use std::sync::Arc;

    #[test]
    fn un_fichier_se_pose_a_la_barre_ou_entre_deux_clips() {
        dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        for (genre, duree) in [(Genre::Video, 100), (Genre::Video, 200), (Genre::Son, 50)] {
            s.agir(Action::Importer { chemin: "x".into(), genre, duree, a_du_son: true, bruitage: None, proportion: 0.0, calque: None });
        }
        (s.echelle, s.aimant) = (1.0, true);
        let (video, son) = (s.projet().medias[0].id, s.projet().medias[2].id);
        assert_eq!([0.0, 45.0, 60.0, 150.0, 900.0].map(|x| s.viser(Quoi::Media(video), x).unwrap().0), [0, 0, 100, 100, 300]);
        assert_eq!([60.0, 97.0].map(|x| s.viser(Quoi::Media(son), x).unwrap().0), [60, 100], "un son va partout, et se colle");
        s.position = 40;
        s.poser_a(video, s.position);
        assert_eq!(s.projet().clips.iter().map(|c| c.duree).collect::<Vec<_>>(), [40, 100, 60, 200]);
        assert_eq!(s.choix, Some(s.projet().clips[1].id));
        s.annuler();
        assert_eq!(s.projet().clips.len(), 2, "une seule annulation");
        s.poser_a(son, 60);
        assert_eq!(s.projet().musiques.last().map(|m| (m.debut, m.piste)), Some((60, Piste::Musique)));
    }

    #[test]
    fn chaque_chose_glissee_tombe_a_sa_place() {
        dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        for duree in [100, 200, 300] {
            s.agir(Action::Importer { chemin: "x".into(), genre: Genre::Video, duree, a_du_son: true, bruitage: None, proportion: 0.0, calque: None });
        }
        (s.echelle, s.aimant) = (1.0, true);
        let ids: Vec<_> = s.projet().clips.iter().map(|c| c.id).collect();
        let lacher = |s: &mut Etat, quoi, x| {
            let (image, clip) = s.viser(quoi, x).unwrap();
            s.deposer(quoi, image, clip);
            image
        };
        assert_eq!(lacher(&mut s, Quoi::Titre(StyleTitre::Simple), 97.0), 100, "collé au bord du clip");
        assert_eq!((s.projet().titres[0].debut, s.position), (100, 124));
        assert_eq!(lacher(&mut s, Quoi::Element(0), 150.0), 150);
        assert_eq!(s.calque_choisi().map(|c| c.debut), Some(150));
        let scene = s.agir(serde_json::from_str(r#"{"action":"creer_scene","nom":"a","calques":[{"forme":"rond","duree":60}]}"#).unwrap()).unwrap();
        lacher(&mut s, Quoi::Scene(scene), 400.0);
        assert_eq!(s.projet().bornes(scene).0, 400);
        lacher(&mut s, Quoi::Filtre(Some(StyleFiltre::Chaud)), 500.0);
        assert_eq!(s.projet().clips.iter().map(|c| c.filtre.is_some()).collect::<Vec<_>>(), [false, false, true]);
        assert!(s.viser(Quoi::Filtre(None), 900.0).is_none(), "après la fin, il n'y a pas de clip");
        assert_eq!(lacher(&mut s, Quoi::Transition(Some(Transition::Glisse)), 260.0), 300);
        assert_eq!((s.choix, s.projet().clips[2].transition), (Some(ids[2]), Transition::Glisse));
    }
}
