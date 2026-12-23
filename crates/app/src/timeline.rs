//! La timeline : outils, règle, pistes et clips.

use crate::enchainer::jointure;
use crate::etat::{Etat, Glisse, Page, Prise, nom};
use crate::frise::{BARRE, attrapable, barre, liste, regle_vive, roue, tirer_la_barre};
use crate::icones as ic;
use crate::motion::nom_calque;
use crate::theme::{Theme, appuyable, bouton, mot, temps};
use crate::vue::{IMAGE, part_du_bas};
use projet::{Action, Genre, Id, Images, Piste, StyleTitre};
use rune::{Cursor, Cx, Drag, El, Phase, Shape, SurfaceFit, Tx, col, el, icon, row, spacer};

const NOMS: f32 = 172.0;
pub const REGLE: f32 = 24.0;
const ECART: f32 = 4.0;
/// Hauteur des pistes sans défiler : une rangée par piste, et la place d'une de plus. Au-delà, elles défilent.
const HAUTEUR_MAX: f32 = 1.17;
/// Largeur à attraper au bord d'un clip. Le dessin en fait 10.
const PRISE: f32 = 18.0;

pub fn vue(s: &Etat, cx: &Cx<Etat>) -> El {
    let th = &s.theme;
    let p = s.projet();
    let titres = lignes(p.titres.iter().map(|t| (t.id, t.debut, t.duree)));
    let son = |piste| lignes(p.musiques.iter().filter(|m| m.piste == piste).map(|m| (m.id, m.debut, m.duree)));
    let (sons, musique) = (son(Piste::Sons), son(Piste::Musique));
    let scenes = lignes(p.scenes_posees().map(|x| {
        let (d, l) = p.bornes(x.id);
        (x.id, d, l)
    }));

    // Petit écran : les pistes laissent plus de place à l'image.
    let petit = cx.window_size().1 < 640.0;
    *s.ecran.borrow_mut() = format!("{:?} points", cx.window_size());
    let (hv, hs) = if petit { (50.0, 32.0) } else { (66.0, 40.0) };
    let souple = 34.0 * (titres.1 + scenes.1) as f32 + hv + hs * (sons.1 + musique.1) as f32;
    let base = 34.0 * 2.0 + hv + hs * 2.0;
    let fixe = 54.0 + REGLE + ECART * 6.0 + BARRE;
    let f = part_du_bas(s, cx, fixe, base);
    // Beaucoup de rangées : l'image garde sa place et les pistes défilent de haut en bas.
    let reste = cx.window_size().1 - 54.0 * 2.0 - 8.0 - IMAGE.1 - fixe;
    let montre = (souple * f).min((base * HAUTEUR_MAX * f).min(reste).max(base * f));
    s.bas.set((montre / f, f));
    let (h, hv, hs) = (34.0 * f, hv * f, hs * f);
    let pistes = [
        (Piste::Titres, "Titres", h, th.titre, &ic::TEXTE, titres.1),
        (Piste::Motion, "Motion", h, th.motion, &ic::ANIMATION, scenes.1),
        (Piste::Video, "Vidéo", hv, th.encre, &ic::FILM, 1),
        (Piste::Sons, "Sons", hs, th.son, &ic::SON, sons.1),
        (Piste::Musique, "Musique", hs, th.musique, &ic::MUSIQUE, musique.1),
    ];
    let mut noms = col().w(NOMS).shrink_by(0.0).gap(ECART);
    let mut fonds = col().absolute(0.0, 0.0).w_full().gap(ECART);
    let mut clips = vec![];
    let mut ids = vec![];
    let mut voiles = vec![];
    let mut jointures = vec![];
    let mut y = 0.0;
    for (piste, titre, h, couleur, icone, rangees) in pistes {
        let haut = h * rangees as f32;
        noms = noms.child(entete(s, piste, titre, icone, haut));
        fonds = fonds.child(el().w_full().h(haut).fill(th.piste));
        let place = |rang: usize| (y + h * rang as f32, h);
        match piste {
            Piste::Titres => {
                for (id, d, l, r) in en_vue(s, &titres.0) {
                    let t = p.titres.iter().find(|t| t.id == id).expect("vient du film");
                    ids.push(id);
                    clips.push(clip(s, id, d, l, place(r), couleur, th.sur_titre, &t.texte, None));
                }
            }
            Piste::Motion => {
                for (id, d, l, r) in en_vue(s, &scenes.0) {
                    ids.push(id);
                    clips.push(clip(s, id, d, l, place(r), couleur, th.noir, &nom_scene(s, id), None));
                }
            }
            Piste::Video => {
                for lieu in p.places() {
                    let (debut, c) = (lieu.debut, lieu.clip);
                    jointures.extend(jointure(s, &lieu, y, h));
                    let (d, l) = s.place(c.id, debut, c.duree);
                    if !dessine(s, c.id, d, l) {
                        continue;
                    }
                    let m = p.media(c.media);
                    let depuis = depuis(s, c.id);
                    let fond = m.map(|m| vignettes(s, m, d, l, depuis, c.vitesse));
                    ids.push(c.id);
                    clips.push(clip(s, c.id, d, l, place(0), th.bouton, th.encre, &nom_du_clip(m, c.vitesse), fond));
                }
                if let Some(t) = s.trait_d_insertion().or(s.trait_d_arrivee()) {
                    voiles.push(el().absolute(s.x(t) - 2.0, y).size(4.0, h).fill(th.motion));
                }
                if let Some((d, l)) = s.clip_vise() {
                    voiles.push(el().absolute(s.x(d), y).size(l as f32 * s.echelle, h).border(4.0, th.motion));
                }
            }
            Piste::Sons | Piste::Musique => {
                for (id, d, l, r) in en_vue(s, if piste == Piste::Sons { &sons.0 } else { &musique.0 }) {
                    let m = p.musiques.iter().find(|m| m.id == id).expect("vient du film");
                    let media = p.media(m.media);
                    let fond = media.map(|x| onde(s, x, d, l, depuis(s, m.id), h, th));
                    ids.push(id);
                    clips.push(clip(s, id, d, l, place(r), couleur, th.noir, &media.map_or_else(String::new, |x| nom(&x.chemin)), fond));
                }
            }
        }
        if !p.active(piste) {
            voiles.push(el().absolute(0.0, y).w_full().h(haut).fill(th.timeline.alpha(0.65)));
        }
        y += haut + ECART;
    }
    y -= ECART;
    // Le clip choisi passe devant ses voisins.
    if let Some(i) = ids.iter().position(|id| s.choix == Some(*id)) {
        let c = clips.remove(i);
        clips.push(c);
    }

    let zone = attrapable(el().key("timeline/pistes").grow(1.0).min_w(0.0).h(y).clip_soft(0.0))
        .on_wheel(roue)
        .child(fonds)
        .child(
            el().key("timeline/fond").absolute(0.0, 0.0).w_full().h(y).cursor(Cursor::Pointer).on_drag(|s: &mut Etat, d: &mut Drag, tx: &mut Tx| {
                if d.phase == Phase::Down && !avec_les_autres(d) {
                    s.choisir(None);
                }
                tirer_la_barre(s, d, tx);
            }),
        )
        .children(clips)
        .children(jointures)
        .children(voiles)
        .children(guide(s, y))
        .child(el().absolute(0.0, 0.0).size(2.0, y).fill(th.tete).live_offset(&s.tete));
    let vide = || el().w(NOMS + ECART).shrink_by(0.0);

    col()
        .w_full()
        .shrink_by(0.0)
        .px(12.0)
        .fill(th.timeline)
        .child(outils(s, cx.window_size().0 >= 1100.0))
        .child(row().w_full().child(vide()).child(bandeau(s, "timeline/regle", REGLE + ECART)))
        .child(liste(s, "timeline/liste", NOMS + ECART + s.largeur.get(), montre + ECART * 4.0, y, row().w_full().gap(ECART).child(noms).child(zone)))
        .child(row().w_full().child(vide()).child(barre(s, "timeline/barre")))
}

