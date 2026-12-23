//! Ce qu'on voit des plugins : leur fenêtre, leur onglet, leurs boutons et leurs couleurs.

use crate::etat::{Etat, Fenetre};
use crate::icones as ic;
use crate::theme::{Allure, Curseur, Unite, appuyable, bouton, mot};
use crate::vue::{grand_titre, rgb};
use plugins::{EXEMPLES, Composant, Demande, Installe, Ou, Plugin, Valeur, Valeurs};
use rune::{El, Tx, col, el, row, spacer};
use rune_kit::TextArea;
use std::sync::LazyLock;

/// La liste des plugins installés.
pub fn fenetre(s: &Etat) -> El {
    let th = &s.theme;
    let m = &s.plugins.magasin;
    let c = col().w_full().gap(14.0)
        .children(crate::confort::erreur(s))
        .children(m.sans.then(|| mot("Studio a démarré sans plugins : aucun ne travaille. Fermez-le et rouvrez-le normalement pour les retrouver.", 15.0, 600.0, th.encre).wrap()));
    let restants: Vec<_> = LIVRES.iter().filter(|(p, _)| m.liste().iter().all(|i| i.id != p.id)).collect();
    let mut lignes = col().w_full().gap(8.0);
    if m.liste().is_empty() {
        lignes = lignes.child(mot("Un plugin ajoute des scènes, des couleurs ou des outils à Studio. Vous n'en avez pas encore.", 16.0, 500.0, th.encre).wrap());
    }
    lignes = lignes.children(m.liste().iter().map(|i| ligne(s, i)));
    if !restants.is_empty() {
        lignes = lignes.child(mot("Livrés avec Studio", 15.0, 700.0, th.encre)).children(restants.iter().map(|(p, texte)| livre(s, p, texte)));
    }
    c.child(lignes).child(row().w_full().gap(8.0)
        .child(bouton("plugins/catalogue", Some(&ic::PLUGIN), "Catalogue en ligne").allure(Allure::Fort).el(th, |s: &mut Etat| s.voir_le_catalogue()))
        .child(bouton("plugins/installer", Some(&ic::PLUS), "Un fichier…").aide("Installer un plugin depuis un fichier").el(th, |s: &mut Etat, tx: &mut Tx| s.choisir_un_plugin(tx)))
        .child(spacer())
        .child(bouton("plugins/fermer", None, "Fermer").el(th, |s: &mut Etat| s.fermer_fenetre())))
}

