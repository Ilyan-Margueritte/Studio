//! Se balader dans les deux timelines : défiler, zoomer, garder la barre de lecture en vue.

use crate::etat::{Etat, Page};
use projet::Images;
use rune::{Cursor, Drag, El, Phase, PointerButton, ScrollPos, ScrollSpec, Tx, WheelEvent, col, el};
use std::time::Duration;

const ECHELLES: (f32, f32) = (0.02, 12.0);
/// Hauteur de la barre de défilement.
pub const BARRE: f32 = 16.0;
/// À cette distance d'un bord, ce qu'on tient fait défiler la timeline.
const BORD: f32 = 28.0;
const TIC: Duration = Duration::from_millis(30);

impl Etat {
    /// Images à parcourir. Hors de Motion, une musique peut dépasser la fin du film.
    fn longueur(&self) -> Images {
        let (debut, mut fin) = self.limites();
        if self.page != Page::Motion {
            fin = self.projet().musiques.iter().map(|m| m.debut + m.duree).fold(fin, Images::max);
        }
        self.fin_tenue().map_or(fin, |f| fin.max(f)).saturating_sub(debut)
    }

    /// Le plus loin qu'on peut défiler : la fin, et un peu de vide après.
    pub fn defile_max(&self) -> f32 {
        let l = self.largeur.get();
        let cache = self.longueur() as f32 * self.echelle - l;
        // Ce qu'on tient peut aller au-delà de la fin.
        let vide = if self.fin_tenue().is_some() { l / 4.0 } else { cache.clamp(0.0, l / 4.0) };
        (cache + vide).max(0.0)
    }

    fn defiler_a(&mut self, points: f32) {
        self.defile = points.clamp(0.0, self.defile_max());
        self.tout = false;
    }

    pub fn faire_defiler(&mut self, points: f32) {
        self.defiler_a(self.defile + points);
    }

    /// Ramène la vue sur le film quand il vient de raccourcir.
    pub fn recadrer(&mut self) {
        self.defile = self.defile.clamp(0.0, self.defile_max());
    }

    /// Zoome autour de la barre de lecture, ou du milieu si on ne la voit pas.
    pub fn zoomer(&mut self, fois: f32) {
        let x = if self.tete_visible() { self.x(self.position) } else { self.largeur.get() / 2.0 };
        self.zoomer_sur(fois, x);
    }

    /// Zoome sans bouger ce qui est à `x` points du bord gauche.
    fn zoomer_sur(&mut self, fois: f32, x: f32) {
        let sous = (x + self.defile) / self.echelle;
        self.echelle = (self.echelle * fois).clamp(ECHELLES.0, ECHELLES.1);
        self.defiler_a(sous * self.echelle - x);
    }

    pub fn voir_tout(&mut self) {
        let (debut, fin) = self.limites();
        let duree = (fin - debut).max(if self.page == Page::Motion { 60 } else { 300 }) as f32;
        self.echelle = (self.largeur.get() * 0.92 / duree).clamp(ECHELLES.0, ECHELLES.1);
        (self.defile, self.tout) = (0.0, true);
    }

    /// La place des pistes dans la fenêtre vient d'être mesurée. Rend vrai si elle a changé.
    fn mesurer_frise(&mut self, x: f32, l: f32) -> bool {
        let l = l.max(100.0);
        if (self.gauche_frise, self.largeur.get()) == (x, l) {
            return false;
        }
        self.gauche_frise = x;
        self.largeur.set(l);
        if self.tout { self.voir_tout() } else { self.recadrer() }
        true
    }

    pub fn tete_visible(&self) -> bool {
        self.en_vue(self.position)
    }

    fn en_vue(&self, t: Images) -> bool {
        (-1.0..=self.largeur.get() + 1.0).contains(&self.x(t))
    }

    /// Défile jusqu'à ce moment s'il est hors de la vue. Rend vrai si la vue a bougé.
    pub fn amener(&mut self, t: Images) -> bool {
        if self.en_vue(t) {
            return false;
        }
        let (x, l, avant) = (self.x(t), self.largeur.get(), self.defile);
        // En avançant, il reste de la place devant ; en reculant, derrière.
        self.defile += x - l * if x > l { 0.1 } else { 0.9 };
        self.recadrer();
        self.defile != avant
    }

