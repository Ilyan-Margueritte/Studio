//! Poser un fichier dans le film : à la barre de lecture d'un clic, ou en le glissant dans la timeline.

use crate::etat::{Etat, Page};
use crate::theme::bouton;
use projet::{Action, Genre, Id, Images};
use rune::{Drag, El, Phase, SurfaceFit, Tx, el};

/// Un fichier tenu à la souris, entre le panneau de gauche et la timeline.
#[derive(Clone, Copy)]
pub struct Apporte {
    media: Id,
    /// La souris, dans la fenêtre.
    souris: [f32; 2],
    /// Moment du film où il tomberait. `None` hors de la timeline.
    ou: Option<Images>,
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

    /// Où tomberait ce fichier si on le lâchait ici : entre deux clips, ou n'importe où pour un son.
    fn viser(&self, media: Id, x: f32) -> Images {
        let t = self.image_a(x.max(0.0));
        if self.est_un_son(media) {
            return self.repere_pres(t, self.reperes(None).into_iter().chain([self.position])).unwrap_or(t);
        }
        let joints = self.projet().clips_places().map(|(d, _)| d).chain([self.projet().fin_des_clips()]);
        joints.min_by_key(|j| j.abs_diff(t)).unwrap_or(0)
    }

    fn apporter(&mut self, media: Id, d: &Drag, tx: &mut Tx) {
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
                let ou = dedans.then(|| self.viser(media, souris[0] - self.gauche_frise));
                self.guide = ou.filter(|_| self.est_un_son(media));
                self.apporte = Some(Apporte { media, souris, ou });
            }
            Phase::Up => {
                self.guide = None;
                if let Some(image) = self.apporte.take().and_then(|a| a.ou).filter(|_| !d.cancelled()) {
                    self.poser_a(media, image);
                }
            }
        }
    }

    /// Où montrer le trait d'insertion d'une vidéo ou d'une photo qu'on apporte.
    pub fn trait_d_arrivee(&self) -> Option<Images> {
        self.apporte.filter(|a| !self.est_un_son(a.media))?.ou
    }
}

/// Rend un fichier du panneau de gauche attrapable. Un simple clic garde son effet.
pub fn attrapable(e: El, media: Id) -> El {
    e.on_drag(move |s: &mut Etat, d: &mut Drag, tx: &mut Tx| s.apporter(media, d, tx))
}

pub fn bouton_ici(s: &Etat, media: Id, large: f32) -> El {
    bouton(&format!("media/{media}/ici"), None, "Poser ici").aide("Poser ce fichier à la barre de lecture")
        .el(&s.theme, move |s: &mut Etat| s.poser_a(media, s.position)).w(large)
}

/// La vignette qui suit la souris, à côté : le trait d'insertion reste visible.
pub fn fantome(s: &Etat) -> Option<El> {
    let (th, a) = (&s.theme, s.apporte?);
    let m = s.projet().media(a.media)?;
    let mut e = el().absolute(a.souris[0] + 10.0, a.souris[1] + 10.0).size(80.0, 45.0)
        .fill(if m.genre == Genre::Son { th.son } else { th.bouton });
    if let Some(v) = s.fichiers.get(&m.chemin).and_then(|f| f.vignettes.first()) {
        e = e.pixels_fit(v, SurfaceFit::Fill);
    }
    Some(e.border(3.0, th.cadre).opacity(0.85))
}

/// Pour les captures : un fichier tenu au-dessus de la timeline.
pub fn demo(s: &mut Etat, rang: usize, image: Images) {
    let media = s.projet().medias[rang].id;
    let souris = [180.0 + s.x(image), 640.0];
    let ou = Some(s.viser(media, s.x(image)));
    s.guide = ou.filter(|_| s.est_un_son(media));
    s.apporte = Some(Apporte { media, souris, ou });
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
        assert_eq!([0.0, 45.0, 60.0, 150.0, 900.0].map(|x| s.viser(video, x)), [0, 0, 100, 100, 300]);
        assert_eq!([60.0, 97.0].map(|x| s.viser(son, x)), [60, 100], "un son va partout, et se colle");
        s.position = 40;
        s.poser_a(video, s.position);
        assert_eq!(s.projet().clips.iter().map(|c| c.duree).collect::<Vec<_>>(), [40, 100, 60, 200]);
        assert_eq!(s.choix, Some(s.projet().clips[1].id));
        s.annuler();
        assert_eq!(s.projet().clips.len(), 2, "une seule annulation");
        s.poser_a(son, 60);
        assert_eq!(s.projet().musiques.last().map(|m| (m.debut, m.piste)), Some((60, Piste::Musique)));
    }
}