/// Les plugins livrés, lus une fois.
static LIVRES: LazyLock<Vec<(Plugin, &'static str)>> = LazyLock::new(|| EXEMPLES.iter().filter_map(|t| Some((Plugin::lire(t.as_bytes()).ok()?, *t))).collect());

fn livre(s: &Etat, p: &'static Plugin, texte: &'static str) -> El {
    let th = &s.theme;
    row().w_full().padding(10.0).gap(10.0).items_center().fill(th.champ)
        .child(col().grow(1.0).min_w(0.0).gap(2.0)
            .child(mot(&p.nom, 16.0, 700.0, th.encre).truncate())
            .child(mot(&p.description, 14.0, 500.0, th.attenue).wrap()))
        .child(bouton(&format!("livre/{}", p.id), None, "Voir").aide("Voir ce qu'il fait avant de l'installer").el(th, move |s: &mut Etat| {
            s.plugins.examine = Some((p.clone(), texte.as_bytes().to_vec()));
            s.ouvrir_fenetre(Fenetre::Plugin);
        }))
}

fn ligne(s: &Etat, i: &Installe) -> El {
    let th = &s.theme;
    let sous = match (&i.panne, &i.plugin) {
        (Some(p), _) => p.clone(),
        (None, Some(p)) => p.description.clone(),
        (None, None) => String::new(),
    };
    let (a, b) = (i.id.clone(), i.id.clone());
    let actif = i.actif;
    let interrupteur = bouton(&format!("plugin/{}/actif", i.id), None, if actif { "Couper" } else { "Activer" })
        .actif(i.plugin.is_some()).el(th, move |s: &mut Etat| s.activer_un_plugin(&a, !actif));
    let theme = i.plugin.as_ref().filter(|_| actif).and_then(|p| p.theme.as_ref()).map(|t| {
        let porte = s.plugins.magasin.theme() == Some(t);
        let id = i.id.clone();
        bouton(&format!("plugin/{}/theme", i.id), None, if porte { "Quitter ses couleurs" } else { "Prendre ses couleurs" })
            .el(th, move |s: &mut Etat| s.prendre_le_theme((!porte).then_some(id.as_str())))
    });
    col().w_full().padding(10.0).gap(6.0).fill(th.champ)
        .child(row().w_full().gap(8.0).items_center()
            .child(mot(&i.nom, 16.0, 700.0, th.encre).truncate().grow(1.0).min_w(0.0))
            .child(mot(if i.panne.is_some() { "En panne" } else if actif { "Actif" } else { "Coupé" }, 14.0, 600.0, th.attenue)))
        .child(mot(sous, 14.0, 500.0, th.attenue).wrap())
        .child(row().w_full().gap(6.0).flex_wrap().child(interrupteur).children(theme)
            .child(bouton(&format!("plugin/{}/retirer", i.id), Some(&ic::CORBEILLE), "Retirer").el(th, move |s: &mut Etat| s.ouvrir_fenetre(Fenetre::RetirerPlugin(b.clone())))))
}

/// Ce que ce plugin peut faire, avant de l'accepter.
pub fn accepter(s: &Etat) -> El {
    let th = &s.theme;
    let Some((p, _)) = &s.plugins.examine else { return col() };
    let phrase = |t: String| mot(t, 16.0, 500.0, th.encre).wrap();
    let mut sous = vec![];
    if !p.version.is_empty() {
        sous.push(format!("version {}", p.version));
    }
    if !p.auteur.is_empty() {
        sous.push(format!("par {}", p.auteur));
    }
    let deja = s.plugins.magasin.liste().iter().any(|i| i.id == p.id);
    let peut = p.peut();
    col().w_full().gap(12.0)
        .child(col().gap(2.0).child(grand_titre(th, &p.nom).max_w(480.0))
            .children((!sous.is_empty()).then(|| mot(sous.join(", "), 14.0, 500.0, th.attenue).max_w(480.0).truncate())))
        .child(phrase(p.description.clone()))
        .child(col().w_full().padding(12.0).gap(6.0).fill(th.champ)
            .child(mot("Ce qu'il fait", 15.0, 700.0, th.encre))
            .children(if peut.is_empty() { vec!["Rien pour l'instant.".to_owned()] } else { peut }.into_iter().map(|t| mot(t, 15.0, 500.0, th.encre).wrap())))
        .child(mot(Plugin::JAMAIS, 15.0, 500.0, th.attenue).wrap())
        .children(deja.then(|| mot("Il remplacera celui que vous avez déjà.", 15.0, 600.0, th.encre).wrap()))
        .child(row().gap(8.0)
            .child(bouton("plugin/accepter", None, "Installer").allure(Allure::Fort).el(th, |s: &mut Etat| s.accepter_le_plugin()))
            .child(bouton("plugin/refuser", None, "Ne pas installer").el(th, |s: &mut Etat| {
                s.plugins.examine = None;
                s.fermer_fenetre();
            })))
}

pub fn retirer(s: &Etat, id: &str) -> El {
    let th = &s.theme;
    let nom = s.plugins.magasin.liste().iter().find(|i| i.id == id).map_or("", |i| i.nom.as_str());
    let id = id.to_owned();
    col().w_full().gap(14.0)
        .child(mot(format!("«\u{a0}{nom}\u{a0}» ne sera plus dans Studio. Vos films gardent tout ce qu'il y a déjà mis."), 16.0, 500.0, th.encre).wrap())
        .child(row().gap(8.0)
            .child(bouton("plugin/oui", Some(&ic::CORBEILLE), "Retirer").allure(Allure::Fort).el(th, move |s: &mut Etat| s.retirer_un_plugin(&id)))
            .child(bouton("plugin/non", None, "Garder").el(th, |s: &mut Etat| s.ouvrir_fenetre(Fenetre::Plugins))))
}

fn boutons(s: &Etat, p: &Plugin, ou: Ou) -> Vec<El> {
    p.boutons.iter().filter(|b| b.ou.contains(&ou)).map(|b| {
        let (id, clic) = (p.id.clone(), b.id.clone());
        bouton(&format!("plugin/{}/{}", p.id, b.id), None, &b.nom)
            .el(&s.theme, move |s: &mut Etat| s.demander_au_plugin(&id, Demande::Clic(clic.clone()))).w_full()
    }).collect()
}

/// L'onglet « Plugins » du montage : les boutons et le panneau de chacun.
pub fn onglet(s: &Etat) -> El {
    let th = &s.theme;
    let deja = s.plugins.magasin.liste();
    let gerer = if deja.is_empty() { "Tous les plugins" } else { "Gérer mes plugins" };
    let mut c = col().gap(20.0).child(bouton("onglet/plugins/gerer", Some(&ic::PLUGIN), gerer).el(th, |s: &mut Etat| s.voir_les_plugins()).w_full());
    let mut outils = false;
    for p in s.plugins.magasin.actifs() {
        let boutons = boutons(s, p, Ou::Montage);
        if boutons.is_empty() && !p.panneau {
            continue;
        }
        outils = true;
        let mut bout = col().w_full().gap(10.0).child(grand_titre(th, &p.nom)).children(boutons);
        if p.panneau {
            let valeurs = s.plugins.valeurs(&p.id);
            bout = match s.plugins.panneaux.get(&p.id) {
                Some(morceaux) => bout.children(morceaux.iter().map(|m| morceau(s, &p.id, m, &valeurs))),
                None => bout.child(mot("Un instant…", 15.0, 500.0, th.attenue)),
            };
        }
        c = c.child(bout);
    }
    // Rien à montrer : ceux qu'on peut essayer, ici même.
    if !outils {
        c = c.child(mot("Un plugin ajoute des outils à Studio.", 15.0, 500.0, th.attenue).wrap())
            .child(col().w_full().gap(8.0).children(LIVRES.iter().filter(|(p, _)| deja.iter().all(|i| i.id != p.id)).map(|(p, texte)| livre(s, p, texte))));
    }
    c
}

/// Un morceau de panneau, avec les composants de Studio.
fn morceau(s: &Etat, plugin: &str, m: &Composant, valeurs: &Valeurs) -> El {
    let th = &s.theme;
    let p = plugin.to_owned();
    let cle = |id: &str| format!("panneau/{plugin}/{id}");
    // La largeur utile de la colonne de gauche.
    let large = s.cotes.get().0 - 24.0;
    match m {
        Composant::Titre { texte } => mot(texte, 16.0, 700.0, th.encre).wrap(),
        Composant::Texte { texte } => mot(texte, 15.0, 500.0, th.attenue).wrap(),
        Composant::Bouton { id, nom, fort } => {
            let clic = id.clone();
            bouton(&cle(id), None, nom).fort_si(*fort).el(th, move |s: &mut Etat| s.demander_au_plugin(&p, Demande::Clic(clic.clone()))).w_full()
        }
        Composant::Curseur { id, nom, min, max, valeur } => {
            let v = match valeurs.get(id) {
                Some(Valeur::Nombre(v)) => v.clamp(*min, *max),
                _ => *valeur,
            };
            let reglage = id.clone();
            Curseur { cle: &cle(id), nom, valeur: v as f32, min: *min as f32, max: *max as f32, unite: Unite::Nombre, repos: None }
                .el(th, large, move |s: &mut Etat, v: f32, _| s.regler_un_plugin(&p, &reglage, Valeur::Nombre(f64::from(v.round()))))
        }
        Composant::Choix { id, nom, options, valeur } => {
            let ici = match valeurs.get(id) {
                Some(Valeur::Texte(t)) if options.contains(t) => t,
                _ => valeur,
            };
            let boutons = row().w_full().flex_wrap().gap(6.0).children(options.iter().map(|o| {
                let (p, reglage, o2) = (p.clone(), id.clone(), o.clone());
                bouton(&format!("{}/{o}", cle(id)), None, o).fort_si(o == ici)
                    .el(th, move |s: &mut Etat| s.regler_un_plugin(&p, &reglage, Valeur::Texte(o2.clone()))).role("radio").checked(o == ici)
            }));
            col().w_full().gap(6.0).child(mot(nom, 15.0, 600.0, th.encre)).child(boutons)
        }
        Composant::Champ { id, nom, .. } => {
            let place = (p.clone(), id.clone());
            let Some(texte) = s.plugins.champs.get(&place) else { return col() };
            let (reglage, lu) = (id.clone(), place.clone());
            let champ = TextArea::new(texte).label(nom.clone()).width(Some(large)).auto_grow(1, 4)
                .on_edit(move |s: &mut Etat| s.plugins.champs.entry(place.clone()).or_default())
                .on_change(move |s: &mut Etat, _| {
                    let t = s.plugins.champs.get(&lu).map_or(String::new(), |t| t.text.chars().take(300).collect());
                    s.regler_un_plugin(&p, &reglage, Valeur::Texte(t));
                })
                .build(&th.kit);
            col().w_full().gap(6.0).child(mot(nom, 15.0, 600.0, th.encre)).child(champ)
        }
        Composant::Case { id, nom, valeur } => {
            let oui = match valeurs.get(id) {
                Some(Valeur::Oui(v)) => *v,
                _ => *valeur,
            };
            let reglage = id.clone();
            row().w_full().gap(8.0).items_center().child(mot(nom, 15.0, 600.0, th.encre).wrap().grow(1.0).min_w(0.0))
                .child(bouton(&cle(id), None, if oui { "Oui" } else { "Non" }).fort_si(oui)
                    .el(th, move |s: &mut Etat| s.regler_un_plugin(&p, &reglage, Valeur::Oui(!oui))).checked(oui))
        }
    }
}

/// Les boutons des plugins dans la page Motion.
pub fn boutons_motion(s: &Etat) -> Vec<El> {
    s.plugins.magasin.actifs().filter_map(|p| {
        let b = boutons(s, p, Ou::Motion);
        (!b.is_empty()).then(|| col().w_full().gap(6.0).child(grand_titre(&s.theme, &p.nom)).children(b))
    }).collect()
}

/// Les palettes des plugins, sous les couleurs de Studio.
pub fn palettes(s: &Etat, actuelle: [u8; 3], change: fn(&mut Etat, [u8; 3])) -> Vec<El> {
    let th = &s.theme;
    s.plugins.magasin.actifs().flat_map(|p| p.palettes.iter().map(move |x| (p, x))).map(|(p, x)| {
        let cases = row().w_full().flex_wrap().gap(6.0).children(x.couleurs.iter().enumerate().map(|(i, &rvb)| {
            let choisie = actuelle == rvb;
            let e = el().size(36.0, 36.0).fill(rgb(rvb)).border(if choisie { 4.0 } else { 1.0 }, if choisie { th.focus } else { th.attenue });
            appuyable(e, &format!("palette/{}/{}/{i}", p.id, x.nom), &format!("{}, couleur {}", x.nom, i + 1), true, th, move |s: &mut Etat| {
                change(s, rvb);
                s.film.finir();
            }).checked(choisie)
        }));
        bloc_nomme(s, &x.nom, cases)
    }).collect()
}

fn bloc_nomme(s: &Etat, nom: &str, contenu: El) -> El {
    col().w_full().gap(6.0).child(mot(nom, 14.0, 600.0, s.theme.attenue).truncate()).child(contenu)
}