/// La règle et l'étiquette de la barre de lecture. Elle reste en place quand les pistes défilent.
pub fn bandeau(s: &Etat, cle: &'static str, h: f32) -> El {
    let th = &s.theme;
    regle_vive(el().key(cle).h(h)).child(regle(s)).child(
        el().absolute(0.0, 0.0).size(2.0, h).fill(th.tete).live_offset(&s.tete)
            .child(row().absolute(2.0, 0.0).h(20.0).px(6.0).items_center().fill(th.tete)
                .child(mot(temps(0, false), 13.0, 700.0, th.sur_tete).live_text(&s.temps_court))),
    )
}

/// Faut-il construire cet élément ? Ce qu'on tient reste là même hors de l'écran : sans lui, la
/// souris le lâcherait.
fn dessine(s: &Etat, id: Id, debut: Images, duree: Images) -> bool {
    let x = s.x(debut);
    s.choix == Some(id) || s.glisse.is_some_and(|g| g.id == id) || (x < s.largeur.get() && x + duree as f32 * s.echelle > 0.0)
}

/// Les éléments à construire, là où on les voit : numéro, début, durée et rangée.
fn en_vue<'a>(s: &'a Etat, v: &'a [(Id, Images, Images, usize)]) -> impl Iterator<Item = (Id, Images, Images, usize)> + 'a {
    v.iter().map(|&(id, d, l, r)| {
        let (d, l) = s.place(id, d, l);
        (id, d, l, r)
    }).filter(|&(id, d, l, _)| dessine(s, id, d, l))
}

