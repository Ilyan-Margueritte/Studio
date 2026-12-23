//! La page IA : la discussion à gauche, le film en grand, tout ce qui est construit dessous. À droite, les
//! réglages de ce qu'on a choisi, et seulement lui.

use super::vue::{au_centre, compte, discussion, phrase, saisie};
use super::{Etape, Etat};
use crate::etat::nom;
use crate::icones as ic;
use crate::motion::{self, nom_calque};
use crate::scenes::{PRETES, Sujet, image};
use crate::theme::{Allure, Theme, appuyable, bouton, mot, temps};
use crate::timeline::nom_scene;
use crate::vue::{ecran, grand_titre, reglages, rgb};
use ia::Outil;
use projet::{Action, Format, Genre, Id, Images, Piste, Projet};
use rune::{Color, Cx, El, Icon, ScrollSpec, SurfaceFit, Tx, col, el, icon, row, spacer};

/// Un clic part tout de suite : la scène toute prête montrée, le nom, et une demande bien écrite.
const DEPARTS: [(&str, &str, &str); 6] = [
    ("Affiche", "Une intro", "Crée une intro animée de 4 secondes pour ma vidéo, avec un titre très fort et un second texte plus petit."),
    ("Soleil", "Une annonce", "Crée une annonce animée de 10 secondes en trois scènes : une accroche, la nouveauté, puis quoi faire."),
    ("Liste", "Trois idées", "Crée une vidéo animée de 12 secondes qui présente trois idées, une par scène, avec un gros chiffre à chaque fois."),
    ("Citation", "Une citation", "Crée une scène animée de 6 secondes avec une belle citation courte sur le voyage et son auteur."),
    ("Compte à rebours", "Un compte à rebours", "Crée un compte à rebours animé de 5 à 1, une couleur par chiffre, puis le mot « Partez ! »."),
    ("Merci", "Un écran de fin", "Crée un écran de fin animé de 5 secondes qui remercie et invite à s'abonner."),
];
pub const PLUGIN: &str = "Crée un plugin pour les anniversaires : j'écris un prénom et un âge, et il fait une scène animée.";
/// Largeur et hauteur de l'image d'une carte du plan.
const CARTE: (f32, f32) = (124.0, 70.0);
// shortcut: au-delà, la bande ne dit plus rien et coûte à dessiner ; le montage montre tout.
const CARTES_MAX: usize = 60;

/// Largeur de la discussion.
pub fn largeur(fenetre: f32) -> f32 {
    (fenetre * 0.28).clamp(280.0, 380.0)
}

/// Une proposition se garde ou se refuse avant de régler quoi que ce soit.
pub fn a_droite(s: &Etat) -> bool {
    s.choix.is_some() && s.ia.proposition.is_none() && !sans_assistant(s)
}

fn sans_assistant(s: &Etat) -> bool {
    s.ia.trouves.as_ref().is_some_and(Vec::is_empty)
}

pub fn page(s: &Etat, cx: &Cx<Etat>) -> El {
    let corps = row().w_full().grow(1.0).min_h(0.0).gap(4.0).items_stretch();
    // Ce que l'en-tête laisse : de quoi centrer ce qui est plus petit.
    let haut = cx.window_size().1 - 58.0;
    if sans_assistant(s) {
        return corps.child(installer(s, haut));
    }
    let vide = s.vu().duree() == 0;
    let film = if vide { depart(s, cx.window_size().0 - largeur(cx.window_size().0), haut) } else { ecran(s, cx).w_full() };
    let centre = col().grow(1.0).min_w(0.0).min_h(0.0).gap(4.0).child(film)
        .children(s.ia.proposition.is_some().then(|| barre(s, cx.window_size().0 >= 1170.0)))
        .children(plan(s));
    corps.child(discussion(s)).child(centre).children(a_droite(s).then(|| construit(s)))
}

