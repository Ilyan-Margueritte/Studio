//! Les deux colonnes de la page Motion : ajouter et animer, puis régler.

use super::{cle_a, losange, mettre, nom, nom_calque, oter_cle, oter_couleur};
use crate::etat::Etat;
use crate::icones as ic;
use crate::theme::{Allure, Curseur, Unite, appuyable, bouton, mot};
use crate::vue::{MARGES, champ_texte, couleurs, grand_titre, rgb};
use projet::{Action, Calque, Effet, Forme, Moment, Piste, Propriete};
use rune::{Color, El, Icon, ScrollSpec, Shape, Tx, col, el, icon, row};

/// Trois tuiles par rangée : sur un écran de 768 de haut, on doit en voir sans défiler.
const TUILE: f32 = 78.0;
const HAUT: f32 = 54.0;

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
        Effet::TourneSansFin => "Tourne",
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

/// Trois instants de l'effet, du plus pâle au plus net : la tuile montre vraiment ce qu'il fait.
fn dessin(e: Effet, moment: Moment, encre: Color) -> Shape {
    let (cx, cy, r) = (TUILE / 2.0, 19.0, 7.0_f32);
    let mut forme = Shape::new();
    let depart = moment == Moment::Sortie;
    // Un rectangle à sa place, avec son propre mouvement.
    let bloc = |forme: Shape, [x, y]: [f32; 2], [a, b]: [f32; 2], rotation: f64, clair: f32| {
        let (sin, cos) = (rotation.to_radians() as f32).sin_cos();
        let coin = |u: f32, v: f32| [x + u * a * cos - v * b * sin, y + u * a * sin + v * b * cos];
        forme.fill(vec![coin(-1.0, -1.0), coin(1.0, -1.0), coin(1.0, 1.0), coin(-1.0, 1.0)], encre.alpha(clair))
    };
    if e == Effet::Compteur {
        // Trois barres qui montent.
        for (i, haut) in [8.0, 15.0, 24.0].into_iter().enumerate() {
            let i = if depart { 2 - i } else { i } as f32;
            forme = forme.rect([cx - 17.0 + i * 13.0, cy + 12.0 - haut, 9.0, haut], encre.alpha(haut / 24.0));
        }
        return forme;
    }
    if e.decoupe() {
        for i in 0..5 {
            let m = e.morceau(0.6, depart, i, 5).avec(e.lettre_sans_fin(0.9, i * 2));
            let place = [cx - 24.5 + i as f32 * 12.0 + m.dx as f32 * 5.0, cy + (m.dy * 24.0).clamp(-12.0, 12.0) as f32];
            forme = bloc(forme, place, [m.large as f32 * 4.5, m.haut as f32 * 7.0], m.rotation, m.opacite.max(0.2) as f32);
        }
        if e == Effet::Curseur {
            forme = forme.rect([cx + 7.0, cy - 10.0, 3.0, 20.0], encre);
        }
        return forme;
    }
    if e == Effet::Clignote {
        for (i, clair) in [1.0, 0.2, 1.0].into_iter().enumerate() {
            forme = bloc(forme, [cx + (i as f32 - 1.0) * 22.0, cy], [r, r], 0.0, clair);
        }
        return forme;
    }
    for i in 0..3 {
        let clair = [0.3, 0.55, 1.0][if depart { 2 - i } else { i }];
        let continu = moment == Moment::Continu;
        // Ce qui change de place le montre lui-même ; le reste se lit de gauche à droite.
        let bouge = matches!(e, Effet::Gauche | Effet::Droite | Effet::Haut | Effet::Bas | Effet::Tombe | Effet::Flotte | Effet::VaEtVient);
        let m = if continu {
            e.sans_fin(if e == Effet::Battement { [0.0, 0.42, 0.17] } else { [0.05, 0.3, 0.65] }[i], [0.0, 0.5, 1.0][i])
        } else {
            // Une arrivée ralentit : ses premiers instants montrent d'où elle vient.
            e.passage(if depart { [1.0, 0.4, 0.12] } else if bouge { [0.02, 0.12, 1.0] } else { [0.12, 0.4, 1.0] }[i], depart)
        };
        let depuis = if bouge { 0.0 } else { (i as f32 - 1.0) * 23.0 };
        // Ces effets sont discrets : la tuile les exagère.
        let (loin, fois) = if continu { (340.0, 4.0) } else { (180.0, 1.0) };
        let echelle = |v: f64| (1.0 + (v as f32 - 1.0) * fois).clamp(0.0, 1.6) * r;
        let x = cx + depuis + (m.dx as f32 * loin + m.hors.0 as f32 * 30.0).clamp(-30.0, 30.0);
        let y = cy + (m.dy as f32 * loin * 0.5 + m.hors.1 as f32 * 16.0).clamp(-12.0, 8.0);
        let tours = if continu && e != Effet::TourneSansFin { f64::from(fois) } else { 1.0 };
        let (debut, fin) = (m.bande.0 as f32, m.bande.1 as f32);
        let taille = [echelle(m.large) * (fin - debut), echelle(m.haut)];
        forme = bloc(forme, [x + (debut + fin - 1.0) * r, y], taille, m.rotation * tours, clair * m.opacite.max(0.3) as f32);
    }
    forme
}