/// Trait à l'endroit où ce qu'on tient vient de se coller.
pub fn guide(s: &Etat, h: f32) -> Option<El> {
    s.guide.map(|t| el().absolute(s.x(t), 0.0).size(2.0, h).fill(s.theme.motion))
}

/// Le nom du fichier, et sa vitesse si elle a changé.
fn nom_du_clip(m: Option<&projet::Media>, vitesse: f32) -> String {
    let nom = m.map_or_else(String::new, |m| nom(&m.chemin));
    if vitesse == 1.0 { nom } else { format!("{} {nom}", crate::vitesse::ecrire(vitesse)) }
}

fn cle(id: Id) -> String {
    format!("clip/{id}")
}

/// « Scène 2 : Bonjour » : son rang et son premier texte.
pub fn nom_scene(s: &Etat, id: Id) -> String {
    let p = s.vu();
    let rang = p.scenes_de_medias().iter().position(|x| p.copies(id).any(|c| c.id == x.id)).map_or(0, |i| i + 1);
    if let Some(x) = p.scenes.iter().find(|x| x.id == id && !x.nom.is_empty()) {
        return x.nom.clone();
    }
    if let Some(c) = p.element(id) {
        return nom_calque(c).to_owned();
    }
    let texte = p.calques.iter().find(|c| c.scene == id && !c.texte.trim().is_empty());
    texte.map_or_else(|| format!("Scène {rang}"), |c| format!("Scène {rang} : {}", nom_calque(c)))
}

/// Début de la partie utilisée, en suivant le bord gauche qu'on tire.
fn depuis(s: &Etat, id: Id) -> Images {
    let tire = s.glisse.filter(|g| g.id == id && g.prise == Prise::Gauche);
    s.depuis_decale(id, tire.map_or(0, |g| g.ecart))
}

/// Répartit des éléments en rangées pour que rien ne se cache. Rend aussi le nombre de rangées.
#[allow(clippy::type_complexity)]
fn lignes(v: impl Iterator<Item = (Id, Images, Images)>) -> (Vec<(Id, Images, Images, usize)>, usize) {
    let mut v: Vec<_> = v.collect();
    v.sort_by_key(|x| (x.1, x.0));
    let r = ranger(&v.iter().map(|x| (x.1, x.1 + x.2)).collect::<Vec<_>>());
    let n = r.iter().max().map_or(1, |m| m + 1);
    (v.iter().zip(r).map(|(x, r)| (x.0, x.1, x.2, r)).collect(), n)
}

fn ranger(v: &[(Images, Images)]) -> Vec<usize> {
    let mut fins = vec![];
    v.iter()
        .map(|&(d, f)| {
            let r = fins.iter().position(|fin| *fin <= d).unwrap_or(fins.len());
            if r == fins.len() {
                fins.push(f);
            } else {
                fins[r] = f;
            }
            r
        })
        .collect()
}

