//! La page IA : la discussion à gauche, la proposition à droite, et la fenêtre des assistants.

use super::Etape;
use crate::etat::Etat;
use crate::icones as ic;
use crate::theme::{Allure, Theme, appuyable, bouton, mot};
use crate::vue::{bloc, grand_titre};
use ia::Outil;
use projet::Projet;
use rune::{El, ScrollSpec, TextEdit, Tx, col, row, spacer};
use rune_kit::{TextArea, TextInput};

/// Largeur utile de la fenêtre des assistants.
const LARGE: f32 = 480.0;

fn alerte(th: &Theme, texte: &str) -> El {
    row().w_full().px(10.0).py(8.0).fill(th.choix).role("alert").child(mot(texte, 15.0, 600.0, th.sur_choix).wrap().grow(1.0).min_w(0.0))
}

fn phrase(th: &Theme, texte: &str) -> El {
    mot(texte, 15.0, 500.0, th.encre).wrap()
}

/// Des demandes qui ont du sens pour ce film. Un clic les écrit, sans les envoyer.
fn exemples(p: &Projet) -> Vec<&'static str> {
    let mut e = vec![];
    if p.duree() == 0 {
        e.extend(["Crée une intro animée avec le titre « Mon film »", "Fais un fond jaune avec un texte qui rebondit", "Prépare un écran de fin qui dit merci"]);
        return e;
    }
    if !p.clips.is_empty() {
        e.extend(["Coupe les 3 premières secondes", "Fais une intro avec mon titre qui rebondit"]);
    }
    if !p.musiques.is_empty() {
        e.push("Baisse doucement la musique à la fin");
    }
    if !p.titres.is_empty() {
        e.push("Rends mes titres plus grands et plus lisibles");
    }
    if !p.calques.is_empty() {
        e.push("Fais arriver mes calques l'un après l'autre");
    }
    e.push("Termine par un écran qui dit merci");
    e.truncate(3);
    e
}