/// Une tuile à cliquer pour donner un effet. La tuile en place est jaune.
pub fn tuile_effet(s: &Etat, e: Effet, moment: Moment, choisi: bool, action: fn(&mut Etat, Effet)) -> El {
    let th = &s.theme;
    let encre = if choisi { th.sur_choix } else { th.encre };
    let tuile = col().size(TUILE, HAUT).fill(if choisi { th.choix } else { th.bouton }).justify_end().items_center().pb(4.0)
        .child(el().absolute(0.0, 0.0).size(TUILE, HAUT).shape(dessin(e, moment, encre)))
        .child(mot(nom_effet(e, moment), 13.0, 600.0, encre));
    appuyable(tuile, &format!("effet/{e:?}"), nom_effet(e, moment), true, th, move |s: &mut Etat| action(s, e)).checked(choisi)
}

/// Les formes moins courantes, derrière « Plus… ».
static AUTRES: [(Forme, &str, &Icon); 7] = [
    (Forme::Fleche, "Flèche", &ic::FLECHE), (Forme::Trait, "Trait", &ic::TRAIT), (Forme::Anneau, "Anneau", &ic::ANNEAU),
    (Forme::Cadre, "Cadre", &ic::CADRE), (Forme::Coeur, "Cœur", &ic::COEUR), (Forme::Bulle, "Bulle", &ic::BULLE),
    (Forme::Hexagone, "Hexagone", &ic::HEXAGONE),
];

pub fn gauche(s: &Etat) -> El {
    let th = &s.theme;
    let tuile = |titre: &'static str, icone| {
        col().size(57.0, 50.0).fill(th.bouton).center().gap(3.0).child(icon(icone, 19.0).color(th.encre)).child(mot(titre, if titre.len() > 7 { 12.0 } else { 13.0 }, 600.0, th.encre))
    };
    let ajouter = |forme: Forme, titre: &'static str, icone| {
        appuyable(tuile(titre, icone), titre, titre, true, th, move |s: &mut Etat| s.ajouter_calque(forme))
    };
    let photo = appuyable(tuile("Photo", &ic::PHOTO), "Photo", "Photo", true, th, |s: &mut Etat, tx: &mut Tx| s.demander_fichiers(Piste::Motion, tx));
    // Les autres formes restent repliées : les animations, dessous, se voient sans défiler.
    let (titre, icone, aide) = if s.motion.formes { ("Moins", &ic::HAUT, "Moins de formes") } else { ("Plus…", &ic::BAS, "Plus de formes") };
    let plus = appuyable(tuile(titre, icone), "Plus de formes", aide, true, th, |s: &mut Etat| s.motion.formes = !s.motion.formes);
    let contenu = col().w_full().padding(12.0).gap(12.0)
        .child(grand_titre(th, "Ajouter"))
        .child(row().w_full().flex_wrap().gap(6.0)
            .child(ajouter(Forme::Texte, "Texte", &ic::TEXTE)).child(photo)
            .child(ajouter(Forme::Fond, "Fond", &ic::FOND)).child(ajouter(Forme::Rond, "Rond", &ic::ROND))
            .child(ajouter(Forme::Carre, "Carré", &ic::CARRE)).child(ajouter(Forme::Triangle, "Triangle", &ic::TRIANGLE))
            .child(ajouter(Forme::Etoile, "Étoile", &ic::ETOILE)).child(plus)
            .children(if s.motion.formes { &AUTRES[..] } else { &[] }.iter().map(|(forme, titre, icone)| ajouter(*forme, *titre, *icone))))
        .child(grand_titre(th, "Animations"))
        .child(animations(s));
    col().key("motion/gauche").w(s.cotes.get().0).shrink_by(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default()).child(contenu)
}