    /// Ce que la souris tient arrive au bord : la timeline défile toute seule.
    pub fn defiler_au_bord(&mut self, d: &Drag, tx: &mut Tx) {
        if d.phase != Phase::Move || d.dx.abs() < 4.0 {
            return;
        }
        let x = d.window_point()[0] - self.gauche_frise;
        let loin = au_bord(x, self.largeur.get());
        let bloque = if loin < 0.0 { self.defile <= 0.0 } else { self.defile >= self.defile_max() };
        if loin == 0.0 || bloque {
            return;
        }
        // Seul le tic fait avancer : agiter la souris n'accélère pas.
        if tx.drag_repeat() {
            self.faire_defiler(loin.clamp(-90.0, 90.0) * 0.4);
        }
        tx.drag_repeat_after(TIC);
    }
}

/// De combien la souris est entrée dans la zone du bord, ou l'a dépassée. 0 ailleurs.
fn au_bord(x: f32, l: f32) -> f32 {
    (x - BORD).min(0.0) + (x - (l - BORD)).max(0.0)
}

/// Un cran de molette zoome de 1,25. Au pavé tactile, le zoom suit le mouvement des doigts.
fn facteur(crans: Option<f32>, dy: f32) -> f32 {
    crans.map_or_else(|| (dy / 400.0).exp(), |c| 1.25f32.powf(c)).clamp(0.5, 2.0)
}

/// La molette avance dans le temps ; avec Ctrl, elle zoome sous la souris.
pub fn roue(s: &mut Etat, e: WheelEvent, _: &mut Tx) -> bool {
    if e.mods.cmd {
        s.zoomer_sur(facteur(e.ticks, e.dy), e.x);
    } else {
        s.faire_defiler(-(e.dx + e.dy));
    }
    true
}

/// Le bouton du milieu attrape la vue. À poser sur les pistes, sous les clips.
pub fn attrapable(e: El) -> El {
    e.pointer_buttons([PointerButton::Middle]).on_drag(|s: &mut Etat, d: &mut Drag, tx: &mut Tx| {
        if tx.button() != PointerButton::Middle {
            return;
        }
        match d.phase {
            Phase::Down => d.data = s.defile,
            Phase::Move => s.defiler_a(d.data - d.dx),
            Phase::Up => {}
        }
    })
}

/// Tire la barre de lecture depuis la règle ou le vide.
pub fn tirer_la_barre(s: &mut Etat, d: &mut Drag, tx: &mut Tx) {
    match d.phase {
        Phase::Down => s.jouer(false),
        Phase::Move => s.defiler_au_bord(d, tx),
        Phase::Up => return,
    }
    s.tirer_la_tete(d.x);
}

/// Prépare une règle : elle mesure la place des pistes, qui bougent de haut en bas et pas elle.
pub fn regle_vive(e: El) -> El {
    e.grow(1.0).min_w(0.0).clip_soft(0.0).cursor(Cursor::Pointer)
        .on_layout_tx(|s: &mut Etat, [x, y, l, _], tx| {
            s.haut_frise = y;
            if !s.mesurer_frise(x, l) {
                tx.live_only();
            }
        })
        .on_wheel(roue)
        .on_drag(tirer_la_barre)
}

/// Début et longueur du pouce dans une barre de `l` points.
fn pouce(l: f32, defile: f32, max: f32) -> (f32, f32) {
    let long = (l * l / (l + max)).max(40.0).min(l);
    (if max > 0.0 { defile / max * (l - long) } else { 0.0 }, long)
}

/// Barre de défilement : sa partie claire est ce qu'on voit du film.
pub fn barre(s: &Etat, cle: &'static str) -> El {
    let th = &s.theme;
    let max = s.defile_max();
    let (x, long) = pouce(s.largeur.get(), s.defile, max);
    el().key(cle).role("scrollbar").label("Se déplacer dans le temps")
        .grow(1.0).min_w(0.0).h(BARRE).clip_soft(0.0)
        .cursor(if max > 0.0 { Cursor::Grab } else { Cursor::Default })
        .on_wheel(roue)
        .on_drag(|s: &mut Etat, d: &mut Drag, _| {
            let max = s.defile_max();
            let (x, long) = pouce(d.w, s.defile, max);
            if d.phase == Phase::Down {
                // Un clic à côté du pouce l'amène sous la souris.
                d.data = if (x..x + long).contains(&d.x) { d.x - x } else { long / 2.0 };
            }
            if d.phase != Phase::Up && max > 0.0 {
                s.defiler_a((d.x - d.data) / (d.w - long).max(1.0) * max);
            }
        })
        .child(el().absolute(0.0, 4.0).w_full().h(8.0).fill(th.piste))
        .child(el().absolute(x, 4.0).size(long, 8.0).fill(if max > 0.0 { th.attenue } else { th.ligne }))
}