fn outils(s: &Etat, large: bool) -> El {
    let th = &s.theme;
    let vide = s.projet().duree() == 0;
    row()
        .w_full()
        .h(54.0)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .child(bouton("outil/couper", Some(&ic::CISEAUX), "Couper ici").touches(&["C"]).actif(!vide).el(th, |s: &mut Etat| s.couper()))
        .child(bouton("outil/supprimer", Some(&ic::CORBEILLE), "Supprimer").touches(&["Suppr"]).actif(s.choix.is_some()).el(th, |s: &mut Etat| s.supprimer()))
        .child(bouton("outil/dupliquer", Some(&ic::COPIER), "Dupliquer").touches(&["Ctrl", "D"]).actif(s.choix.is_some()).el(th, |s: &mut Etat| s.dupliquer()))
        .child(bouton("outil/titre", Some(&ic::TEXTE), "Ajouter un titre").actif(!vide).el(th, |s: &mut Etat| s.ajouter_titre(StyleTitre::Simple)))
        .child(spacer())
        .child({
            let oui = s.projet().tout_suit;
            bouton("outil/suit", Some(&ic::LIEN), if !large { "" } else if oui { "Tout suit" } else { "Rien ne suit" })
                .aide("Tout suit : titres, sons et scènes restent sur leur clip quand il bouge. La musique ne bouge pas.")
                .fort_si(oui)
                .el(th, move |s: &mut Etat| {
                    s.agir(Action::Suivre { oui: !oui });
                    s.annoncer(if oui {
                        "Quand un clip bouge, les titres, les sons et les scènes restent où ils sont."
                    } else {
                        "Quand un clip bouge, ses titres, ses sons et ses scènes le suivent. La musique reste en place."
                    });
                })
                .checked(oui)
        })
        .child(
            bouton("outil/aimant", Some(&ic::AIMANT), if !large { "" } else if s.aimant { "Aimant activé" } else { "Aimant coupé" })
                .aide("Aimant : coller aux bords des autres morceaux")
                .fort_si(s.aimant)
                .el(th, |s: &mut Etat| s.aimant = !s.aimant)
                .checked(s.aimant),
        )
        .child(bouton("outil/large", Some(&ic::ZOOM_MOINS), "").aide("Voir plus large").el(th, |s: &mut Etat| s.zoomer(0.7)))
        .child(bouton("outil/pres", Some(&ic::ZOOM_PLUS), "").aide("Voir de plus près").el(th, |s: &mut Etat| s.zoomer(1.4)))
        .child(bouton("outil/tout", None, "Tout voir").el(th, |s: &mut Etat| s.voir_tout()))
}

fn entete(s: &Etat, piste: Piste, titre: &'static str, icone: &'static rune::Icon, h: f32) -> El {
    let th = &s.theme;
    let active = s.projet().active(piste);
    let visuel = matches!(piste, Piste::Titres | Piste::Motion | Piste::Video);
    let (i, aide) = match (visuel, active) {
        (true, true) => (&ic::OEIL, format!("Cacher la piste {titre}")),
        (true, false) => (&ic::OEIL_BARRE, format!("Montrer la piste {titre}")),
        (false, true) => (&ic::SON, format!("Couper le son de la piste {titre}")),
        (false, false) => (&ic::MUET, format!("Remettre le son de la piste {titre}")),
    };
    let couleur = if active { th.encre } else { th.attenue };
    let bascule = el().size(34.0, 34.0).center().child(icon(i, 18.0).color(couleur));
    row()
        .w_full()
        .h(h)
        .pl(10.0)
        .gap(8.0)
        .items_center()
        .fill(th.piste)
        .child(icon(icone, 18.0).color(couleur))
        .child(mot(titre, 15.0, 600.0, couleur))
        .child(spacer())
        .child(appuyable(bascule, &format!("piste/{titre}"), &aide, true, th, move |s: &mut Etat| {
            s.agir(Action::CouperPiste { piste, coupee: s.projet().active(piste) });
        }).help(&*aide))
}

