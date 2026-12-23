//! Ce que montre l'onglet Sons.

use super::{Source, Volet};
use crate::confort::deplie;
use crate::etat::{Etat, nom};
use crate::icones as ic;
use crate::theme::{Allure, Curseur, Theme, Unite, appuyable, bouton, mot};
use crate::vue::MARGES;
use bruitages::{Reglages, TOUS, Usage, en_ligne};
use projet::{Images, Media};
use rune::{Color, El, Shape, col, el, icon, row};
use rune_kit::TextInput;

/// Lignes montrées d'abord dans la liste en ligne.
pub(super) const DEBUT: usize = 30;

/// Une barre tous les 6 points, posées en bas d'un cadre de `l` sur `h`.
fn barres(force: impl Fn(f32) -> f32, l: f32, h: f32, couleur: Color) -> Shape {
    let n = (l / 6.0) as usize;
    (0..n).fold(Shape::new(), |s, i| {
        let haut = 2.0 + force(i as f32 / n as f32).clamp(0.0, 1.0) * (h - 2.0);
        s.rect([i as f32 * 6.0, h - haut, 4.0, haut], couleur)
    })
}

fn lire(v: &[f32]) -> impl Fn(f32) -> f32 + '_ {
    move |u| v.get((u * v.len() as f32) as usize).copied().unwrap_or(0.0)
}

/// Durée en secondes : un bruitage dure souvent moins d'une seconde.
fn secondes(n: Images) -> String {
    format!("{:.1} s", n as f32 / 30.0).replace('.', ",")
}

/// L'onglet entier. `miens` : les sons déjà dans le film.
pub fn panneau(s: &Etat, miens: El) -> El {
    let th = &s.theme;
    let volet = |v: Volet, titre: &'static str| {
        let choisi = s.sons.volet == v;
        let e = col().grow(1.0).h(36.0).center()
            .border_sides([0.0, 0.0, 4.0, 0.0], if choisi { th.choix } else { th.ligne })
            .child(mot(titre, 15.0, 700.0, if choisi { th.encre } else { th.attenue }));
        appuyable(e, &format!("volet/{titre}"), titre, true, th, move |s: &mut Etat| s.ouvrir_volet(v)).role("tab")
    };
    let c = col().child(row().w_full().child(volet(Volet::Miens, "Mes sons")).child(volet(Volet::Bruitages, "Bruitages")).child(volet(Volet::EnLigne, "En ligne")));
    match s.sons.volet {
        Volet::Miens => c.child(miens.w_full().gap(12.0)),
        Volet::Bruitages => fabriques(s, c),
        Volet::EnLigne => a_telecharger(s, c),
    }
}

/// Un son de la liste : un clic l'ouvre et le fait entendre.
fn ligne(s: &Etat, source: Source, cle: &'static str, nom: &str, duree: Option<Images>, force: impl Fn(f32) -> f32) -> El {
    let th = &s.theme;
    let (large, choisi, etat) = (s.cotes.get().0 - MARGES, s.sons.choisi == Some(cle), s.sons.etat(cle));
    let (fond, encre, onde) = if choisi { (th.choix, th.sur_choix, th.sur_choix) } else { (th.champ, th.encre, th.son) };
    let dedans = large - 52.0;
    let droite: String = match (etat, duree) {
        (Some(true), _) => "Attendez…".into(),
        (_, Some(d)) => secondes(d),
        _ => String::new(),
    };
    let e = row().w(large).h(56.0).px(10.0).gap(12.0).items_center().fill(fond)
        .child(icon(if etat.is_some() { &ic::PAUSE } else { &ic::LIRE }, 20.0).color(encre))
        .child(col().w(dedans).gap(3.0)
            .child(row().w_full().gap(6.0).items_center()
                .child(mot(nom, 15.0, 600.0, encre).truncate().grow(1.0).min_w(0.0))
                .child(mot(droite, 13.0, 500.0, if choisi { encre } else { th.attenue })))
            .child(el().size(dedans, 18.0).shape(barres(force, dedans, 18.0, onde))));
    let aide = format!("{} {nom}", if etat.is_some() { "Arrêter" } else { "Écouter" });
    appuyable(e, &format!("bruit/{cle}"), &aide, true, th, move |s: &mut Etat| s.choisir_son(source.clone(), cle)).checked(choisi)
}