/// Une liste de pistes qui défile de haut en bas : `h` points visibles sur `tout`. Si elle dépasse,
/// une barre reste affichée dans la marge, à `x` points du bord gauche.
pub fn liste(s: &Etat, cle: &'static str, x: f32, h: f32, tout: f32, contenu: El) -> El {
    let th = &s.theme;
    let max = if tout > h + 1.0 { tout - h } else { 0.0 };
    let place = s.pouce_haut.clone();
    let liste = col().key(cle).w_full().h(h).scroll(ScrollSpec::default())
        .on_scroll_offset(move |p: ScrollPos| _ = place.snap([0.0, pouce(p.viewport[1], p.offset[1], p.max[1]).0]))
        .child(contenu);
    let long = pouce(h, 0.0, max).1;
    let barre = el().key(format!("{cle}/barre")).role("scrollbar").label("Voir les autres pistes")
        .absolute(x, 0.0).size(12.0, h).cursor(Cursor::Grab)
        .on_drag(move |s: &mut Etat, d: &mut Drag, tx: &mut Tx| {
            if d.phase == Phase::Down {
                let y = s.pouce_haut.get()[1];
                d.data = if (y..y + long).contains(&d.y) { d.y - y } else { long / 2.0 };
            }
            if d.phase != Phase::Up {
                tx.scroll_to_instant(cle, 0.0, ((d.y - d.data) / (h - long).max(1.0)).clamp(0.0, 1.0) * max);
            }
        })
        .child(el().absolute(2.0, 0.0).size(8.0, h).fill(th.piste))
        .child(el().absolute(2.0, 0.0).size(8.0, long).fill(th.attenue).live_offset(&s.pouce_haut));
    col().w_full().h(h).shrink_by(0.0).child(liste).children((max > 0.0).then_some(barre))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::tests::dossier_d_essai;
    use projet::{Action, Genre};
    use std::sync::Arc;

    /// Un film d'une minute, dans une timeline de 1000 points.
    fn etat() -> Etat {
        dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        for _ in 0..2 {
            s.agir(Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree: 900, a_du_son: true, bruitage: None, proportion: 0.0, calque: None });
        }
        s.largeur.set(1000.0);
        s.voir_tout();
        s
    }

    #[test]
    fn tout_voir_ne_laisse_rien_a_defiler_et_suit_la_largeur() {
        let mut s = etat();
        assert_eq!(s.defile_max(), 0.0);
        s.mesurer_frise(200.0, 500.0);
        assert!((s.x(1800) - 460.0).abs() < 0.1, "recadré à la nouvelle largeur");
        s.zoomer(2.0);
        let e = s.echelle;
        s.mesurer_frise(200.0, 800.0);
        assert_eq!(s.echelle, e, "un zoom choisi est gardé");
    }

    #[test]
    fn le_zoom_garde_ce_qui_est_sous_la_souris() {
        let mut s = etat();
        let sous = s.image_a(300.0);
        s.zoomer_sur(4.0, 300.0);
        assert_eq!(s.image_a(300.0), sous);
        assert_eq!([facteur(Some(1.0), 120.0), facteur(None, 0.0)], [1.25, 1.0]);
        assert!(facteur(None, 5.0) < 1.02 && facteur(None, -9999.0) == 0.5);
    }

    #[test]
    fn la_vue_suit_la_barre_de_lecture_dans_les_deux_sens() {
        let mut s = etat();
        s.zoomer(8.0);
        s.aller(u32::MAX);
        assert!(s.tete_visible() && s.defile > 0.0);
        s.aller(900);
        assert!(s.tete_visible());
        s.aller(0);
        assert_eq!((s.tete_visible(), s.defile), (true, 0.0));
        // Supprimer un long morceau ne laisse jamais une timeline vide.
        s.aller(u32::MAX);
        s.choisir(s.projet().clips.last().map(|c| c.id));
        s.supprimer();
        assert!(s.x(900) > 0.0, "la fin du film est en vue");
    }

    #[test]
    fn le_pouce_montre_la_partie_visible() {
        assert_eq!(pouce(1000.0, 0.0, 0.0), (0.0, 1000.0));
        assert_eq!(pouce(1000.0, 1000.0, 1000.0), (500.0, 500.0));
        assert_eq!(pouce(1000.0, 0.0, 1e6).1, 40.0, "toujours assez grand pour l'attraper");
        assert_eq!([10.0, 500.0, 1010.0].map(|x| au_bord(x, 1000.0)), [-18.0, 0.0, 38.0]);
    }
}
