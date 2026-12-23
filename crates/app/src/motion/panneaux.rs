//! Ce que montrent les colonnes de la page Motion : ajouter, régler, animer.

use super::apercu::{self, HAUT, TUILE, pastille};
use super::matiere;
use super::{cle_a, losange, mettre, nom, oter_cle, oter_couleur};
use crate::etat::{Etat, Page};
use crate::icones as ic;
use crate::theme::{Curseur, Unite, appuyable, bouton, mot};
use crate::vue::{champ_texte, couleurs, grand_titre, rgb};
use projet::{Action, Calque, Effet, Forme, Moment, Piste, Propriete};
use rune::{Color, El, Icon, ScrollSpec, Shape, Tx, col, el, icon, row};

fn nom_effet(e: Effet, m: Moment) -> &'static str {
    let part = m == Moment::Sortie;
    match e {
        Effet::Fondu if part => "Disparaît",
        Effet::Fondu => "Apparaît",
        Effet::Gauche if part => "À gauche",
        Effet::Gauche => "De gauche",
        Effet::Droite if part => "À droite",
        Effet::Droite => "De droite",
        Effet::Haut if part => "En haut",
        Effet::Haut => "Du haut",
        Effet::Bas if part => "En bas",
        Effet::Bas => "Du bas",
        Effet::Rebondit if part => "Élan",
        Effet::Rebondit => "Rebondit",
        Effet::Monte if part => "Descend",
        Effet::Monte => "Monte",
        Effet::Grandit if part => "Rétrécit",
        Effet::Grandit => "Grandit",
        Effet::Zoom => "Zoom",
        Effet::Tourne => "Tourne",
        Effet::Tombe => "Tombe",
        Effet::Balance => "Balance",
        Effet::Etire if part => "S'aplatit",
        Effet::Etire => "S'étire",
        Effet::Deroule if part => "S'enroule",
        Effet::Deroule => "Se déroule",
        Effet::Pivote => "Pivote",
        Effet::Gelatine => "Gélatine",
        Effet::Devoile if part => "Se cache",
        Effet::Devoile => "Se dévoile",
        Effet::Flou if part => "Se trouble",
        Effet::Flou => "Se précise",
        Effet::Lettres => "Lettres",
        Effet::Mots => "Mots",
        Effet::Machine if part => "S'efface",
        Effet::Machine => "Machine",
        Effet::Curseur => "Curseur",
        Effet::LettresGrandissent => "Gonflent",
        Effet::LettresTournent => "Tournoient",
        Effet::Eparpille if part => "S'éparpille",
        Effet::Eparpille => "S'assemble",
        Effet::Compteur => "Compteur",
        Effet::Flotte => "Flotte",
        Effet::Pulse => "Bat",
        Effet::Tremble => "Tremble",
        Effet::TourneSansFin => "Tournoie",
        Effet::ZoomLent => "Zoom lent",
        Effet::Berce => "Se berce",
        Effet::Clignote => "Clignote",
        Effet::Saute => "Saute",
        Effet::Secoue => "Secoue",
        Effet::VaEtVient => "Va-et-vient",
        Effet::Battement => "Battement",
        Effet::Vague => "Vague",
    }
}

/// Une tuile à cliquer pour donner un effet. Survolée, elle le joue. Un second clic l'enlève.
pub fn tuile_effet(s: &Etat, e: Effet, moment: Moment, choisi: bool, action: fn(&mut Etat, Effet)) -> El {
    let th = &s.theme;
    let encre = apercu::encre(s, e);
    let image = el().absolute(0.0, 0.0).size(TUILE, HAUT);
    let image = if s.motion.apercu.joue(e, moment) { image.live_shape(&s.motion.apercu.forme) } else { image.shape(apercu::dessin(e, moment, encre)) };
    let nom = nom_effet(e, moment);
    let tuile = col().size(TUILE, HAUT).clip_soft(0.0).fill(if choisi { th.choix } else { th.bouton }).justify_end().items_center().pb(4.0)
        .child(image)
        .child(mot(nom, 13.0, 600.0, encre));
    let aide = if choisi { format!("{nom}, en place : un clic l'enlève") } else { nom.into() };
    appuyable(tuile, &format!("effet/{e:?}"), &aide, true, th, move |s: &mut Etat| action(s, e)).checked(choisi)
        .on_hover_change(move |s: &mut Etat, dedans, _| apercu::survoler(s, e, moment, dedans))
        .on_focus_change(move |s: &mut Etat, dedans, tx: &mut Tx| apercu::survoler(s, e, moment, dedans && tx.focus_visible()))
}