fn ajouter(s: &Etat, source: Source) -> El {
    let nom = if s.sons.ajoute { "Ajout en cours…" } else { "Ajouter au film" };
    bouton("bruit/ajouter", Some(&ic::PLUS), nom).allure(Allure::Fort).actif(!s.sons.ajoute)
        .el(&s.theme, move |s: &mut Etat| s.ajouter_son(source.clone(), s.position)).w_full()
}

fn petit(th: &Theme, texte: &str) -> El {
    mot(texte, 14.0, 500.0, th.attenue).wrap()
}

fn fabriques(s: &Etat, mut c: El) -> El {
    let th = &s.theme;
    c = c.child(petit(th, "Cliquez sur un son pour l'écouter."));
    for u in Usage::TOUS {
        let mut groupe = col().w_full().gap(6.0).child(mot(u.nom(), 15.0, 700.0, th.encre));
        for b in TOUS.iter().filter(|b| b.usage == u) {
            let choisi = s.sons.choisi == Some(b.cle);
            let r = if choisi { s.sons.reglages } else { Reglages::default() };
            let normale = s.sons.formes.get(b.cle);
            let forme = if choisi && !s.sons.forme.is_empty() { Some(&s.sons.forme) } else { normale };
            groupe = groupe.child(ligne(s, Source::Calcul(b, r), b.cle, b.nom, None, lire(forme.map_or(&[], Vec::as_slice))));
            if choisi {
                let ouvert = col().w_full().gap(6.0).child(petit(th, b.pour)).child(ajouter(s, Source::Calcul(b, r))).child(regler(s, r));
                groupe = groupe.child(deplie(th, ouvert, &format!("bruit/ouvert/{}", b.cle)));
            }
        }
        c = c.child(groupe);
    }
    c
}

fn regler(s: &Etat, r: Reglages) -> El {
    let th = &s.theme;
    let large = s.cotes.get().0 - MARGES;
    let c = col().w_full().gap(8.0).pb(8.0)
        .child(bouton("bruit/variante", Some(&ic::REFAIRE), "Une autre variante")
            .el(th, move |s: &mut Etat| s.regler_bruitage(Reglages { variante: r.variante + 1, ..r }, true)).w_full())
        .child(bouton("bruit/avance", Some(if s.sons.avance { &ic::BAS } else { &ic::DROITE }), "Avancé").el(th, |s: &mut Etat| s.sons.avance = !s.sons.avance));
    if !s.sons.avance {
        return c;
    }
    let curseur = |cle, nom, valeur, (min, max): (f32, f32), change: fn(&mut Reglages, f32)| {
        Curseur { cle, nom, valeur, min, max, unite: Unite::Pourcent, repos: Some(1.0) }.el(th, large, move |s: &mut Etat, v: f32, fini| {
            let mut r = s.sons.reglages;
            change(&mut r, v);
            s.regler_bruitage(r, fini);
        })
    };
    c.child(deplie(th, col().w_full().gap(8.0)
        .child(curseur("bruit/hauteur", "Hauteur", r.hauteur, Reglages::HAUTEURS, |r, v| r.hauteur = v))
        .child(curseur("bruit/duree", "Durée", r.duree, Reglages::DUREES, |r, v| r.duree = v))
        .child(curseur("bruit/force", "Force", r.force, Reglages::FORCES, |r, v| r.force = v)), "bruit/reglages"))
}

