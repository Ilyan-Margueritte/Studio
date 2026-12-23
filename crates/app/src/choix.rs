//! Plusieurs éléments à la fois : les choisir, les déplacer, les copier et les coller.

use crate::etat::{Etat, Glisse, Page, Prise};
use projet::{Action, Id, Images, Projet};
use std::sync::Arc;

impl Etat {
    pub fn est_choisi(&self, id: Id) -> bool {
        self.choix == Some(id) || self.aussi.contains(&id)
    }

    pub fn choisis(&self) -> impl Iterator<Item = Id> + '_ {
        self.choix.into_iter().chain(self.aussi.iter().copied())
    }

    /// Clic sur un élément. Avec `ajoute`, il rejoint les autres ou les quitte.
    pub fn prendre(&mut self, id: Id, ajoute: bool) {
        let mut tous: Vec<_> = self.choisis().filter(|x| *x != id).collect();
        match (self.est_choisi(id), ajoute) {
            // Il passe en tête du groupe : on peut tirer tout le groupe par lui.
            (true, false) | (false, true) => {
                self.choisir(Some(id));
                self.aussi = tous;
            }
            (true, true) => {
                let tete = if tous.is_empty() { None } else { Some(tous.remove(0)) };
                self.choisir(tete);
                self.aussi = tous;
            }
            (false, false) => self.choisir(Some(id)),
        }
    }

    /// Ne garde du groupe que ce qui est encore dans le film.
    pub fn oublier_les_disparus(&mut self) {
        let mut aussi = std::mem::take(&mut self.aussi);
        aussi.retain(|id| self.choix.is_some() && self.existe(*id) && !self.hors_du_montage(*id));
        self.aussi = aussi;
    }

    /// Fait tout, ou rien. S'annule en une fois.
    pub fn agir_tous(&mut self, actions: Vec<Action>) {
        if !actions.is_empty() {
            let r = self.film.lot(actions);
            self.apres(r, false);
        }
    }

    fn est_un_clip(&self, id: Id) -> bool {
        self.projet().clips.iter().any(|c| c.id == id)
    }

    /// Début du premier élément tenu qui se place librement. Un clip suit la file : il ne compte que seul.
    pub fn premier_tenu(&self, id: Id) -> Option<Images> {
        let libres = self.choisis().filter(|x| !self.est_un_clip(*x));
        libres.chain((!self.est_choisi(id)).then_some(id)).filter_map(|x| self.mesures(x)).map(|m| m.0).min()
    }

    /// L'ordre des clips si on lâchait ici, et l'image du film où ils se glisseraient.
    fn insertion(&self, g: Glisse) -> Option<(Vec<Id>, Images)> {
        // Le clip tenu mène ; sinon, le premier des clips choisis.
        let mene = if self.est_un_clip(g.id) { g.id } else { self.projet().clips.iter().map(|c| c.id).find(|c| self.est_choisi(*c))? };
        let (debut, duree, ..) = self.mesures(mene)?;
        let milieu = (i64::from(debut) + g.ecart).max(0) as Images + duree / 2;
        let bouge = |id: Id| id == mene || self.est_choisi(id);
        let autres: Vec<_> = self.projet().clips_places().filter(|(_, c)| !bouge(c.id)).map(|(d, c)| (d, c.duree, c.id)).collect();
        let rang = autres.iter().filter(|(d, l, _)| d + l / 2 < milieu).count();
        let mut ordre: Vec<_> = autres.iter().map(|x| x.2).collect();
        ordre.splice(rang..rang, self.projet().clips.iter().map(|c| c.id).filter(|id| bouge(*id)));
        if self.projet().clips.iter().map(|c| c.id).eq(ordre.iter().copied()) {
            return None;
        }
        // Juste après le voisin de gauche, là où on le voit.
        let ici = rang.checked_sub(1).map_or(0, |i| autres[i].0 + autres[i].1);
        Some((ordre, ici))
    }

    /// Où montrer le trait d'insertion pendant qu'on déplace un clip.
    pub fn trait_d_insertion(&self) -> Option<Images> {
        self.insertion(self.glisse.filter(|g| g.prise == Prise::Milieu && g.ecart != 0)?).map(|x| x.1)
    }

    /// La souris lâche ce qu'elle déplaçait.
    pub fn deplacer_tenus(&mut self, g: Glisse) {
        let mut actions = vec![];
        if let Some((ordre, _)) = self.insertion(g) {
            let tenus: Vec<_> = ordre.iter().enumerate().filter(|(_, id)| **id == g.id || self.est_choisi(**id)).collect();
            // Un seul : lui seul bouge. Plusieurs : rangés un par un depuis le début, ils finissent dans cet ordre.
            match tenus[..] {
                [(rang, id)] => actions.push(Action::DeplacerClip { id: *id, rang }),
                _ => actions.extend(ordre.iter().enumerate().map(|(rang, id)| Action::DeplacerClip { id: *id, rang })),
            }
        }
        let tenus: Vec<_> = self.choisis().chain((!self.est_choisi(g.id)).then_some(g.id)).collect();
        // Où seront les clips une fois rangés.
        let mut apres = self.projet().clone();
        for a in &actions {
            // Un refus sera dit par `agir_tous`.
            let _ = apres.appliquer(a.clone());
        }
        // Les clips tenus : début et durée avant, début après.
        let portes: Vec<_> = self.projet().clips_places()
            .filter(|(_, c)| tenus.contains(&c.id))
            .filter_map(|(d, c)| Some((d, c.duree, apres.clips_places().find(|x| x.1.id == c.id)?.0)))
            .collect();
        actions.extend(tenus.iter().filter(|id| !self.est_un_clip(**id)).filter_map(|&id| {
            let ici = self.mesures(id)?.0;
            // Posé sur un clip tenu, il reste sur la même image de ce clip.
            let debut = match portes.iter().rfind(|(d, l, _)| (*d..d + l).contains(&ici)) {
                Some((d, _, n)) => n + (ici - d),
                None => (i64::from(ici) + g.ecart).max(0) as Images,
            };
            Some(Action::Deplacer { id, debut })
        }));
        self.agir_tous(actions);
    }

    /// Le film tel qu'il serait si on lâchait le bord tenu, et l'image de ce bord.
    pub fn image_du_bord(&self) -> Option<(Arc<Projet>, Images)> {
        let g = self.glisse.filter(|g| g.prise != Prise::Milieu)?;
        let (debut, duree, .., true) = self.mesures(g.id)? else { return None };
        let plus = |a: Images, e: i64| (i64::from(a) + e).max(0) as Images;
        let mut film = Arc::unwrap_or_clone(self.a_l_ecran());
        let (depuis, duree, image) = if g.prise == Prise::Gauche {
            (self.depuis_decale(g.id, g.ecart), plus(duree, -g.ecart), debut)
        } else {
            let duree = plus(duree, g.ecart);
            (self.depuis_decale(g.id, 0), duree, (debut + duree).saturating_sub(1))
        };
        film.appliquer(Action::Rogner { id: g.id, depuis, duree }).ok()?;
        // Un fondu enchaîné montrerait l'autre clip à la place du bord tenu.
        let mele = film.clips.iter().position(|c| c.id == g.id).map(|i| if g.prise == Prise::Gauche { i } else { i + 1 });
        let Some(c) = mele.and_then(|i| film.clips.get_mut(i)).filter(|c| c.enchaine > 0) else { return Some((Arc::new(film), image)) };
        c.enchaine = 0;
        let (debut, c) = film.clips_places().find(|(_, c)| c.id == g.id)?;
        let image = if g.prise == Prise::Gauche { debut } else { debut + c.duree - 1 };
        Some((Arc::new(film), image))
    }

    // ---- copier et coller

    /// Rend faux s'il n'y avait rien à copier.
    pub fn copier(&mut self) -> bool {
        let ids: Vec<_> = self.choisis().collect();
        if ids.is_empty() {
            return false;
        }
        self.presse = Some(self.projet().copier(&ids));
        true
    }

    /// Couper, au sens de Ctrl+X.
    pub fn emporter(&mut self) -> bool {
        let oui = self.copier();
        if oui {
            self.supprimer();
        }
        oui
    }

    pub fn coller(&mut self) {
        let Some(m) = self.presse.clone() else {
            return self.dire("Choisissez d'abord un élément, puis Ctrl+C pour le copier.");
        };
        self.coller_a(m, self.position);
    }

    pub fn dupliquer_tous(&mut self) {
        let ids: Vec<_> = self.choisis().collect();
        let m = self.projet().copier(&ids);
        // Des calques se posent par-dessus ; le reste vient à la suite.
        let fin = ids.iter().filter_map(|id| self.mesures(*id)).map(|m| m.0 + m.1).max().unwrap_or(0);
        let image = if self.page == Page::Motion { m.debut } else { fin };
        self.coller_a(m, image);
    }

    fn coller_a(&mut self, morceaux: projet::Morceaux, image: Images) {
        let motion = self.page == Page::Motion;
        if motion && !(morceaux.clips.is_empty() && morceaux.titres.is_empty() && morceaux.musiques.is_empty() && morceaux.scenes.is_empty()) {
            return self.dire("Ces éléments se collent dans le montage.");
        }
        if motion && self.scene.is_none() {
            self.nouvelle_scene();
        }
        let scene = self.scene.filter(|_| motion);
        let Some(premier) = self.agir(Action::Coller { morceaux, image, scene }) else { return };
        let p = self.projet();
        let mut neufs: Vec<_> = if motion {
            p.calques.iter().filter(|c| Some(c.scene) == scene).map(|c| c.id).collect()
        } else {
            (p.clips.iter().map(|c| c.id)).chain(p.titres.iter().map(|t| t.id)).chain(p.musiques.iter().map(|m| m.id)).chain(p.scenes_posees().map(|s| s.id)).collect()
        };
        neufs.retain(|id| *id >= premier);
        if neufs.is_empty() {
            // Un calque collé dans une scène du montage : c'est elle qu'on montre.
            neufs.extend(self.projet().calques.iter().find(|c| c.id >= premier).map(|c| c.scene));
        }
        if neufs.is_empty() {
            return;
        }
        let tete = neufs.remove(0);
        self.choisir(Some(tete));
        self.aussi = neufs;
        if let Some((debut, ..)) = self.mesures(tete) {
            self.amener(debut);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::tests::dossier_d_essai;
    use projet::{Forme, Genre, StyleTitre};

    /// Trois clips de 100, 200 et 300 images, et deux titres à 50 et 400.
    fn etat() -> (Etat, Vec<Id>, Vec<Id>) {
        dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        for duree in [100, 200, 300] {
            s.agir(Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree, a_du_son: true, bruitage: None, proportion: 0.0, calque: None });
        }
        for debut in [50, 400] {
            s.agir(Action::AjouterTitre { debut, texte: "a".into(), style: StyleTitre::Simple });
        }
        s.aimant = false;
        s.echelle = 1.0;
        let (c, t) = (s.projet().clips.iter().map(|c| c.id).collect(), s.projet().titres.iter().map(|t| t.id).collect());
        (s, c, t)
    }

    fn tirer(s: &mut Etat, id: Id, prise: Prise, images: f32) {
        s.glisse = Some(Glisse { id, prise, ecart: 0 });
        s.glisser(images);
    }

    #[test]
    fn un_groupe_bouge_se_supprime_et_s_annule_en_une_fois() {
        let (mut s, c, t) = etat();
        s.prendre(t[0], false);
        s.prendre(t[1], true);
        s.prendre(c[0], true);
        s.prendre(c[0], true);
        assert_eq!(s.choisis().collect::<Vec<_>>(), [t[1], t[0]], "un second clic avec Ctrl retire");
        // Le plus à gauche arrête tout le groupe au début du film.
        tirer(&mut s, t[1], Prise::Milieu, -80.0);
        assert_eq!(s.place(t[0], 50, 90).0, 0);
        s.lacher(false);
        assert_eq!(s.projet().titres.iter().map(|t| t.debut).collect::<Vec<_>>(), [0, 350]);
        assert_eq!(s.choisis().count(), 2, "ils restent choisis");
        s.annuler();
        assert_eq!(s.projet().titres[1].debut, 400);
        s.supprimer();
        assert!(s.projet().titres.is_empty() && s.choix.is_none() && s.aussi.is_empty());
        s.annuler();
        assert_eq!(s.projet().titres.len(), 2);
    }

    #[test]
    fn le_trait_montre_ou_tombe_le_clip() {
        let (mut s, c, _) = etat();
        s.prendre(c[0], false);
        tirer(&mut s, c[0], Prise::Milieu, 20.0);
        assert_eq!(s.trait_d_insertion(), None, "il ne changerait pas de place");
        tirer(&mut s, c[0], Prise::Milieu, 200.0);
        assert_eq!(s.trait_d_insertion(), Some(300));
        s.lacher(false);
        assert_eq!(s.projet().clips.iter().map(|x| x.id).collect::<Vec<_>>(), [c[1], c[0], c[2]]);
        // Deux clips ensemble gardent leur ordre.
        s.prendre(c[1], false);
        s.prendre(c[0], true);
        tirer(&mut s, c[0], Prise::Milieu, 400.0);
        s.lacher(false);
        assert_eq!(s.projet().clips.iter().map(|x| x.id).collect::<Vec<_>>(), [c[2], c[1], c[0]]);
    }

    #[test]
    fn un_clip_rogne_au_debut_se_rallonge() {
        let (mut s, c, _) = etat();
        // Le premier commence à 0, le second à 40 : moins que ce qu'on leur a enlevé.
        for (rang, enleve) in [(0, 60), (1, 60)] {
            for ecart in [enleve, -500] {
                s.prendre(c[rang], false);
                tirer(&mut s, c[rang], Prise::Gauche, ecart as f32);
                s.lacher(false);
                let x = &s.projet().clips[rang];
                assert_eq!((x.depuis, x.duree), if ecart > 0 { (60, [100, 200][rang] - 60) } else { (0, [100, 200][rang]) });
            }
        }
    }

    #[test]
    fn un_clip_et_son_titre_tires_ensemble_restent_ensemble() {
        for suit in [true, false] {
            let (mut s, c, t) = etat();
            s.agir(Action::Suivre { oui: suit });
            // Le premier titre est à l'image 50 du premier clip, le second sur le troisième.
            s.prendre(c[0], false);
            s.prendre(t[0], true);
            tirer(&mut s, c[0], Prise::Milieu, 20.0);
            s.lacher(false);
            assert_eq!(s.projet().titres[0].debut, 50, "le clip n'a pas changé de place : lui non plus");
            tirer(&mut s, c[0], Prise::Milieu, 600.0);
            s.lacher(false);
            assert_eq!(s.projet().clips.iter().map(|x| x.id).collect::<Vec<_>>(), [c[1], c[2], c[0]]);
            assert_eq!(s.projet().titres[0].debut, 550, "tout suit : {suit}");
        }
    }

    #[test]
    fn la_vue_reste_sur_ce_qu_on_pose_apres_la_fin() {
        let (mut s, _, t) = etat();
        s.largeur.set(400.0);
        s.prendre(t[1], false);
        tirer(&mut s, t[1], Prise::Milieu, 2000.0);
        s.faire_defiler(5000.0);
        s.lacher(false);
        assert!((0.0..400.0).contains(&s.x(2400)), "le titre posé est en vue : {}", s.x(2400));
    }

    #[test]
    fn l_apercu_montre_le_bord_tire() {
        let (mut s, c, _) = etat();
        s.prendre(c[1], false);
        tirer(&mut s, c[1], Prise::Gauche, 30.0);
        let (film, image) = s.image_du_bord().unwrap();
        assert_eq!((film.clips[1].depuis, film.clips[1].duree, image), (30, 170, 100));
        tirer(&mut s, c[1], Prise::Droite, -50.0);
        let (film, image) = s.image_du_bord().unwrap();
        assert_eq!((film.clips[1].duree, image), (150, 249));
        s.lacher(true);
        assert_eq!((s.projet().clips[1].duree, s.image_du_bord().is_none()), (200, true));
        // Pris dans un fondu enchaîné, le bord se montre seul.
        s.agir(Action::Enchainer { id: c[1], duree: 30 });
        s.agir(Action::Enchainer { id: c[2], duree: 30 });
        for (prise, attendue) in [(Prise::Gauche, 100), (Prise::Droite, 269)] {
            tirer(&mut s, c[1], prise, 0.0);
            let (film, image) = s.image_du_bord().unwrap();
            let vus: Vec<_> = film.places_a(image).map(|p| p.clip.id).collect();
            assert_eq!((image, vus), (attendue, vec![c[1]]));
            s.lacher(true);
        }
    }

    #[test]
    fn couper_puis_coller_choisit_ce_qui_arrive() {
        let (mut s, c, t) = etat();
        s.coller();
        assert!(s.message.is_some(), "rien n'est copié");
        s.prendre(c[1], false);
        s.prendre(t[1], true);
        assert!(s.emporter());
        assert_eq!((s.projet().clips.len(), s.projet().titres.len()), (2, 1));
        s.position = 0;
        s.coller();
        assert_eq!(s.projet().clips.iter().map(|c| c.duree).collect::<Vec<_>>(), [200, 100, 300]);
        assert_eq!((s.projet().titres[1].debut, s.choisis().count()), (300, 2));
        s.dupliquer();
        assert_eq!((s.projet().clips.len(), s.projet().titres.len()), (4, 3));
        s.annuler();
        assert_eq!((s.projet().clips.len(), s.projet().titres.len()), (3, 2));
    }

    #[test]
    fn un_calque_se_colle_dans_la_scene_ouverte_et_les_fleches_le_poussent() {
        let (mut s, ..) = etat();
        s.ouvrir_page(Page::Motion);
        let id = s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None }).unwrap();
        s.scene = s.projet().scenes.first().map(|x| x.id);
        s.prendre(id, false);
        s.copier();
        s.nouvelle_scene();
        s.coller();
        let c = s.calque_choisi().unwrap();
        assert_eq!((Some(c.scene), c.debut), (s.scene, s.position));
        let x = c.x.base;
        s.pousser(1.0, 0.0, false);
        s.pousser(1.0, 0.0, true);
        assert!((s.calque_choisi().unwrap().x.base - x - 0.0275).abs() < 1e-9);
        s.annuler();
        assert_eq!(s.calque_choisi().unwrap().x.base, x, "des pas qui se suivent s'annulent ensemble");
    }
}