/// Le film est vide : de quoi commencer en un clic.
fn depart(s: &Etat, large: f32, haut: f32) -> El {
    let th = &s.theme;
    let zone = col().key("ia/depart").w_full().grow(1.0).min_h(0.0).fill(th.ecran).scroll(ScrollSpec::default());
    let haut = if s.projet().scenes.is_empty() { haut } else { haut - 138.0 };
    let fond = col().w_full().min_h(haut).center().padding(16.0).gap(14.0);
    if let Some((_, t)) = &s.ia.attente {
        return zone.child(fond
            .child(mot(format!("Votre film se prépare… {} s", t.seconde), 24.0, 800.0, th.encre).role("status"))
            .child(mot("Il s'affichera ici. Vous le regarderez avant de le garder.", 16.0, 500.0, th.attenue)));
    }
    // Les départs restent petits : le champ passe d'abord.
    let l = ((large - 60.0) / 3.0).min(((haut - 340.0) / 2.0 - 30.0) * 16.0 / 9.0).clamp(150.0, 200.0).floor();
    let champ = (large - 40.0).min(560.0);
    let tuiles = DEPARTS.into_iter().filter_map(|(prete, titre, demande)| {
        let i = PRETES.iter().position(|x| x.nom == prete)?;
        let e = col().w(l).pb(6.0).gap(6.0).fill(th.panneau)
            .child(image(s, Sujet::Prete(i), l, l * 9.0 / 16.0))
            .child(row().px(8.0).child(mot(titre, 15.0, 600.0, th.encre)));
        Some(appuyable(e, &format!("ia/depart/{prete}"), titre, true, th, move |s: &mut Etat| _ = s.demander_a_l_ia(demande.into())).help(demande))
    });
    let format = |f: Format, titre: &'static str, aide: &'static str| {
        bouton(titre, None, titre).aide(aide).fort_si(s.projet().format == f).el(th, move |s: &mut Etat| _ = s.agir(Action::ChangerFormat { format: f }))
    };
    zone.child(fond
        .child(mot("Que voulez-vous créer ?", 24.0, 800.0, th.encre))
        .children(au_centre(s).then(|| col().w(champ).gap(8.0).children(saisie(s, champ))))
        .child(mot("Ou un exemple, si vous voulez", 15.0, 600.0, th.attenue))
        .child(row().w(l * 3.0 + 24.0).flex_wrap().gap(12.0).children(tuiles))
        .child(row().gap(8.0)
            .child(format(Format::Paysage, "16:9", "Format large, pour YouTube"))
            .child(format(Format::Portrait, "9:16", "Format vertical, pour téléphone"))
            .child(bouton("ia/depart/importer", Some(&ic::FILM), "Importer").aide("Ajouter vos vidéos et vos photos")
                .el(th, |s: &mut Etat, tx: &mut Tx| s.demander_fichiers(Piste::Video, tx)))
            .child(bouton("ia/depart/plugin", Some(&ic::PLUS), "Créer un plugin").aide("Un nouvel outil pour Studio, fait pour vous")
                .el(th, |s: &mut Etat| _ = s.demander_a_l_ia(PLUGIN.into())))))
}

/// Juste sous l'image : comparer, puis décider.
fn barre(s: &Etat, large: bool) -> El {
    let th = &s.theme;
    let montree = s.ia.proposition.as_ref().is_some_and(|p| p.montree);
    let voir = |cle: &'static str, nom: &'static str, aide: &'static str, oui: bool| {
        bouton(cle, None, nom).aide(aide).fort_si(montree == oui).el(th, move |s: &mut Etat| s.montrer_proposition(oui))
    };
    row().key("ia/barre").w_full().h(54.0).shrink_by(0.0).px(12.0).gap(8.0).items_center().fill(th.panneau)
        .children(large.then(|| mot("Proposition", 17.0, 700.0, th.encre)))
        .child(row().child(voir("ia/avant", "Avant", "Montrer le film actuel", false)).child(voir("ia/apres", "Après", "Montrer le film changé", true)))
        .child(spacer())
        .child(bouton("ia/autre", Some(&ic::REFAIRE), if large { "Une autre version" } else { "Autre" }).aide("Demander une autre version")
            .el(th, |s: &mut Etat| _ = s.demander_a_l_ia("Propose une autre version, vraiment différente.".into())))
        .child(bouton("ia/refuser", None, "Refuser").el(th, |s: &mut Etat| s.refuser()))
        .child(bouton("ia/garder", None, "Garder").allure(Allure::Fort).el(th, |s: &mut Etat| s.garder()))
}

struct Carte {
    id: Id,
    debut: Images,
    duree: Images,
    nom: String,
    icone: &'static Icon,
    image: El,
    /// Pas encore dans le film : une scène qui attend dans Médias.
    rangee: bool,
}