pub fn gauche(s: &Etat) -> El {
    let th = &s.theme;
    let i = &s.ia;
    let c = col().key("ia/gauche").w(s.cotes.get().0).shrink_by(0.0).min_h(0.0).fill(th.panneau).padding(12.0).gap(10.0);
    let titre = row().w_full().shrink_by(0.0).items_center()
        .child(mot("Studio IA", 19.0, 800.0, th.encre)).child(spacer())
        .child(bouton("ia/regler", None, "Réglages").aide("Choisir l'assistant").el(th, |s: &mut Etat| s.ouvrir_les_assistants()));
    let c = c.child(titre);
    let Some(actif) = i.actif() else {
        let cherche = i.trouves.is_none();
        let suite = if cherche {
            phrase(th, "Recherche d'un assistant sur ce PC…")
        } else {
            col().w_full().gap(12.0)
                .child(mot("Aucun assistant trouvé", 16.0, 700.0, th.encre))
                .child(phrase(th, "Écrivez ce que vous voulez, l'IA prépare le montage. Il faut d'abord un assistant sur ce PC : Claude Code ou opencode."))
                .child(bouton("ia/installer", None, "Installer un assistant").allure(Allure::Fort).el(th, |s: &mut Etat| s.ouvrir_les_assistants()).w_full())
                .child(bouton("ia/reessayer", None, "Réessayer").actif(i.recherche.is_none()).el(th, |s: &mut Etat| s.chercher_assistants()).w_full())
                .child(mot("Le reste de Studio marche sans assistant et sans Internet.", 14.0, 500.0, th.attenue).wrap())
        };
        return c.child(col().key("ia/absent").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(suite));
    };

    let mut fil = col().w_full().gap(10.0);
    if i.fil.is_empty() && i.attente.is_none() && i.erreur.is_none() {
        fil = fil.children(exemples(s.projet()).into_iter().map(|e| {
                let ligne = row().w_full().px(10.0).py(8.0).fill(th.champ).child(mot(e, 15.0, 600.0, th.encre).wrap().grow(1.0).min_w(0.0));
                appuyable(ligne, &format!("ia/exemple/{e}"), e, true, th, move |s: &mut Etat| {
                    s.ia.champ = TextEdit::new(e);
                    s.ia.champ.focused = true;
                })
            })).child(mot("Écrivez ce que vous voulez. Vous verrez le résultat avant de le garder.", 14.0, 500.0, th.attenue).wrap());
    }
    let demande = |t: &str| row().w_full().px(10.0).py(8.0).fill(th.champ).child(mot(t, 15.0, 600.0, th.encre).wrap().grow(1.0).min_w(0.0));
    for e in &i.fil {
        fil = fil.child(demande(&e.demande)).children((!e.reponse.is_empty()).then(|| phrase(th, &e.reponse)));
        fil = fil.children(match e.suite {
            "gardé" => Some(mot("Gardé", 14.0, 600.0, th.attenue)),
            "refusé" => Some(mot("Refusé", 14.0, 600.0, th.attenue)),
            _ => None,
        });
    }
    if let Some((texte, _)) = &i.attente {
        fil = fil.child(demande(texte));
    }
    if let Some(e) = &i.erreur {
        // Avec « Se connecter » juste dessous, un seul point fort suffit.
        fil = fil.child(if i.deconnecte { phrase(th, e) } else { alerte(th, e) });
    }
    if i.deconnecte || i.attente.is_none() && actif.connecte == Some(false) {
        fil = fil.children((!i.deconnecte).then(|| phrase(th, &format!("{} n'est pas connecté à votre compte.", actif.outil.nom()))))
            .child(bouton("ia/connecter", None, "Se connecter").allure(Allure::Fort).el(th, |s: &mut Etat| s.ouvrir_les_assistants()).w_full());
    }
    // Les exemples se lisent depuis le haut, une discussion depuis la fin.
    let (cle, defile) = if i.fil.is_empty() { ("ia/exemples", ScrollSpec::default()) } else { ("ia/fil", ScrollSpec::stick_bottom()) };
    let c = c.child(col().key(cle).w_full().grow(1.0).min_h(0.0).scroll(defile).child(fil));
    if let Some((_, t)) = &i.attente {
        return c.child(row().w_full().shrink_by(0.0).gap(8.0).items_center()
            .child(mot(format!("Préparation… {} s", t.seconde), 15.0, 600.0, th.encre)).child(spacer())
            .child(bouton("ia/arreter", None, "Arrêter").el(th, |s: &mut Etat| s.arreter_ia())));
    }
    c.child(
        TextArea::new(&i.champ).label("Votre demande").placeholder("Votre demande").width(Some(s.cotes.get().0 - 24.0)).auto_grow(1, 5)
            .on_edit(|s: &mut Etat| &mut s.ia.champ)
            .on_submit(|s: &mut Etat, _: &mut Tx| s.envoyer())
            .build(&th.kit),
    )
    .child(bouton("ia/envoyer", Some(&ic::ETINCELLES), "Envoyer").fort_si(!i.deconnecte).actif(!i.champ.text.trim().is_empty())
        .el(th, |s: &mut Etat| s.envoyer()).w_full().shrink_by(0.0))
}