fn a_telecharger(s: &Etat, c: El) -> El {
    let th = &s.theme;
    let large = s.cotes.get().0 - MARGES;
    let champ = TextInput::new(&s.sons.recherche).label("Chercher un son").placeholder("Chercher : cloche, argent…").width(Some(large)).height(38.0)
        .on_edit(|s: &mut Etat| &mut s.sons.recherche).build(&th.kit).key("ligne/chercher");
    let puce = |titre: &'static str, u: Option<&'static str>| {
        bouton(titre, None, titre).fort_si(s.sons.usage == u).el(th, move |s: &mut Etat| (s.sons.usage, s.sons.tout, s.sons.categories) = (u, false, false))
    };
    // Repliées : les sons trouvés restent à l'écran sans défiler.
    let categories = bouton("ligne/categories", Some(if s.sons.categories { &ic::BAS } else { &ic::DROITE }), &format!("Catégorie : {}", s.sons.usage.unwrap_or("toutes")))
        .el(th, |s: &mut Etat| s.sons.categories = !s.sons.categories).w_full();
    let puces = s.sons.categories.then(|| deplie(th, row().w_full().flex_wrap().gap(6.0).child(puce("Tout", None)).children(en_ligne::usages().into_iter().map(|u| puce(u, Some(u)))), "ligne/puces"));
    let mut c = c.child(champ).child(categories).children(puces)
        // Une clé à tout ce qui suit un bloc déplié : repéré par sa place, il se fondrait avec son voisin.
        .child(petit(th, "Chercher n'envoie rien. Les premiers sons de la catégorie se téléchargent d'avance chez Hugging Face ou GitHub.").key("ligne/envoi"));
    let trouves = en_ligne::chercher(&s.sons.recherche.text, s.sons.usage);
    if trouves.is_empty() {
        return c.child(mot("Aucun son ne répond à ces mots. Essayez un mot plus simple, ou une autre catégorie.", 15.0, 600.0, th.encre).wrap().key("ligne/rien"));
    }
    let montres = if s.sons.tout { trouves.len() } else { DEBUT };
    let mut liste = col().w_full().gap(6.0);
    for x in trouves.iter().copied().take(montres) {
        let forme: Vec<f32> = x.forme().collect();
        liste = liste.child(ligne(s, Source::Ligne(x), x.chemin, x.nom, Some(x.images()), lire(&forme)));
        if s.sons.choisi == Some(x.chemin) {
            liste = liste.child(deplie(th, ajouter(s, Source::Ligne(x)), &format!("ligne/ouvert/{}", x.chemin)));
        }
    }
    c = c.child(liste.key("ligne/liste"));
    if trouves.len() > montres {
        c = c.child(bouton("ligne/suite", Some(&ic::BAS), &format!("Voir les {} autres", trouves.len() - montres)).el(th, |s: &mut Etat| s.sons.tout = true).w_full());
    }
    c.child(petit(th, "Sons libres de droits : SFX Kit, par Wyzowl (CC0).").key("ligne/source"))
}

/// Écouter un son du film sans le poser.
pub fn bouton_ecouter(s: &Etat, m: &Media) -> El {
    let th = &s.theme;
    let source = Source::Fichier(m.chemin.clone());
    let joue = s.sons.etat(&source.cle()).is_some();
    let e = el().size(38.0, 44.0).center().fill(if joue { th.choix } else { th.bouton })
        .child(icon(if joue { &ic::PAUSE } else { &ic::LIRE }, 18.0).color(if joue { th.sur_choix } else { th.encre }));
    let aide = format!("{} {}", if joue { "Arrêter" } else { "Écouter" }, nom(&m.chemin));
    appuyable(e, &format!("son/ecouter/{}", m.id), &aide, !s.absent(m), th, move |s: &mut Etat| s.ecouter(source.clone()))
}

/// La forme d'un son du film, en fond de sa ligne.
pub fn fond(s: &Etat, m: &Media, l: f32, h: f32) -> Shape {
    let v = s.fichiers.get(&m.chemin).map_or(&[][..], |f| &f.volumes);
    if v.is_empty() {
        return Shape::new();
    }
    // Basse : elle ne passe pas derrière le nom.
    let force = lire(v);
    barres(|u| force(u) * 0.35, l, h, s.theme.son.alpha(0.35))
}

/// Page Motion : pose le bruitage conseillé au moment de l'effet.
pub fn bouton_effet(s: &Etat) -> Option<El> {
    let (b, ..) = s.son_de_l_effet()?;
    let aide = format!("Pose « {} » au moment de l'effet.", b.nom);
    Some(col().w_full().gap(4.0)
        .child(bouton("passage/son", Some(&ic::SON), "Ajouter un son à cet effet").actif(!s.sons.ajoute).el(&s.theme, |s: &mut Etat| s.ajouter_son_a_l_effet()).w_full())
        .child(petit(&s.theme, &aide)))
}