/// Nouveau ou changé par la proposition.
fn marque(avant: &Projet, apres: &Projet, id: Id) -> Option<&'static str> {
    fn dans<T: PartialEq>(a: &[T], b: &[T], est: impl Fn(&T) -> bool) -> Option<&'static str> {
        let b = b.iter().find(|x| est(x))?;
        match a.iter().find(|x| est(x)) {
            None => Some("Nouveau"),
            Some(a) => (a != b).then_some("Modifié"),
        }
    }
    let scene = apres.scenes.iter().any(|x| x.id == id).then(|| {
        if !avant.scenes.iter().any(|x| x.id == id) {
            return Some("Nouveau");
        }
        (avant.contenu(id) != apres.contenu(id) || avant.bornes(id) != apres.bornes(id)).then_some("Modifié")
    });
    scene.flatten().or_else(|| dans(&avant.clips, &apres.clips, |x| x.id == id))
        .or_else(|| dans(&avant.titres, &apres.titres, |x| x.id == id))
        .or_else(|| dans(&avant.musiques, &apres.musiques, |x| x.id == id))
}

/// Tout ce qu'il y a dans le film, dans l'ordre où on le voit.
fn cartes(s: &Etat) -> Vec<Carte> {
    let (th, p, (l, h)) = (&s.theme, s.vu(), CARTE);
    let pose = |x: &projet::Scene, rangee: bool| {
        let (debut, duree) = p.bornes(x.id);
        Carte { id: x.id, debut: if rangee { Images::MAX } else { debut }, duree, nom: nom_scene(s, x.id), icone: &ic::ANIMATION, image: image(s, Sujet::Scene(x.cle()), l, h), rangee }
    };
    let mut v: Vec<Carte> = p.scenes_posees().map(|x| pose(x, false)).collect();
    v.extend(p.scenes_de_medias().into_iter().filter(|x| p.copies(x.id).all(|c| c.rangee) && p.bornes(x.id).1 > 0).map(|x| pose(x, true)));
    v.extend(p.clips_places().map(|(debut, c)| {
        let m = p.media(c.media);
        let vignettes = m.and_then(|m| s.fichiers.get(&m.chemin)).map(|f| &f.vignettes).filter(|v| !v.is_empty());
        let i = if m.is_some_and(|m| m.genre == Genre::Image) { 0 } else { c.depuis as usize / (30 * media::VIGNETTE_TOUTES_LES as usize) };
        let fond = el().size(l, h).fill(th.ecran);
        Carte { id: c.id, debut, duree: c.duree, nom: m.map_or_else(String::new, |m| nom(&m.chemin)), icone: &ic::FILM, rangee: false,
            image: match vignettes { Some(v) => fond.pixels_fit(&v[i.min(v.len() - 1)], SurfaceFit::Fill), None => fond } }
    }));
    let bloc = |fond: Color, dedans: El| row().size(l, h).px(8.0).items_center().justify_center().fill(fond).child(dedans);
    v.extend(p.titres.iter().map(|t| Carte { id: t.id, debut: t.debut, duree: t.duree, nom: t.texte.replace('\n', " "), icone: &ic::TEXTE, rangee: false,
        image: bloc(th.titre, mot(t.texte.replace('\n', " "), 15.0, 700.0, th.sur_titre).truncate().max_w(l - 16.0)) }));
    v.extend(p.musiques.iter().map(|m| {
        let (icone, fond) = if m.piste == Piste::Sons { (&ic::SON, th.son) } else { (&ic::MUSIQUE, th.musique) };
        Carte { id: m.id, debut: m.debut, duree: m.duree, nom: p.media(m.media).map_or_else(String::new, |m| nom(&m.chemin)), icone, rangee: false,
            image: bloc(fond, icon(icone, 24.0).color(th.noir)) }
    }));
    v.sort_by_key(|c| c.debut);
    v.truncate(CARTES_MAX);
    v
}