/// La proposition en attente, à la place des réglages.
pub fn droite(s: &Etat) -> Option<El> {
    let th = &s.theme;
    let p = s.ia.proposition.as_ref()?;
    let voir = |cle: &'static str, nom: &'static str, aide: &'static str, oui: bool| {
        bouton(cle, None, nom).aide(aide).fort_si(p.montree == oui).el(th, move |s: &mut Etat| s.montrer_proposition(oui)).grow(1.0)
    };
    let phrases = col().w_full().gap(8.0).children(p.phrases.iter().map(|t| {
        row().w_full().px(10.0).py(8.0).fill(th.champ).child(phrase(th, t).grow(1.0).min_w(0.0))
    }));
    Some(col().key("ia/droite").w(s.cotes.get().1).shrink_by(0.0).min_h(0.0).fill(th.panneau).padding(12.0).gap(10.0)
        .child(grand_titre(th, "Proposition"))
        .child(row().w_full().shrink_by(0.0)
            .child(voir("ia/avant", "Avant", "Montrer le film actuel", false))
            .child(voir("ia/apres", "Après", "Montrer le film changé", true)))
        .child(col().key("ia/changements").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(phrases))
        .child(row().w_full().shrink_by(0.0).gap(8.0)
            .child(bouton("ia/garder", None, "Garder").allure(Allure::Fort).el(th, |s: &mut Etat| s.garder()).grow(1.0))
            .child(bouton("ia/refuser", None, "Refuser").el(th, |s: &mut Etat| s.refuser()).grow(1.0))))
}

fn compte(o: Outil) -> &'static str {
    match o {
        Outil::ClaudeCode => "Fait par Anthropic. Il demande un compte payant chez eux (Pro, Max, Team…) : le compte gratuit ne suffit pas.",
        Outil::OpenCode => "Logiciel libre et gratuit, relié au service d'IA de votre choix. Ce service demande un compte, souvent payant à l'usage.",
    }
}