/// Graduations : un repère tous les 90 points au moins, sur un nombre rond de secondes.
pub fn regle(s: &Etat) -> El {
    let th = &s.theme;
    let pas = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800].into_iter()
        .map(|p: Images| p * 30)
        .find(|p| *p as f32 * s.echelle >= 90.0)
        .unwrap_or(3600 * 30);
    let premier = (s.defile / s.echelle) as Images / pas;
    let nombre = (s.largeur.get() / (pas as f32 * s.echelle)) as Images + 2;
    el().absolute(0.0, 0.0).w_full().h(REGLE).children((premier..premier + nombre).map(|i| {
        let t = i * pas;
        row().absolute(s.x(t + s.limites().0), 0.0).h(REGLE).gap(5.0).items_center()
            .child(el().size(1.0, 12.0).fill(th.attenue))
            .child(mot(temps(t, false), 13.0, 500.0, th.attenue))
    }))
}

#[allow(clippy::too_many_arguments)]
pub fn clip(s: &Etat, id: Id, debut: Images, duree: Images, (y, h): (f32, f32), fond: rune::Color, encre: rune::Color, texte: &str, dedans: Option<El>) -> El {
    let th = &s.theme;
    let (x, l) = (s.x(debut), (duree as f32 * s.echelle).max(3.0));
    let choisi = s.est_choisi(id);
    let seul = choisi && s.aussi.is_empty();
    // Le nom reste visible quand le début du clip est sorti de l'écran.
    let marge = if seul { 10.0 } else { 0.0 } + (-x).max(0.0).min((l - 60.0).max(0.0));
    let mut e = el()
        .key(cle(id))
        .role("button")
        .label(texte)
        .focusable(true)
        .focus_ring(3.0, -3.0, th.focus)
        .absolute(x, y + 1.0)
        // Un point de moins : deux clips voisins restent distincts.
        .size((l - 1.0).max(2.0), h - 2.0)
        .fill(fond)
        .clip_soft(0.0)
        .cursor(Cursor::Grab)
        .on_drag(move |s: &mut Etat, d: &mut Drag, tx| glisser(s, d, tx, id, Prise::Milieu));
    let a_un_fond = dedans.is_some();
    if let Some(d) = dedans {
        e = e.child(d);
    }
    if l > 34.0 && !texte.is_empty() {
        let mut nom = row().absolute(marge, 0.0).max_w(l - marge).px(8.0).items_center()
            .child(mot(texte.lines().next().unwrap_or_default(), 13.0, 600.0, encre).truncate());
        nom = if a_un_fond { nom.h(20.0).fill(fond) } else { nom.h(h - 2.0) };
        e = e.child(nom);
    }
    if choisi {
        e = e.child(el().absolute(0.0, 0.0).size((l - 1.0).max(2.0), h - 2.0).border(3.0, th.cadre));
    }
    // Le bord qu'on tire reste là, même sur un clip devenu tout petit.
    let tenu = s.glisse.is_some_and(|g| g.id == id && g.prise != Prise::Milieu);
    if tenu || (l > 30.0 && (seul || !choisi)) {
        let large = PRISE.min(l / 4.0);
        let bord = |cote: &str, prise| {
            let b = row().key(format!("clip/{id}/{cote}")).w(large).h_full().cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut Etat, d: &mut Drag, tx: &mut Tx| glisser(s, d, tx, id, prise));
            let b = if prise == Prise::Droite { b.justify_end() } else { b };
            b.children(seul.then(|| el().w(large.min(10.0)).h_full().fill(th.cadre)))
        };
        // Une scène commence avec ses calques : on la déplace, on ne rogne que sa fin.
        if !s.projet().scenes.iter().any(|x| x.id == id) {
            e = e.child(bord("gauche", Prise::Gauche).absolute(0.0, 0.0));
        }
        e = e.child(bord("droite", Prise::Droite).absolute(l - 1.0 - large, 0.0));
    }
    e
}

/// Ctrl ou Maj était tenu au moment du clic.
fn avec_les_autres(d: &Drag) -> bool {
    let m = d.press_mods();
    m.cmd || m.shift
}