/// La bande du bas : chaque scène, clip, titre et son. Un clic y va, et l'ouvre à droite.
fn plan(s: &Etat) -> Option<El> {
    let th = &s.theme;
    let cartes = cartes(s);
    if cartes.is_empty() {
        return None;
    }
    let propose = s.ia.proposition.as_ref().filter(|p| p.montree);
    let de = s.calque_choisi().map(|c| c.scene);
    let bande = row().gap(8.0).padding(12.0).children(cartes.into_iter().map(|c| {
        let (id, debut, duree, rangee) = (c.id, c.debut, c.duree, c.rangee);
        let choisi = s.choix == Some(id) || de == Some(id);
        let (fond, encre, sous) = if choisi { (th.choix, th.sur_choix, th.sur_choix) } else { (th.champ, th.encre, th.attenue) };
        let marque = propose.and_then(|_| marque(s.projet(), s.vu(), id)).map(|m| {
            row().absolute(0.0, 0.0).px(6.0).py(2.0).fill(th.choix).child(mot(m, 12.0, 700.0, th.sur_choix))
        });
        let quand = if rangee { "À poser".into() } else { format!("{}, {:.1} s", temps(debut, false), duree as f32 / 30.0).replace('.', ",") };
        let e = col().w(CARTE.0).pb(6.0).gap(3.0).fill(fond)
            .child(el().size(CARTE.0, CARTE.1).child(c.image).children(marque))
            .child(row().w_full().px(6.0).gap(5.0).items_center()
                .child(icon(c.icone, 14.0).color(encre)).child(mot(&c.nom, 14.0, 600.0, encre).truncate().grow(1.0).min_w(0.0)))
            .child(row().px(6.0).child(mot(quand, 13.0, 500.0, sous)));
        let libre = s.ia.proposition.is_none();
        let aide = if rangee { format!("Poser {} dans le film", c.nom) } else { format!("Voir et régler {}", c.nom) };
        appuyable(e, &format!("ia/plan/{id}"), &aide, libre || !rangee, th, move |s: &mut Etat| {
            if rangee {
                return s.poser_scene(id);
            }
            if libre {
                s.choisir(Some(id));
            }
            // Un peu après le milieu : tout est arrivé, rien n'est encore parti.
            s.aller(debut + duree * 3 / 5);
        }).checked(choisi)
    }));
    Some(col().w_full().shrink_by(0.0).fill(th.panneau).child(el().key("ia/plan").w_full().scroll_x().scroll_x_wheel(true).child(bande)))
}

/// Ce qu'on a choisi : une scène et ses calques, un calque, un clip, un titre ou un son.
fn construit(s: &Etat) -> El {
    let (th, p, d) = (&s.theme, s.projet(), s.cotes.get().1);
    let colonne = col().key("ia/construit").w(d).shrink_by(0.0).min_h(0.0).fill(th.panneau);
    if let Some(scene) = s.calque_choisi().map(|c| c.scene) {
        return colonne
            .child(row().w_full().shrink_by(0.0).px(12.0).pt(12.0)
                .child(bouton("ia/scene", Some(&ic::GAUCHE), "Toute la scène").el(th, move |s: &mut Etat| s.choisir(Some(scene))).w_full()))
            .child(motion::fiche(s).grow(1.0));
    }
    let Some(id) = s.choix.filter(|id| p.scenes.iter().any(|x| x.id == *id)) else {
        return colonne.child(reglages(s).grow(1.0))
            .child(row().w_full().shrink_by(0.0).padding(12.0)
                .child(bouton("ia/supprimer", Some(&ic::CORBEILLE), "Supprimer").el(th, |s: &mut Etat| s.supprimer()).w_full()));
    };
    let siens = p.calques.iter().rev().filter(|c| c.scene == id).map(|c| {
        let calque = c.id;
        let e = row().w_full().h(38.0).px(10.0).gap(8.0).items_center().fill(th.champ)
            .child(el().size(16.0, 16.0).fill(rgb(c.couleur)).border(1.0, th.attenue))
            .child(mot(nom_calque(c), 15.0, 600.0, th.encre).truncate().grow(1.0).min_w(0.0))
            .child(icon(&ic::DROITE, 16.0).color(th.attenue));
        appuyable(e, &format!("ia/calque/{calque}"), &format!("Régler {}", nom_calque(c)), true, th, move |s: &mut Etat| s.choisir(Some(calque)))
    });
    colonne.scroll(ScrollSpec::default()).child(col().w_full().padding(12.0).gap(12.0)
        .child(grand_titre(th, &nom_scene(s, id)))
        .child(mot("Cliquez sur un élément pour le changer, ou demandez-le à gauche.", 15.0, 500.0, th.attenue).wrap())
        .child(col().w_full().gap(4.0).children(siens))
        .child(bouton("ia/motion", Some(&ic::ANIMATION), "Modifier dans Motion").el(th, move |s: &mut Etat| s.ouvrir_scene(id)).w_full())
        .child(row().w_full().gap(6.0)
            .child(bouton("ia/renommer", None, "Renommer").el(th, move |s: &mut Etat| s.demander_nom(id)).grow(1.0))
            .child(bouton("ia/enlever", None, "Enlever").aide("L'enlever du film. Elle reste dans Médias.").el(th, |s: &mut Etat| s.supprimer()).grow(1.0)))
        .children(crate::scenes::liens(s, id)))
}