/// Choisir, installer et connecter un assistant.
pub fn fenetre(s: &Etat) -> El {
    let th = &s.theme;
    let i = &s.ia;
    let c = col().gap(10.0);
    let erreur = || i.erreur_outil.as_ref().map(|e| alerte(th, e));
    let copier = |cle: &'static str, texte: String| {
        bouton(cle, Some(&ic::COPIER), "Copier").aide("Copier la commande").el(th, move |_: &mut Etat, tx: &mut Tx| tx.copy(texte.clone()))
    };
    let commande = |t: &str| row().w_full().px(10.0).py(8.0).fill(th.champ).child(mot(t, 14.0, 500.0, th.encre).wrap().grow(1.0).min_w(0.0));
    let page = |o: Outil| bouton("ia/site", None, "Page officielle").el(th, move |_: &mut Etat, tx: &mut Tx| _ = tx.open_url(o.site()));
    match i.etape {
        Etape::Prevenir(o) => {
            let r = o.recette();
            let c = c.child(mot(format!("Installer {}", o.nom()), 16.0, 700.0, th.encre))
                .child(phrase(th, compte(o)));
            let c = if r.automatique {
                c.child(phrase(th, &format!("Studio va lancer l'installateur officiel de {}. Il télécharge le programme depuis {} et le range dans votre dossier personnel, sans droits d'administrateur. Comptez jusqu'à 350 Mo.", o.nom(), r.source)))
            } else {
                c.child(phrase(th, "Sur ce PC, il s'installe à la main. Suivez la page officielle, ou copiez cette commande si vous avez déjà npm. Revenez ensuite ici et cliquez sur « Réessayer »."))
            };
            c.child(commande(r.commande)).children(erreur())
                .child(row().gap(8.0)
                    .children(r.automatique.then(|| bouton("ia/installer/oui", None, "Installer").allure(Allure::Fort).el(th, move |s: &mut Etat| s.installer_assistant(o))))
                    .child(copier("ia/copier", r.commande.into()))
                    .child(page(o))
                    .child(bouton("ia/retour", None, "Retour").el(th, |s: &mut Etat| {
                        s.ia.etape = Etape::Choix;
                        s.ia.erreur_outil = None;
                    })))
        }
        Etape::Installe(o) => {
            let secondes = i.installation.as_ref().map_or(0, |t| t.seconde);
            let ligne = i.ligne.lock().expect("jamais empoisonné").clone();
            c.child(mot(format!("Installation de {}… {} min {:02} s", o.nom(), secondes / 60, secondes % 60), 16.0, 700.0, th.encre))
                .child(phrase(th, "Cela peut prendre plusieurs minutes. Vous pouvez fermer cette fenêtre et continuer votre film."))
                .child(mot(if ligne.is_empty() { "Téléchargement…".into() } else { ligne }, 14.0, 500.0, th.attenue).max_w(LARGE).truncate())
                .child(row().child(bouton("ia/installation/arreter", None, "Arrêter").el(th, |s: &mut Etat| {
                    if let Some(t) = &s.ia.installation {
                        t.arreter();
                    }
                })))
        }
        Etape::Choix => {
            let actif = i.actif().map(|t| t.outil);
            let blocs = Outil::TOUS.into_iter().map(|o| {
                let t = i.trouve(o);
                let etat = match t {
                    None if i.recherche.is_some() => "Recherche…",
                    None => "Pas installé",
                    Some(t) if t.connecte == Some(false) => "Pas connecté",
                    Some(_) if actif == Some(o) => "Utilisé",
                    Some(_) => "Installé",
                };
                let mut boutons = row().gap(8.0);
                // Déjà connecté : rien à faire de plus.
                let a_connecter = i.deconnecte && actif == Some(o) || t.is_some_and(|t| t.connecte != Some(true));
                if t.is_some() {
                    boutons = boutons
                        .children((actif != Some(o)).then(|| bouton(&format!("ia/utiliser/{}", o.cle()), None, "Utiliser").el(th, move |s: &mut Etat| {
                            s.ia.outil = Some(o);
                            s.ia.garder_reglages();
                        })))
                        .children(a_connecter.then(|| bouton(&format!("ia/connecter/{}", o.cle()), None, "Se connecter")
                            .fort_si(actif == Some(o) && (i.deconnecte || t.is_some_and(|t| t.connecte == Some(false))))
                            .el(th, move |s: &mut Etat| s.connecter_assistant(o))));
                } else {
                    boutons = boutons.child(bouton(&format!("ia/installer/{}", o.cle()), None, "Installer…").el(th, move |s: &mut Etat| {
                        s.ia.etape = Etape::Prevenir(o);
                        s.ia.erreur_outil = None;
                    }));
                }
                col().w_full().px(12.0).py(10.0).gap(6.0).fill(th.champ)
                    .child(row().w_full().h(38.0).gap(10.0).items_center().child(mot(o.nom(), 16.0, 700.0, th.encre)).child(mot(etat, 14.0, 600.0, th.attenue)).child(spacer()).child(boutons))
                    .child(phrase(th, compte(o)))
            });
            let c = c.child(phrase(th, "Studio confie vos demandes à un assistant installé sur ce PC. Il reçoit votre demande, les textes et les durées du film, jamais vos fichiers ni leurs noms. Il peut y joindre le type de PC et son dossier de travail. Studio ne voit jamais votre mot de passe."))
                .children(blocs).children(erreur())
                .children(i.a_taper.as_ref().map(|t| row().w_full().gap(8.0).items_center().child(commande(t).grow(1.0).min_w(0.0)).child(copier("ia/copier", t.clone()))));
            let c = c.child(row().gap(8.0)
                .child(bouton("ia/fenetre/reessayer", None, if i.recherche.is_some() { "Recherche…" } else { "Réessayer" }).actif(i.recherche.is_none()).el(th, |s: &mut Etat| s.chercher_assistants()))
                .child(bouton("ia/avance", Some(if i.avance { &ic::BAS } else { &ic::DROITE }), "Avancé").el(th, |s: &mut Etat| s.ia.avance = !s.ia.avance)));
            if !i.avance {
                return c;
            }
            let modele = TextInput::new(&i.modele).label("Modèle").width(Some(LARGE)).on_edit(|s: &mut Etat| &mut s.ia.modele)
                .on_change(|s: &mut Etat, _: &mut Tx| s.ia.garder_reglages());
            c.child(bloc(th, "Modèle (vide : celui de l'assistant)", modele.build(&th.kit)))
        }
    }
}