fn glisser(s: &mut Etat, d: &mut Drag, tx: &mut Tx, id: Id, prise: Prise) {
    match d.phase {
        // Un double-clic ouvre la scène dans la page Motion.
        Phase::Down if d.clicks == 2 && s.projet().scenes.iter().any(|x| x.id == id) && s.projet().element(id).is_none() => s.ouvrir_scene(id),
        Phase::Down => {
            // Avec Ctrl, le bord d'un clip sert à le choisir comme le reste.
            let ajoute = avec_les_autres(d);
            let prise = if ajoute { Prise::Milieu } else { prise };
            s.prendre(id, ajoute);
            if !s.est_choisi(id) {
                return;
            }
            if prise != Prise::Milieu {
                s.jouer(false);
            }
            // Le défilement compte autant que la souris.
            d.data = s.defile;
            s.glisse = Some(Glisse { id, prise, ecart: 0 });
        }
        // Un clic qui tremble n'est pas un déplacement.
        Phase::Move if d.dx.abs() > 4.0 || s.glisse.is_some_and(|g| g.ecart != 0) => {
            s.defiler_au_bord(d, tx);
            s.glisser(d.dx + s.defile - d.data);
        }
        Phase::Move => {}
        Phase::Up => {
            // Un simple clic dans un groupe ne garde que celui-là.
            let clic = !d.cancelled() && !avec_les_autres(d) && d.dx.abs() <= 4.0 && s.glisse.is_some_and(|g| g.ecart == 0);
            s.lacher(d.cancelled());
            if clic {
                s.aussi.clear();
            }
        }
    }
}

/// Partie visible d'un clip, en points depuis son début.
fn visible(s: &Etat, debut: Images, duree: Images) -> (f32, f32) {
    let x = s.x(debut);
    ((-x).max(0.0), (s.largeur.get() - x).clamp(0.0, duree as f32 * s.echelle))
}

fn vignettes(s: &Etat, m: &projet::Media, debut: Images, duree: Images, depuis: Images, vitesse: f32) -> El {
    const L: f32 = 114.0;
    let fond = el().absolute(0.0, 0.0).w_full().h_full();
    let Some(v) = s.fichiers.get(&m.chemin).map(|f| &f.vignettes).filter(|v| !v.is_empty()) else { return fond };
    let (a, b) = visible(s, debut, duree);
    fond.children(((a / L) as usize..(b / L).ceil() as usize).map(|i| {
        let t = depuis as f32 + (i as f32 + 0.5) * L / s.echelle * vitesse;
        let n = if m.genre == Genre::Image { 0 } else { t as usize / (30 * media::VIGNETTE_TOUTES_LES as usize) };
        el().absolute(i as f32 * L, 0.0).w(L).h_full().pixels_fit(&v[n.min(v.len() - 1)], SurfaceFit::Fill)
    }))
}

fn onde(s: &Etat, m: &projet::Media, debut: Images, duree: Images, depuis: Images, h: f32, th: &Theme) -> El {
    const PAS: f32 = 3.0;
    let fond = el().absolute(0.0, 0.0).w_full().h_full();
    let Some(v) = s.fichiers.get(&m.chemin).map(|f| &f.volumes).filter(|v| !v.is_empty()) else { return fond };
    let (a, b) = visible(s, debut, duree);
    let mut forme = Shape::new();
    for i in (a / PAS) as usize..(b / PAS) as usize {
        let t = depuis as f32 + i as f32 * PAS / s.echelle;
        let force = v[(t as usize / 3).min(v.len() - 1)].clamp(0.0, 1.0);
        let haut = 1.0 + force * (h - 24.0);
        forme = forme.rect([i as f32 * PAS, h - 3.0 - haut, 2.0, haut], th.noir.alpha(0.55));
    }
    fond.shape(forme)
}

#[cfg(test)]
mod tests {
    use super::ranger;

    #[test]
    fn les_elements_qui_se_chevauchent_changent_de_rangee() {
        assert_eq!(ranger(&[(0, 10), (10, 20), (15, 30), (30, 40)]), [0, 0, 1, 0]);
        assert_eq!(ranger(&[(0, 9), (1, 9), (2, 9), (3, 9)]), [0, 1, 2, 3]);
    }
}