/// Aucun assistant sur ce PC : la page entière sert à en avoir un.
fn installer(s: &Etat, haut: f32) -> El {
    let th = &s.theme;
    let i = &s.ia;
    let zone = col().key("ia/absent").grow(1.0).min_w(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default());
    let fond = col().w_full().min_h(haut).center().padding(24.0).gap(18.0);
    if let (Etape::Installe(o), Some(t)) = (i.etape, &i.installation) {
        return zone.child(fond.child(en_cours(th, o, t.seconde, &i.ligne.lock().expect("jamais empoisonné"))));
    }
    let carte = |o: Outil, fort: bool| {
        let titre = format!("Installer {}", o.nom());
        col().w(320.0).padding(16.0).gap(12.0).fill(th.ecran)
            .child(mot(o.nom(), 19.0, 800.0, th.encre))
            .child(phrase(th, compte(o)))
            .children((!o.recette().automatique).then(|| phrase(th, "Sur ce PC, il s'installe à la main : Studio vous montre comment.")))
            .child(spacer())
            .child(bouton(&format!("ia/installer/{}", o.cle()), Some(&ic::PLUS), &titre).fort_si(fort).el(th, move |s: &mut Etat| {
                s.ouvrir_les_assistants();
                s.ia.etape = Etape::Prevenir(o);
            }).w_full().h(44.0))
    };
    zone.child(fond
        .child(mot("Décrivez votre vidéo, l'IA la monte", 24.0, 800.0, th.encre).wrap())
        .child(mot("Il faut d'abord un assistant sur ce PC. Choisissez-en un.", 16.0, 500.0, th.attenue).wrap())
        .child(row().flex_wrap().justify_center().items_stretch().gap(12.0).children(Outil::TOUS.into_iter().enumerate().map(|(n, o)| carte(o, n == 0))))
        .child(row().gap(12.0).items_center()
            .child(mot("Déjà installé ?", 15.0, 600.0, th.encre))
            .child(bouton("ia/reessayer", None, if i.recherche.is_some() { "Recherche…" } else { "Chercher encore" }).actif(i.recherche.is_none()).el(th, |s: &mut Etat| s.chercher_assistants())))
        .child(mot("Le reste de Studio marche sans assistant et sans Internet.", 14.0, 500.0, th.attenue).wrap()))
}

/// L'installation, dans la page comme dans la fenêtre.
pub fn en_cours(th: &Theme, o: Outil, secondes: u64, ligne: &str) -> El {
    col().max_w(480.0).gap(10.0)
        .child(mot(format!("Installation de {}… {} min {:02} s", o.nom(), secondes / 60, secondes % 60), 16.0, 700.0, th.encre))
        .child(phrase(th, "Cela peut prendre plusieurs minutes. Vous pouvez continuer votre film pendant ce temps."))
        .child(mot(if ligne.is_empty() { "Téléchargement…" } else { ligne }, 14.0, 500.0, th.attenue).max_w(480.0).truncate())
        .child(row().child(bouton("ia/installation/arreter", None, "Arrêter").el(th, |s: &mut Etat| {
            if let Some(t) = &s.ia.installation {
                t.arreter();
            }
        })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_depart_a_son_image_et_la_proposition_dit_ce_qui_change() {
        assert!(DEPARTS.iter().all(|d| PRETES.iter().any(|p| p.nom == d.0)));
        let mut avant = Projet::nouveau(Format::Paysage);
        let garde = avant.appliquer(PRETES[0].creer(Format::Paysage)).unwrap().unwrap();
        let mut apres = avant.clone();
        assert_eq!(marque(&avant, &apres, garde), None);
        let neuve = apres.appliquer(PRETES[1].creer(Format::Paysage)).unwrap().unwrap();
        let mut c = apres.calques.iter().find(|c| c.scene == garde).unwrap().clone();
        c.couleur = [1, 2, 3];
        apres.appliquer(Action::ModifierCalque { calque: c }).unwrap();
        assert_eq!((marque(&avant, &apres, garde), marque(&avant, &apres, neuve)), (Some("Modifié"), Some("Nouveau")));
    }
}