static FORMES: [(Forme, &str, &Icon); 12] = [
    (Forme::Rond, "Rond", &ic::ROND), (Forme::Carre, "Carré", &ic::CARRE), (Forme::Triangle, "Triangle", &ic::TRIANGLE),
    (Forme::Etoile, "Étoile", &ic::ETOILE), (Forme::Fleche, "Flèche", &ic::FLECHE), (Forme::Trait, "Trait", &ic::TRAIT),
    (Forme::Anneau, "Anneau", &ic::ANNEAU), (Forme::Cadre, "Cadre", &ic::CADRE), (Forme::Coeur, "Cœur", &ic::COEUR),
    (Forme::Bulle, "Bulle", &ic::BULLE), (Forme::Hexagone, "Hexagone", &ic::HEXAGONE), (Forme::Lueur, "Lueur", &ic::LUEUR),
];

pub fn gauche(s: &Etat) -> El {
    let th = &s.theme;
    let tuile = |titre: &'static str, icone| {
        col().size(TUILE, HAUT).fill(th.bouton).center().gap(3.0).child(icon(icone, 20.0).color(th.encre)).child(mot(titre, 14.0, 600.0, th.encre))
    };
    let ajouter = |forme: Forme, titre: &'static str, icone, aide: &'static str| {
        appuyable(tuile(titre, icone), titre, aide, true, th, move |s: &mut Etat| s.ajouter_calque(forme))
    };
    let photo = appuyable(tuile("Photo", &ic::PHOTO), "Photo", "Photo", true, th, |s: &mut Etat, tx: &mut Tx| s.demander_fichiers(Piste::Motion, tx));
    let camera = appuyable(
        row().w_full().h(44.0).gap(8.0).center().fill(th.bouton).child(icon(&ic::CAMERA, 20.0).color(th.encre)).child(mot("Caméra", 15.0, 600.0, th.encre)),
        "Caméra", "Caméra : la scène prend de la profondeur", true, th, |s: &mut Etat| s.ajouter_calque(Forme::Camera),
    );
    let contenu = col().w_full().padding(12.0).gap(10.0)
        .child(grand_titre(th, "Ajouter"))
        .child(row().w_full().flex_wrap().gap(6.0)
            .child(ajouter(Forme::Texte, "Texte", &ic::TEXTE, "Texte")).child(photo).child(ajouter(Forme::Fond, "Fond", &ic::FOND, "Fond"))
            .children(FORMES.iter().map(|(forme, titre, icone)| ajouter(*forme, titre, *icone, titre))))
        .child(camera)
        .child(bouton("motion/pretes", Some(&ic::ANIMATION), "Scènes toutes prêtes").el(th, |s: &mut Etat| s.voir_les_pretes()).w_full())
        .children(crate::plugins::boutons_motion(s))
        .child(mot("Cliquez : il se pose au milieu de l'image, à la tête de lecture.", 14.0, 500.0, th.attenue).wrap());
    col().key("motion/gauche").w(s.cotes.get().0).shrink_by(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default()).child(contenu)
}