/// Choisir quand joue l'effet.
pub fn onglets(s: &Etat, ouvert: Moment, moments: &[(Moment, &'static str)]) -> El {
    let th = &s.theme;
    row().w_full().children(moments.iter().map(|&(m, titre)| {
        let choisi = ouvert == m;
        let e = col().grow(1.0).h(36.0).center()
            .border_sides([0.0, 0.0, 4.0, 0.0], if choisi { th.choix } else { th.ligne })
            .child(mot(titre, 15.0, 700.0, if choisi { th.encre } else { th.attenue }));
        appuyable(e, &format!("moment/{titre}"), titre, true, th, move |s: &mut Etat| s.motion.moment = m).role("tab")
    }))
}

fn animations(s: &Etat) -> El {
    let th = &s.theme;
    let ouvert = s.motion.moment;
    let c = col().w_full().gap(10.0).child(onglets(s, ouvert, &[(Moment::Entree, "Entrée"), (Moment::Sortie, "Sortie"), (Moment::Continu, "En continu")]));
    let Some(k) = s.calque_choisi() else {
        return c.child(mot("Choisissez d'abord un calque, dans l'image ou dans la liste du bas.", 15.0, 500.0, th.attenue).wrap());
    };
    let actuel = match ouvert {
        Moment::Continu => k.continu,
        _ => s.passage().map(|p| p.effet),
    };
    let mut c = c;
    if actuel.is_some() {
        let mut r = row().w_full().gap(6.0).items_end();
        if let Some(p) = s.passage() {
            let id = k.id;
            // Au-delà de la moitié du calque, une durée ne change plus rien.
            let max = ((k.duree / 2) as f32 / 30.0).clamp(0.2, 3.0);
            r = r.child(Curseur { cle: "passage/duree", nom: "Durée", valeur: (p.duree as f32 / 30.0).min(max), min: 0.1, max, unite: Unite::Secondes, repos: None }
                .el(th, s.cotes.get().0 - MARGES - 88.0, move |s: &mut Etat, v: f32, fini| {
                    let duree = Some((v * 30.0).round() as u32);
                    s.regler(id, "durée de l'effet", Action::AnimerCalque { id, moment: ouvert, effet: Some(p.effet), duree }, fini);
                    if fini {
                        s.revoir_effet();
                    }
                }));
        }
        c = c.child(r
            .child(bouton("passage/revoir", Some(&ic::LIRE), "").aide("Revoir l'animation").el(th, |s: &mut Etat| s.revoir_effet()).w(38.0))
            .child(bouton("passage/enlever", Some(&ic::CORBEILLE), "").aide("Enlever l'animation").el(th, |s: &mut Etat| s.animer(None)).w(38.0)));
    }
    // Un effet déjà en place reste montré, même s'il ne va plus au calque.
    let proposes: Vec<_> = k.effets(ouvert, s.plein(k)).collect();
    let montres = ouvert.effets().iter().copied().filter(|e| proposes.contains(e) || actuel == Some(*e));
    c.child(row().w_full().flex_wrap().gap(6.0).children(montres.map(|e| {
        tuile_effet(s, e, ouvert, actuel == Some(e), |s, e| s.animer(Some(e)))
    })))
    .children(crate::sons::bouton_effet(s))
}

// ---- réglages

pub fn reglages(s: &Etat) -> El {
    let th = &s.theme;
    let c = col().w_full().padding(12.0).gap(12.0);
    let c = match s.calque_choisi() {
        Some(k) => reglages_calque(s, k, c),
        None => c.child(grand_titre(th, "Réglages"))
            .child(mot("Cliquez sur un calque, dans l'image ou dans la liste du bas, pour le régler ici.", 15.0, 500.0, th.attenue).wrap()),
    };
    col().key("motion/reglages").w(s.cotes.get().1).shrink_by(0.0).min_h(0.0).fill(th.panneau).scroll(ScrollSpec::default()).child(c)
}

fn reglages_calque(s: &Etat, k: &Calque, mut c: El) -> El {
    let th = &s.theme;
    let (id, t) = (k.id, s.moment(k));
    c = c.child(grand_titre(th, nom_calque(k)));
    if k.forme == Forme::Texte {
        c = c.child(champ_texte(s, "Texte du calque", |s, texte| s.modifier_calque("texte", |c| c.texte = texte)))
            .child(row().w_full().flex_wrap().gap(6.0).children(rendu::POLICES.into_iter().map(|(famille, n)| {
                bouton(famille, None, n).fort_si(k.police == famille).el(th, move |s: &mut Etat| {
                    s.modifier_calque("police", |c| c.police = famille.into());
                    s.film.finir();
                })
            })));
    }
    if k.forme != Forme::Image {
        let i = k.couleurs.iter().position(|c| c.t == t);
        let losange = bouton_losange(s, "Couleur", i.is_some(), move |s: &mut Etat| {
            s.modifier_calque("losange", |c| match i {
                Some(i) => oter_couleur(c, i),
                None => c.poser_couleur(t, c.teinte(t)),
            });
            s.film.finir();
            (s.motion.cle, s.motion.teinte) = (None, None);
        });
        c = c.child(couleurs(s, k.teinte(t), Some(losange), |s, rvb| {
            let Some(t) = s.calque_choisi().map(|c| s.moment(c)) else { return };
            s.modifier_calque("couleur", |c| if c.couleurs.is_empty() { c.couleur = rvb } else { c.poser_couleur(t, rvb) });
        }));
    }
    if let Some(normale) = k.forme.epaisseur() {
        let curseur = Curseur { cle: "epaisseur", nom: "Épaisseur", valeur: k.epaisseur() as f32, min: 0.01, max: 0.5, unite: Unite::Pourcent, repos: Some(normale as f32) };
        c = c.child(curseur.el(th, s.dedans(), |s: &mut Etat, v: f32, fini| {
            s.modifier_calque("épaisseur", |c| c.epaisseur = f64::from(v).clamp(0.01, 0.5));
            if fini {
                s.film.finir();
            }
        }));
    }
    for p in Propriete::TOUTES {
        let (min, max, repos) = match p {
            Propriete::X | Propriete::Y => (-0.5, 1.5, Some(0.5)),
            Propriete::Taille => (0.0, 2.0, None),
            Propriete::Largeur => (0.1, 4.0, Some(1.0)),
            Propriete::Rotation => (-180.0, 180.0, Some(0.0)),
            Propriete::Opacite => (0.0, 1.0, Some(1.0)),
        };
        let unite = if p == Propriete::Rotation { Unite::Degres } else { Unite::Pourcent };
        let curseur = Curseur { cle: nom(p), nom: nom(p), valeur: k.valeur(p).a(t) as f32, min, max, unite, repos }
            .el(th, s.dedans() - 46.0, move |s: &mut Etat, v: f32, fini| {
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
        c = c.child(row().w_full().gap(8.0).items_end().child(curseur).child(bouton));
    }
    // Devant et derrière : parmi les calques de la même scène.
    let siens: Vec<_> = s.projet().calques.iter().enumerate().filter(|(_, c)| c.scene == k.scene).map(|(i, c)| (i, c.id)).collect();
    let ici = siens.iter().position(|x| x.1 == id).unwrap_or(0);
    let (devant, derriere) = (siens.get(ici + 1).map(|x| x.0), ici.checked_sub(1).map(|i| siens[i].0));
    let ordre = |cle: &'static str, titre: &'static str, rang: Option<usize>| {
        bouton(cle, None, titre).actif(rang.is_some()).el(th, move |s: &mut Etat| {
            if let Some(rang) = rang {
                s.agir(Action::OrdonnerCalque { id, rang });
            }
        })
    };
    c.child(row().gap(6.0).child(ordre("calque/devant", "Vers l'avant", devant)).child(ordre("calque/derriere", "Vers l'arrière", derriere)))
        .child(row().gap(6.0)
            .child(bouton("calque/dupliquer", Some(&ic::COPIER), "Dupliquer").el(th, |s: &mut Etat| s.dupliquer()))
            .child(bouton("calque/supprimer", Some(&ic::CORBEILLE), "Supprimer").allure(Allure::Normal).el(th, |s: &mut Etat| s.supprimer())))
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
