//! L'onglet Éléments : formes, autocollants, transitions et filtres, à poser d'un clic ou à glisser dans la timeline.

use crate::apporter::{Quoi, attrapable};
use crate::etat::{Etat, Onglet};
use crate::icones as ic;
use crate::theme::{Curseur, Unite, appuyable, bouton, mot};
use crate::vue::{MARGES, bloc};
use projet::{Action, Calque, Clip, Filtre, Format, Forme, Id, Images, Place, Projet, StyleFiltre, Transition};
use rendu::Moteur;
use rune::{Color, El, Icon, Pixels, SurfaceFit, col, el, icon, row};

/// Ce que montre l'onglet.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Rayon {
    #[default]
    Formes,
    Autocollants,
    Transitions,
    Filtres,
}

/// Une forme ou un autocollant tout prêt, écrit comme dans `ajouter_element`.
struct Modele {
    nom: &'static str,
    calque: &'static str,
}

const FORMES: usize = 9;
/// Les formes, puis les autocollants.
const MODELES: [Modele; 18] = [
    Modele { nom: "Flèche", calque: r#"{"forme":"fleche","duree":90,"taille":0.25,"couleur":[249,200,14],"entree":{"effet":"gauche","duree":12},"sortie":{"effet":"fondu","duree":8}}"# },
    Modele { nom: "Cercle", calque: r#"{"forme":"anneau","nom":"Cercle","duree":90,"taille":0.4,"couleur":[242,84,45],"entree":{"effet":"grandit","duree":12},"sortie":{"effet":"fondu","duree":8}}"# },
    Modele { nom: "Cadre", calque: r#"{"forme":"cadre","duree":90,"epaisseur":0.08,"taille":0.4,"largeur":1.6,"couleur":[242,84,45],"entree":{"effet":"grandit","duree":12},"sortie":{"effet":"fondu","duree":8}}"# },
    Modele { nom: "Surligneur", calque: r#"{"forme":"carre","nom":"Surligneur","duree":90,"taille":0.12,"largeur":5,"opacite":0.45,"couleur":[249,200,14],"entree":{"effet":"deroule","duree":15},"sortie":{"effet":"fondu","duree":8}}"# },
    Modele { nom: "Rond", calque: r#"{"forme":"rond","duree":90,"taille":0.3,"couleur":[75,123,255],"entree":{"effet":"rebondit","duree":18},"sortie":{"effet":"fondu","duree":8}}"# },
    Modele { nom: "Rectangle", calque: r#"{"forme":"carre","nom":"Rectangle","duree":90,"taille":0.25,"largeur":2,"couleur":[242,84,45],"entree":{"effet":"grandit","duree":12},"sortie":{"effet":"fondu","duree":8}}"# },
    Modele { nom: "Trait", calque: r#"{"forme":"trait","duree":90,"taille":0.8,"epaisseur":0.06,"couleur":[255,255,255],"entree":{"effet":"deroule","duree":12},"sortie":{"effet":"fondu","duree":8}}"# },
    Modele { nom: "Bulle", calque: r#"{"forme":"bulle","duree":90,"taille":0.35,"couleur":[255,255,255],"entree":{"effet":"rebondit","duree":18},"sortie":{"effet":"fondu","duree":8}}"# },
    Modele { nom: "Cœur", calque: r#"{"forme":"coeur","duree":90,"taille":0.3,"couleur":[214,40,57],"entree":{"effet":"rebondit","duree":18},"sortie":{"effet":"fondu","duree":8}}"# },
    Modele { nom: "Sourire", calque: r#"{"forme":"sourire"}"# },
    Modele { nom: "Flamme", calque: r#"{"forme":"feu"}"# },
    Modele { nom: "Éclair", calque: r#"{"forme":"eclair"}"# },
    Modele { nom: "Soleil", calque: r#"{"forme":"soleil"}"# },
    Modele { nom: "Couronne", calque: r#"{"forme":"couronne"}"# },
    Modele { nom: "Cloche", calque: r#"{"forme":"cloche"}"# },
    Modele { nom: "Coche", calque: r#"{"forme":"coche"}"# },
    Modele { nom: "Croix", calque: r#"{"forme":"croix"}"# },
    Modele { nom: "Étincelles", calque: r#"{"forme":"etincelles"}"# },
];

impl Modele {
    fn calque(&self) -> Calque {
        let court = serde_json::from_str(self.calque).expect("vérifié par un essai");
        let mut c = Calque::lire_court(court).expect("vérifié par un essai");
        if Forme::AUTOCOLLANTS.contains(&c.forme) {
            let passage = |effet, duree| Some(projet::Passage { effet, duree, courbe: None });
            (c.duree, c.taille.base) = (90, 0.35);
            (c.entree, c.sortie) = (passage(projet::Effet::Rebondit, 18), passage(projet::Effet::Fondu, 8));
        }
        c
    }
}

pub fn nom_transition(t: Transition) -> &'static str {
    match t {
        Transition::Fondu => "Fondu",
        Transition::Glisse => "Glisse",
        Transition::Monte => "Monte",
        Transition::Volet => "Volet",
        Transition::Rond => "Rond",
        Transition::Zoom => "Zoom",
        Transition::Noir => "Noir",
        Transition::Blanc => "Éclat blanc",
    }
}

pub fn nom_filtre(f: StyleFiltre) -> &'static str {
    match f {
        StyleFiltre::Chaud => "Chaud",
        StyleFiltre::Froid => "Froid",
        StyleFiltre::NoirEtBlanc => "Noir et blanc",
        StyleFiltre::Ancien => "Ancien",
        StyleFiltre::Vif => "Vif",
        StyleFiltre::Doux => "Doux",
        StyleFiltre::Contraste => "Contraste",
        StyleFiltre::Nuit => "Nuit",
    }
}

// ---- actions

impl Etat {
    /// Pose un élément à cette image, le choisit et le montre une fois arrivé.
    pub fn ajouter_element(&mut self, modele: usize, debut: Images) {
        if self.projet().duree() == 0 {
            return self.dire("Importez d'abord une vidéo ou une image.");
        }
        let id = self.agir(Action::AjouterElement { debut, calque: MODELES[modele].calque() });
        self.montrer_l_arrivee(id);
        self.motion.animation = false;
        if let Some((debut, duree, ..)) = id.and_then(|id| self.mesures(id)) {
            self.aller(debut + (duree / 2).min(24));
        }
    }

    /// Le clip que vise un clic sur un filtre : celui qu'on a choisi, sinon celui qu'on voit.
    fn clip_du_filtre(&self) -> Option<Id> {
        let p = self.projet();
        self.choix.filter(|id| p.clips.iter().any(|c| c.id == *id)).or_else(|| p.places_a(self.position).last().map(|x| x.clip.id))
    }

    /// Donne un filtre à ce clip, ou à celui que vise un clic. Il garde la force déjà réglée.
    pub fn poser_filtre(&mut self, style: Option<StyleFiltre>, clip: Option<Id>) {
        let Some(id) = clip.or_else(|| self.clip_du_filtre()) else {
            return self.dire("Placez d'abord la barre de lecture sur un clip, ou cliquez sur lui.");
        };
        let force = self.projet().clips.iter().find(|c| c.id == id).and_then(|c| c.filtre).map_or(1.0, |f| f.force);
        self.agir(Action::Filtrer { id, style, force });
        self.choisir(Some(id));
        // Le changement doit se voir.
        if let Some((debut, fin)) = self.projet().place_du_clip(id).map(|p| (p.debut + p.entree, p.fin()))
            && !(debut..fin).contains(&self.position)
        {
            self.aller(debut);
        }
    }

    /// Le clip, après une jointure qui accepte une transition, le plus près de cette image.
    pub fn jointure_pres(&self, t: Images) -> Option<Id> {
        let p = self.projet();
        let mut v: Vec<_> = p.places().map(|x| (x.debut.abs_diff(t), x.clip.id)).collect();
        v.sort_unstable();
        v.into_iter().map(|x| x.1).find(|id| p.enchaine_max(*id) > 0)
    }

    /// La jointure que vise un clic : au début du clip choisi, sinon à sa fin, sinon la plus proche de la barre.
    fn jointure_visee(&self) -> Option<Id> {
        let p = self.projet();
        let du_choix = p.clips.iter().position(|c| Some(c.id) == self.choix)
            .and_then(|i| p.clips[i..].iter().take(2).map(|c| c.id).find(|id| p.enchaine_max(*id) > 0));
        du_choix.or_else(|| self.jointure_pres(self.position))
    }

    /// Pose, change ou enlève la transition d'un clip avec celui d'avant.
    pub fn poser_transition(&mut self, transition: Option<Transition>, clip: Option<Id>) {
        let Some(id) = clip.or_else(|| self.jointure_visee()) else {
            return self.dire("Une transition se met entre deux clips : il en faut au moins deux dans le film.");
        };
        match transition {
            Some(transition) => _ = self.agir(Action::ChangerTransition { id, transition }),
            None if self.projet().place_du_clip(id).is_some_and(|p| p.entree > 0) => _ = self.agir(Action::Enchainer { id, duree: 0 }),
            None => {}
        }
        self.choisir(Some(id));
    }

    /// Joue la transition du clip choisi, avec un peu d'avant et d'après.
    pub fn revoir_la_transition(&mut self) {
        let Some((debut, entree)) = self.choix.and_then(|id| self.projet().place_du_clip(id)).map(|p| (p.debut, p.entree)) else { return };
        if entree > 0 {
            self.revoir(debut.saturating_sub(15), entree + 30, debut + entree);
        }
    }

    pub fn voir_les_elements(&mut self, rayon: Rayon) {
        (self.onglet, self.elements) = (Onglet::Elements, rayon);
    }
}

// ---- petites images : dessinées une fois, par le même moteur que le film

const TUILE: (f32, f32) = (78.0, 66.0);
const IMAGE: (f32, f32) = (78.0, 46.0);
/// Deux fois plus fines que la tuile, en 16:9 comme un film.
const FINE: (u32, u32) = (164, 92);

thread_local! {
    static DESSINS: Vec<Pixels> = MODELES.iter().map(|m| pixels(dessiner(m))).collect();
    static PASSAGES: Vec<Pixels> = Transition::TOUTES.into_iter().map(|t| pixels(a_mi_chemin(t))).collect();
    static COULEURS: Vec<Pixels> = StyleFiltre::TOUS.into_iter().map(|style| {
        let mut image = paysage([96, 156, 214], [86, 128, 70]);
        rendu::filtrer(&mut image, Filtre { style, force: 1.0 }, 1.0);
        pixels(image)
    }).collect();
}

fn pixels(rgba: Vec<u8>) -> Pixels {
    Pixels::from_rgba(FINE.0, FINE.1, rgba)
}

/// L'élément arrivé, au milieu et assez grand pour se reconnaître.
fn dessiner(m: &Modele) -> Vec<u8> {
    let mut p = Projet::nouveau(Format::Paysage);
    let mut calque = m.calque();
    if calque.opacite.base < 1.0 {
        // Un surligneur ne se comprend que sur un mot.
        let mot = serde_json::json!({"forme": "texte", "texte": "Mot", "duree": 90, "taille": 0.42, "couleur": [255, 255, 255]});
        let mot = Calque::lire_court(mot).expect("un calque permis");
        p.appliquer(Action::AjouterElement { debut: 0, calque: mot }).expect("toujours possible");
    }
    if calque.forme == Forme::Trait {
        // À l'échelle de la tuile, le vrai trait ferait deux points de haut.
        (calque.taille.base, calque.epaisseur) = (1.2, 0.1);
    } else {
        calque.taille.base = 0.7 / calque.largeur.base.max(1.0).sqrt();
    }
    p.appliquer(Action::AjouterElement { debut: 0, calque }).expect("vérifié par un essai");
    let mut image = [23, 24, 28, 255].repeat((FINE.0 * FINE.1) as usize);
    Moteur::nouveau(FINE.0 as u16, FINE.1 as u16).dessiner(&p, 45, &mut image);
    image
}

fn a_mi_chemin(t: Transition) -> Vec<u8> {
    let part = match t {
        Transition::Noir | Transition::Blanc => 0.35,
        _ => 0.45,
    };
    let mut image = paysage([96, 156, 214], [86, 128, 70]);
    rendu::passer(&mut image, &paysage([240, 150, 84], [96, 52, 74]), FINE.0 as usize, t, part);
    image
}

/// Un ciel, un soleil et une colline : de quoi voir ce que change une couleur ou un passage.
fn paysage(ciel: [u8; 3], sol: [u8; 3]) -> Vec<u8> {
    let (l, h) = (FINE.0 as f32, FINE.1 as f32);
    (0..FINE.0 * FINE.1).flat_map(|i| {
        let (x, y) = ((i % FINE.0) as f32, (i / FINE.0) as f32);
        let [r, v, b] = if y > h * (0.72 - 0.16 * (x / l * std::f32::consts::PI).sin()) {
            sol
        } else if (x - l * 0.74).hypot(y - h * 0.28) < h * 0.13 {
            [252, 226, 120]
        } else {
            ciel.map(|c| c.saturating_add((y / h * 60.0) as u8))
        };
        [r, v, b, 255]
    }).collect()
}

/// L'image d'un élément du panneau, ou le signe « aucun ».
pub fn image(s: &Etat, quoi: Quoi, (l, h): (f32, f32)) -> El {
    let rang = |i: Option<usize>| i.expect("dans la liste complète");
    let vue = match quoi {
        Quoi::Element(i) => Some(DESSINS.with(|v| v[i].clone())),
        Quoi::Transition(Some(t)) => Some(PASSAGES.with(|v| v[rang(Transition::TOUTES.iter().position(|x| *x == t))].clone())),
        Quoi::Filtre(Some(f)) => Some(COULEURS.with(|v| v[rang(StyleFiltre::TOUS.iter().position(|x| *x == f))].clone())),
        _ => None,
    };
    let e = el().size(l, h).fill(Color::srgb(0x17181c));
    match vue {
        Some(v) => e.pixels_fit(&v, SurfaceFit::Fill),
        None => e.center().fill(s.theme.champ).child(icon(&ic::AUCUN, 22.0).color(s.theme.encre)),
    }
}

// ---- panneau

/// L'onglet Éléments de la colonne de gauche.
pub fn panneau(s: &Etat) -> El {
    let th = &s.theme;
    let rayons: [(Rayon, &'static str, &'static Icon); 4] = [
        (Rayon::Formes, "Formes", &ic::FLECHE), (Rayon::Autocollants, "Autocollants", &ic::SOURIRE),
        (Rayon::Transitions, "Transitions", &ic::ENCHAINE), (Rayon::Filtres, "Filtres", &ic::GOUTTE),
    ];
    let large = (s.cotes.get().0 - MARGES - 6.0) / 2.0;
    let choix = row().w_full().flex_wrap().gap(6.0).children(rayons.into_iter().map(|(v, nom, icone)| {
        bouton(&format!("elements/{nom}"), Some(icone), nom).fort_si(s.elements == v)
            .el(th, move |s: &mut Etat| s.elements = v).w(large).px(0.0).role("tab").checked(s.elements == v)
    }));
    let vide = s.projet().duree() == 0;
    let (aide, tuiles): (_, Vec<El>) = match s.elements {
        v @ (Rayon::Formes | Rayon::Autocollants) => {
            let rangs = if v == Rayon::Formes { 0..FORMES } else { FORMES..MODELES.len() };
            let poser = |i: usize| tuile(s, Quoi::Element(i), MODELES[i].nom, false, !vide, move |s: &mut Etat| s.ajouter_element(i, s.position));
            ("Cliquez pour le poser à la barre de lecture, ou glissez-le dans la timeline.", rangs.map(poser).collect())
        }
        Rayon::Transitions => {
            let la = s.jointure_visee().and_then(|id| s.projet().place_du_clip(id)).filter(|p| p.entree > 0).map(|p| p.clip.transition);
            let toutes = std::iter::once(None).chain(Transition::TOUTES.into_iter().map(Some));
            ("Entre deux clips. Cliquez, ou glissez-la sur la jointure.", toutes.map(|t| {
                tuile(s, Quoi::Transition(t), t.map_or("Aucune", nom_transition), t == la, !vide, move |s: &mut Etat| {
                    s.poser_transition(t, None);
                    s.revoir_la_transition();
                })
            }).collect())
        }
        Rayon::Filtres => {
            let la = s.clip_du_filtre().and_then(|id| s.projet().clips.iter().find(|c| c.id == id)).and_then(|c| c.filtre).map(|f| f.style);
            let tous = std::iter::once(None).chain(StyleFiltre::TOUS.into_iter().map(Some));
            ("Sur le clip choisi. Cliquez, ou glissez-le sur un clip.", tous.map(|f| {
                tuile(s, Quoi::Filtre(f), f.map_or("Aucun", nom_filtre), f == la, !vide, move |s: &mut Etat| s.poser_filtre(f, None))
            }).collect())
        }
    };
    let phrase = if vide { "Importez d'abord une vidéo ou une photo dans Médias." } else { aide };
    col().child(choix)
        .child(row().w_full().flex_wrap().gap(6.0).children(tuiles))
        .child(mot(phrase, 14.0, 500.0, th.attenue).wrap())
}

fn tuile(s: &Etat, quoi: Quoi, nom: &'static str, choisi: bool, actif: bool, action: impl Fn(&mut Etat) + 'static) -> El {
    let th = &s.theme;
    let (fond, encre) = if choisi && actif { (th.choix, th.sur_choix) } else { (th.bouton, th.encre) };
    let e = col().size(TUILE.0, TUILE.1).fill(fond).items_center()
        .child(image(s, quoi, IMAGE))
        .child(row().h(TUILE.1 - IMAGE.1).items_center().child(mot(nom, 12.0, 600.0, encre)));
    let e = appuyable(e, &format!("element/{nom}"), nom, actif, th, action).checked(choisi && actif);
    if actif { attrapable(e, quoi) } else { e }
}

// ---- dans les réglages d'un clip

/// Le filtre du clip, de quoi en changer, et sa force.
pub fn reglage_du_filtre(s: &Etat, c: &Clip) -> El {
    let th = &s.theme;
    let id = c.id;
    let nom = c.filtre.map_or("Choisir un filtre", |f| nom_filtre(f.style));
    let choisir = bouton("reglage/filtre", Some(&ic::GOUTTE), nom).aide("Voir les filtres de couleur, à gauche")
        .el(th, |s: &mut Etat| s.voir_les_elements(Rayon::Filtres)).w_full();
    let force = c.filtre.map(|f| {
        Curseur { cle: "reglage/filtre-force", nom: "Force du filtre", valeur: f.force, min: 0.0, max: 1.0, unite: Unite::Pourcent, repos: Some(1.0) }
            .el(th, s.dedans(), move |s: &mut Etat, force: f32, fini| s.regler(id, "filtre", Action::Filtrer { id, style: Some(f.style), force }, fini))
    });
    col().w_full().gap(12.0).child(bloc(th, "Filtre de couleur", choisir)).children(force)
}

/// Le nom de la transition avec le clip d'avant, et de quoi en changer.
pub fn reglage_de_la_transition(s: &Etat, p: &Place) -> El {
    let nom = if p.entree > 0 { nom_transition(p.clip.transition) } else { "Choisir une transition" };
    let choisir = bouton("reglage/transition", Some(&ic::ENCHAINE), nom).aide("Voir les transitions, à gauche")
        .el(&s.theme, |s: &mut Etat| s.voir_les_elements(Rayon::Transitions)).w_full();
    bloc(&s.theme, "Transition avec le clip d'avant", choisir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::{Glisse, Page, Prise, tests::dossier_d_essai};
    use projet::Genre;
    use std::sync::Arc;

    fn etat(durees: &[Images]) -> Etat {
        dossier_d_essai();
        let mut s = Etat::nouveau(Arc::default());
        for duree in durees {
            s.agir(Action::Importer { chemin: "x".into(), genre: Genre::Video, duree: *duree, a_du_son: true, bruitage: None, proportion: 0.0, calque: None });
        }
        s
    }

    #[test]
    fn chaque_modele_se_pose_se_regle_et_s_enleve() {
        let mut s = etat(&[400]);
        for i in 0..MODELES.len() {
            s.ajouter_element(i, 100);
            let c = s.calque_choisi().expect("choisi aussitôt posé").clone();
            assert_eq!((s.choix, c.debut, c.duree, s.position), (Some(c.scene), 100, 90, 124), "{}", MODELES[i].nom);
            assert_eq!(crate::motion::nom_calque(&c), MODELES[i].nom);
            s.modifier_calque("essai", |c| c.rotation.base = 30.0);
            s.film.finir();
            assert_eq!(s.calque_choisi().unwrap().rotation.base, 30.0);
            s.supprimer();
            assert!(s.message.is_none() && s.confort.annonce.is_none() && s.projet().scenes.is_empty() && s.projet().calques.is_empty());
        }
        // Dupliqué, il devient indépendant ; étiré, il garde son début.
        s.ajouter_element(0, 0);
        let premier = s.choix.unwrap();
        s.dupliquer();
        assert!(s.choix != Some(premier) && s.projet().copies(premier).count() == 1);
        s.choisir(Some(premier));
        (s.echelle, s.aimant) = (1.0, false);
        s.glisse = Some(Glisse { id: premier, prise: Prise::Droite, ecart: 0 });
        s.glisser(30.0);
        s.lacher(false);
        assert_eq!(s.projet().bornes(premier), (0, 120));
        s.ouvrir_page(Page::Motion);
        assert!(s.scene.is_none(), "un élément ne s'ouvre pas comme une scène");
    }

    #[test]
    fn un_clic_vise_le_clip_choisi_sinon_celui_qu_on_voit() {
        let mut s = etat(&[100, 200, 300]);
        let ids: Vec<_> = s.projet().clips.iter().map(|c| c.id).collect();
        s.choisir(None);
        s.position = 150;
        s.poser_filtre(Some(StyleFiltre::Froid), None);
        assert_eq!((s.choix, s.projet().clips[1].filtre), (Some(ids[1]), Some(Filtre { style: StyleFiltre::Froid, force: 1.0 })));
        s.agir(Action::Filtrer { id: ids[1], style: Some(StyleFiltre::Froid), force: 0.4 });
        s.poser_filtre(Some(StyleFiltre::Vif), None);
        assert_eq!(s.projet().clips[1].filtre, Some(Filtre { style: StyleFiltre::Vif, force: 0.4 }), "sa force reste");
        s.choisir(Some(ids[2]));
        s.poser_filtre(Some(StyleFiltre::Nuit), None);
        assert!(s.projet().clips[2].filtre.is_some() && s.position == 300, "on va voir le clip");
        s.poser_filtre(None, None);
        assert!(s.projet().clips[2].filtre.is_none());

        // La transition se met au début du clip choisi, à la fin du premier, ou à la jointure la plus proche.
        for (choisi, position, rang) in [(Some(ids[2]), 0, 2), (Some(ids[0]), 500, 1), (None, 280, 2)] {
            s.choisir(choisi);
            s.position = position;
            s.poser_transition(Some(Transition::Volet), None);
            let c = &s.projet().clips[rang];
            assert_eq!((c.transition, c.enchaine, s.choix), (Transition::Volet, 30, Some(c.id)));
            s.poser_transition(None, None);
            assert_eq!(s.projet().duree(), 600);
        }
        let mut seul = etat(&[100]);
        seul.poser_transition(Some(Transition::Rond), None);
        assert!(seul.message.is_some());
    }

    #[test]
    fn les_petites_images_sont_toutes_differentes() {
        let mut vues: Vec<_> = MODELES.iter().map(dessiner).collect();
        vues.extend(Transition::TOUTES.into_iter().map(a_mi_chemin));
        for (i, v) in vues.iter().enumerate() {
            assert!(v.len() == (FINE.0 * FINE.1 * 4) as usize && !vues[..i].contains(v), "{i}");
        }
    }
}