/// Choisir quand joue l'effet. Un point dit où il y en a déjà un.
pub fn onglets(s: &Etat, ouvert: Moment, moments: &[(Moment, &'static str, bool)]) -> El {
    let th = &s.theme;
    row().w_full().children(moments.iter().map(|&(m, titre, mis)| {
        let choisi = ouvert == m;
        // « En continu » est plus long : sa part aussi.
        let e = row().grow(if m == Moment::Continu { 1.3 } else { 1.0 }).h(36.0).gap(5.0).items_center().justify_center()
            .border_sides([0.0, 0.0, 4.0, 0.0], if choisi { th.choix } else { th.ligne })
            .child(mot(titre, 15.0, 700.0, if choisi { th.encre } else { th.attenue }))
            .children(mis.then(|| pastille(s)));
        let aide = if mis { format!("{titre}, un effet est posé") } else { titre.into() };
        appuyable(e, &format!("moment/{titre}"), &aide, true, th, move |s: &mut Etat| s.motion.moment = m).role("tab")
    }))
}

/// Entrée, sortie, en continu : les effets prêts du calque choisi.
pub fn animations(s: &Etat) -> El {
    let th = &s.theme;
    let Some(k) = s.calque_choisi() else { return col() };
    let ouvert = s.motion.moment;
    let mut c = col().w_full().gap(10.0).child(onglets(s, ouvert, &[
        (Moment::Entree, "Entrée", k.entree.is_some()),
        (Moment::Sortie, "Sortie", k.sortie.is_some()),
        (Moment::Continu, "En continu", k.continu.is_some()),
    ]));
    let actuel = s.effet_en_place();
    // Toujours là : poser un effet ne déplace pas les tuiles, le second clic tombe au même endroit.
    c = c.child(row().w_full().gap(6.0)
        .child(bouton("passage/revoir", Some(&ic::LIRE), "Revoir").aide("Revoir l'animation").actif(actuel.is_some()).el(th, |s: &mut Etat| s.revoir_effet()).w(120.0))
        .child(bouton("passage/enlever", Some(&ic::CORBEILLE), "Enlever").aide("Enlever l'animation").actif(actuel.is_some()).el(th, |s: &mut Etat| s.animer(None)).w(120.0)));
    // Un effet déjà en place reste montré, même s'il ne va plus au calque.
    let proposes: Vec<_> = k.effets(ouvert, s.plein(k)).collect();
    let montres = ouvert.effets().iter().copied().filter(|e| proposes.contains(e) || actuel == Some(*e));
    c = c.child(row().w_full().flex_wrap().gap(6.0).children(montres.map(|e| tuile_effet(s, e, ouvert, actuel == Some(e), |s, e| s.basculer_effet(e)))));
    if let Some(p) = s.passage() {
        let id = k.id;
        // L'entrée et la sortie se partagent la durée du calque.
        let max = ((k.duree / 2) as f32 / 30.0).clamp(0.2, 3.0);
        c = c.child(Curseur { cle: "passage/duree", nom: "Durée", valeur: (p.duree as f32 / 30.0).min(max), min: 0.1, max, unite: Unite::Secondes, repos: None }
            .el(th, s.dedans(), move |s: &mut Etat, v: f32, fini| {
                let duree = Some((v * 30.0).round() as u32);
                s.regler(id, "durée de l'effet", Action::AnimerCalque { id, moment: ouvert, effet: Some(p.effet), duree }, fini);
                if fini {
                    s.revoir_effet();
                }
            }));
    }
    c.children(matiere::vitesse(s)).children(crate::sons::bouton_effet(s))
}

// ---- réglages

pub fn reglages_calque(s: &Etat, k: &Calque, mut c: El) -> El {
    let th = &s.theme;
    let t = s.moment(k);
    // Sur un élément du montage, la souris place, et rien ne montre les losanges.
    let montage = s.page == Page::Montage;
    if let Some(x) = s.motion.teinte.and_then(|i| k.couleurs.get(i)) {
        let dessin = Shape::new().fill(losange(12.0, 12.0, 12.0), th.exporter).fill(losange(12.0, 12.0, 8.0), rgb(x.couleur));
        let phrase = if x.t == t { "Losange de couleur choisi" } else { "Losange choisi, ailleurs" };
        c = c.child(row().w_full().h(38.0).gap(8.0).items_center()
            .child(el().size(24.0, 24.0).shape(dessin))
            .child(mot(phrase, 15.0, 600.0, th.encre).wrap().grow(1.0).min_w(0.0))
            .child(bouton("losange/enlever", None, "Enlever").aide("Enlever ce losange de couleur").el(th, |s: &mut Etat| s.enlever_cle())));
    }
    let mut polices = None;
    if k.forme == Forme::Texte {
        c = c.child(champ_texte(s, "Texte du calque", |s, texte| s.modifier_calque("texte", |c| c.texte = texte)));
        polices = Some(row().w_full().flex_wrap().gap(6.0).children(rendu::POLICES.into_iter().map(|(famille, n)| {
                bouton(famille, None, n).fort_si(k.police == famille).el(th, move |s: &mut Etat| {
                    s.modifier_calque("police", |c| c.police = famille.into());
                    s.film.finir();
                })
            })));
    }
    c = c.child(matiere::teintes(s, k, || {
        let i = k.couleurs.iter().position(|c| c.t == t);
        let losange = bouton_losange(s, "Couleur", i.is_some(), move |s: &mut Etat| {
            s.modifier_calque("losange", |c| match i {
                Some(i) => oter_couleur(c, i),
                None => c.poser_couleur(t, c.teinte(t)),
            });
            s.film.finir();
            // Celui qu'on vient de poser est choisi : la fiche propose de l'enlever.
            let pose = s.calque_choisi().and_then(|c| c.couleurs.iter().position(|k| k.t == t));
            (s.motion.cle, s.motion.teinte) = (None, pose);
        });
        couleurs(s, k.teinte(t), (!montage).then_some(losange), |s, rvb| {
            let Some(t) = s.calque_choisi().map(|c| s.moment(c)) else { return };
            s.modifier_calque("couleur", |c| if c.couleurs.is_empty() { c.couleur = rvb } else { c.poser_couleur(t, rvb) });
        })
    }));
    if let Some(normale) = k.forme.epaisseur() {
        let curseur = Curseur { cle: "epaisseur", nom: "Épaisseur", valeur: k.epaisseur() as f32, min: 0.01, max: 0.5, unite: Unite::Pourcent, repos: Some(normale as f32) };
        c = c.child(curseur.el(th, s.dedans(), |s: &mut Etat, v: f32, fini| {
            s.modifier_calque("épaisseur", |c| c.epaisseur = f64::from(v).clamp(0.01, 0.5));
            if fini {
                s.film.finir();
            }
        }));
    }
    // L'étirement et la transparence servent moins : derrière « Avancé ».
    // Sans caméra, la distance ne change rien. Un fond reste au loin.
    let filme = !montage && k.forme != Forme::Fond && s.projet().camera(k.scene).is_some();
    let rare = |p: &Propriete| matches!(p, Propriete::Largeur | Propriete::Opacite) || montage && matches!(p, Propriete::X | Propriete::Y);
    let (rares, courants): (Vec<_>, Vec<_>) = Propriete::TOUTES.into_iter().filter(|p| *p != Propriete::Profondeur || filme).partition(rare);
    let avance = bouton("motion/avance", Some(if s.avance { &ic::BAS } else { &ic::DROITE }), "Avancé").el(th, |s: &mut Etat| s.avance = !s.avance);
    let mut avance = Some(col().w_full().gap(14.0).items_start().child(avance).children(polices.filter(|_| s.avance)).children(matiere::trainee(s, k).filter(|_| s.avance)));
    for p in courants.into_iter().chain(rares.into_iter().filter(|_| s.avance)) {
        if rare(&p) && avance.is_some() {
            c = matiere::lumiere(s, k, c).children(avance.take());
        }
        let (min, max, repos) = match p {
            Propriete::X | Propriete::Y => (-0.5, 1.5, Some(0.5)),
            Propriete::Taille => (0.0, 2.0, None),
            Propriete::Largeur => (0.1, 4.0, Some(1.0)),
            Propriete::Rotation => (-180.0, 180.0, Some(0.0)),
            Propriete::Opacite => (0.0, 1.0, Some(1.0)),
            Propriete::Profondeur => (-0.7, 3.0, Some(0.0)),
        };
        let unite = if p == Propriete::Rotation { Unite::Degres } else { Unite::Pourcent };
        let curseur = Curseur { cle: nom(p), nom: nom(p), valeur: k.valeur(p).a(t) as f32, min, max, unite, repos }
            .el(th, s.dedans() - if montage { 0.0 } else { 46.0 }, move |s: &mut Etat, v: f32, fini| {
                s.modifier_calque(nom(p), |c| mettre(c, p, t, f64::from(v)));
                if fini {
                    s.film.finir();
                }
            });
        let posee = cle_a(k, p, t).is_some();
        let bouton = bouton_losange(s, nom(p), posee, move |s: &mut Etat| {
            s.modifier_calque("losange", |c| {
                if posee { oter_cle(c, p, t) } else { c.poser_cle(p, t, c.valeur(p).a(t)) }
            });
            s.film.finir();
            (s.motion.cle, s.motion.teinte) = ((!posee).then_some((p, t)), None);
        });
        c = c.child(row().w_full().gap(8.0).items_end().child(curseur).children((!montage).then_some(bouton)));
    }
    if avance.is_some() { matiere::lumiere(s, k, c).children(avance) } else { c }
}

/// Pose ou enlève une image clé à la tête de lecture.
fn bouton_losange(s: &Etat, nom: &str, posee: bool, action: impl Fn(&mut Etat) + 'static) -> El {
    let th = &s.theme;
    let dessin = if posee { Shape::new().fill(losange(19.0, 19.0, 8.0), th.sur_choix) } else {
        let l = losange(19.0, 19.0, 7.0);
        Shape::new().stroke([l[0], l[1], l[2], l[3], l[0], l[1]], 2.0, th.encre)
    };
    let e = el().size(38.0, 38.0).fill(if posee { th.choix } else { th.bouton }).shape(dessin);
    let aide = format!("{} une image clé pour {nom}", if posee { "Enlever" } else { "Poser" });
    appuyable(e, &format!("losange/{nom}"), &aide, true, th, action).checked(posee).help(&*aide)
}

/// Couleur d'un calque dans les listes. Une photo n'en a pas.
pub fn teinte(k: &Calque, sinon: Color) -> Color {
    if k.forme == Forme::Image { sinon } else { rgb(k.teinte(0)) }
}
