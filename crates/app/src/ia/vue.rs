//! La discussion de la page IA, et la fenêtre qui choisit l'assistant et son modèle.

use super::page::en_cours;
use super::{Etape, Ia};
use crate::confort::deplie;
use crate::etat::Etat;
use crate::icones as ic;
use crate::theme::{Allure, Theme, appuyable, bouton, mot};
use crate::vue::bloc;
use ia::{Modele, Outil};
use projet::Projet;
use rune::{El, ScrollSpec, Tx, col, el, row, spacer};
use rune_kit::{TextArea, TextInput};

/// Largeur utile de la fenêtre des assistants.
const LARGE: f32 = 480.0;

fn alerte(th: &Theme, texte: &str) -> El {
    row().w_full().px(10.0).py(8.0).fill(th.choix).role("alert").child(mot(texte, 15.0, 600.0, th.sur_choix).wrap().grow(1.0).min_w(0.0))
}

pub fn phrase(th: &Theme, texte: &str) -> El {
    mot(texte, 15.0, 500.0, th.encre).wrap()
}

/// Des demandes qui ont du sens pour ce film, déjà commencé. Un clic les envoie.
fn exemples(p: &Projet) -> Vec<&'static str> {
    let mut e = vec![];
    if !p.clips.is_empty() {
        e.extend(["Ajoute une intro animée au début, avec un grand titre", "Anime un bandeau avec un nom par-dessus la vidéo"]);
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

/// La discussion : celles du film, ce qui a été dit, puis de quoi écrire.
pub fn discussion(s: &Etat) -> El {
    let th = &s.theme;
    let i = &s.ia;
    let dedans = s.cotes.get().0 - 24.0;
    let large = dedans > 320.0;
    let c = col().key("ia/gauche").w(s.cotes.get().0).shrink_by(0.0).min_h(0.0).fill(th.panneau).padding(12.0).gap(10.0);
    let mut tete = row().w_full().shrink_by(0.0).gap(8.0)
        .child(bouton("ia/nouvelle", Some(&ic::PLUS), if large { "Nouvelle discussion" } else { "Nouvelle" }).aide("Commencer une nouvelle discussion").actif(!i.fil.is_empty())
            .el(th, |s: &mut Etat| s.nouvelle_discussion()));
    if !i.discussions.is_empty() {
        tete = tete.child(spacer()).child(bouton("ia/discussions", None, "Anciennes").aide("Les discussions de ce film").fort_si(i.voir_discussions)
            .el(th, |s: &mut Etat| s.ia.voir_discussions = !s.ia.voir_discussions));
    }
    let c = c.child(tete);
    if i.voir_discussions {
        return c.child(deplie(th, col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(anciennes(s)), "ia/anciennes"));
    }
    // Les exemples se lisent depuis le haut, une discussion depuis la fin.
    let commencee = !i.fil.is_empty() || i.attente.is_some() || i.a_envoyer.is_some();
    let (cle, defile) = if commencee { ("ia/fil", ScrollSpec::stick_bottom()) } else { ("ia/exemples", ScrollSpec::default()) };
    let c = c.child(col().key(cle).w_full().grow(1.0).min_h(0.0).scroll(defile).child(fil(s)));
    if let Some((_, t)) = &i.attente {
        return c.child(row().w_full().shrink_by(0.0).gap(8.0).items_center()
            .child(mot(format!("Préparation… {} s", t.seconde), 15.0, 600.0, th.encre)).child(spacer())
            .child(bouton("ia/arreter", None, "Arrêter").el(th, |s: &mut Etat| s.arreter_ia())));
    }
    if au_centre(s) {
        return c;
    }
    c.children(saisie(s, dedans))
}

/// Film vide et rien de dit : le champ est au centre de la page, pas en bas à gauche.
pub fn au_centre(s: &Etat) -> bool {
    s.vu().duree() == 0 && s.ia.fil.is_empty() && s.ia.attente.is_none() && s.ia.a_envoyer.is_none()
}

/// Le champ de la demande, puis le modèle et « Envoyer ». Dessiné à un seul endroit à la fois.
pub fn saisie(s: &Etat, large: f32) -> [El; 2] {
    let th = &s.theme;
    let i = &s.ia;
    let choisi = nom_choisi(s).map(|n| format!("Que changer dans « {n} » ?"));
    let modele = i.nom_du_modele(i.modele_choisi());
    [
        col().w_full().shrink_by(0.0).fill(th.champ).child(
            TextArea::new(&i.champ).label("Votre demande").placeholder(choisi.as_deref().unwrap_or("Décrivez ce que vous voulez")).width(Some(large)).auto_grow(2, 5)
                .on_edit(|s: &mut Etat| &mut s.ia.champ)
                .on_submit(|s: &mut Etat, _: &mut Tx| s.envoyer())
                .build(&th.kit),
        ),
        row().w_full().shrink_by(0.0).gap(8.0)
            .child(bouton("ia/modele", None, &modele).aide("Choisir le modèle de l'IA").actif(i.actif().is_some())
                .el(th, |s: &mut Etat| s.ouvrir_les_modeles()).grow(1.0).min_w(0.0).clip_soft(0.0))
            .child(bouton("ia/envoyer", Some(&ic::ETINCELLES), "Envoyer").fort_si(!i.deconnecte).actif(!i.champ.text.trim().is_empty() && i.a_envoyer.is_none())
                .el(th, |s: &mut Etat| s.envoyer())),
    ]
}

/// Ce dont on parle : le nom de l'élément choisi.
fn nom_choisi(s: &Etat) -> Option<String> {
    let (id, p) = (s.choix?, s.projet());
    if let Some(c) = s.calque_choisi() {
        return Some(crate::motion::nom_calque(c).chars().take(24).collect());
    }
    if let Some(t) = p.titres.iter().find(|t| t.id == id) {
        return Some(t.texte.replace('\n', " ").chars().take(24).collect());
    }
    if p.scenes.iter().any(|x| x.id == id) {
        return Some(crate::timeline::nom_scene(s, id));
    }
    Some(if p.clips.iter().any(|c| c.id == id) { "ce clip" } else { "ce son" }.into())
}

fn fil(s: &Etat) -> El {
    let th = &s.theme;
    let i = &s.ia;
    let demande = |t: &str| row().w_full().px(10.0).py(8.0).fill(th.champ).child(mot(t, 15.0, 600.0, th.encre).wrap().grow(1.0).min_w(0.0));
    let mut fil = col().w_full().gap(10.0);
    if i.fil.is_empty() && i.attente.is_none() && i.a_envoyer.is_none() && i.erreur.is_none() {
        fil = fil.child(mot("Écrivez ce que vous voulez, avec vos mots. Vous verrez le résultat avant de le garder.", 15.0, 500.0, th.attenue).wrap());
        // Film vide : les départs sont déjà en grand à côté.
        if s.projet().duree() > 0 {
            fil = fil.children(exemples(s.projet()).into_iter().chain([super::page::PLUGIN]).map(|e| {
                appuyable(demande(e), &format!("ia/exemple/{e}"), e, true, th, move |s: &mut Etat| _ = s.demander_a_l_ia(e.into()))
            }));
        }
    }
    for (n, e) in i.fil.iter().enumerate() {
        fil = fil.child(demande(&e.demande)).children((!e.reponse.is_empty()).then(|| phrase(th, &e.reponse)));
        fil = fil.children(e.plugin.clone().map(|p| {
            bouton(&format!("ia/plugin/{n}"), None, "Voir le plugin").el(th, move |s: &mut Etat| s.montrer_le_plugin(&p)).w_full()
        }));
        fil = fil.children(match e.suite.as_str() {
            "gardé" => Some(mot("Gardé", 14.0, 600.0, th.attenue)),
            "refusé" => Some(mot("Refusé", 14.0, 600.0, th.attenue)),
            _ => None,
        });
    }
    if let Some(p) = &i.proposition {
        fil = fil.child(col().w_full().gap(4.0).children(p.phrases.iter().map(|t| {
            row().w_full().gap(8.0).child(el().size(6.0, 6.0).mt(7.0).shrink_by(0.0).fill(th.choix)).child(phrase(th, t).grow(1.0).min_w(0.0))
        })));
    }
    if let Some(texte) = i.attente.as_ref().map(|a| &a.0).or(i.a_envoyer.as_ref()) {
        fil = fil.child(demande(texte));
    }
    if i.a_envoyer.is_some() {
        fil = fil.child(phrase(th, "Recherche de l'assistant sur ce PC. Votre demande part juste après."));
    }
    if let Some(e) = &i.erreur {
        // Avec un bouton fort juste dessous, un seul point fort suffit.
        fil = fil.child(if i.deconnecte || i.changer_de_modele { phrase(th, e) } else { alerte(th, e) });
    }
    if i.changer_de_modele {
        fil = fil.child(bouton("ia/changer", None, "Choisir un autre modèle").allure(Allure::Fort).el(th, |s: &mut Etat| s.ouvrir_les_modeles()).w_full());
    }
    if let Some(actif) = i.actif().filter(|a| i.deconnecte || i.attente.is_none() && a.connecte == Some(false)) {
        fil = fil.children((!i.deconnecte).then(|| phrase(th, &format!("{} n'est pas connecté à votre compte.", actif.outil.nom()))))
            .child(bouton("ia/connecter", None, "Se connecter").allure(Allure::Fort).el(th, |s: &mut Etat| s.ouvrir_les_assistants()).w_full());
    }
    fil
}

/// Les discussions de ce film, la plus récente en haut.
fn anciennes(s: &Etat) -> El {
    let th = &s.theme;
    col().w_full().gap(6.0).children(s.ia.discussions.iter().rev().map(|d| {
        let (quand, ouverte) = (d.quand, s.ia.ouverte == Some(d.quand));
        let titre = d.fil.first().map_or("", |e| e.demande.as_str());
        let n = d.fil.len();
        let (fond, encre, sous) = if ouverte { (th.choix, th.sur_choix, th.sur_choix) } else { (th.champ, th.encre, th.attenue) };
        let e = col().w_full().px(10.0).py(8.0).gap(3.0).fill(fond)
            .child(mot(titre, 15.0, 600.0, encre).w_full().truncate())
            .child(mot(format!("{}, {n} demande{}", crate::versions::age(quand), if n > 1 { "s" } else { "" }), 13.0, 500.0, sous));
        appuyable(e, &format!("ia/discussion/{quand}"), &format!("Reprendre : {titre}"), true, th, move |s: &mut Etat| s.reprendre_la_discussion(Some(quand)))
    }))
}

pub fn compte(o: Outil) -> &'static str {
    match o {
        Outil::ClaudeCode => "Fait par Anthropic. Il demande un compte payant chez eux (Pro, Max, Team…) : le compte gratuit ne suffit pas.",
        Outil::OpenCode => "Logiciel libre et gratuit. Studio n'utilise que ses modèles gratuits, avec une limite d'utilisation.",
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
            en_cours(th, o, i.installation.as_ref().map_or(0, |t| t.seconde), &i.ligne.lock().expect("jamais empoisonné"))
        }
        Etape::Modele => choix_du_modele(s),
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
                        .children((actif != Some(o)).then(|| bouton(&format!("ia/utiliser/{}", o.cle()), None, "Utiliser").el(th, move |s: &mut Etat| s.utiliser_assistant(o))))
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
            c.child(row().gap(8.0)
                .child(bouton("ia/fenetre/reessayer", None, if i.recherche.is_some() { "Recherche…" } else { "Réessayer" }).actif(i.recherche.is_none()).el(th, |s: &mut Etat| s.chercher_assistants()))
                .children(actif.map(|_| bouton("ia/fenetre/modele", None, "Choisir le modèle").el(th, |s: &mut Etat| s.ouvrir_les_modeles()))))
        }
    }
}

pub fn titre(s: &Etat) -> &'static str {
    if s.ia.etape == Etape::Modele { "Modèle de l'IA" } else { "Assistant du Studio IA" }
}

impl Ia {
    pub(super) fn nom_du_modele(&self, id: &str) -> String {
        if id.is_empty() {
            return "Modèle par défaut".into();
        }
        let connu = self.liste.as_ref().and_then(|l| l.1.as_ref().ok()).and_then(|v| v.iter().find(|m| m.id == id));
        connu.map_or_else(|| id.rsplit('/').next().unwrap_or(id).to_owned(), |m| m.nom.clone())
    }
}

/// Une courte sélection pour qui débute : les plus récents de chaque sorte.
fn courte(tous: &[Modele]) -> Vec<&Modele> {
    let mut phrases: Vec<&str> = vec![];
    tous.iter().for_each(|m| if !phrases.contains(&m.phrase) { phrases.push(m.phrase) });
    let par_phrase = if phrases.len() == 1 { 8 } else { 2 };
    phrases.into_iter().flat_map(|p| tous.iter().filter(move |m| m.phrase == p).take(par_phrase)).take(8).collect()
}

/// Un clic choisit et ferme. Chaque modèle dit à quoi il est bon.
fn choix_du_modele(s: &Etat) -> El {
    let th = &s.theme;
    let i = &s.ia;
    let Some(outil) = i.actif().map(|t| t.outil) else { return col() };
    let choisi = i.modele_choisi();
    let ligne = |id: &str, nom: &str, chez: &str, texte: &str| {
        let ici = choisi == id;
        let (fond, encre, sous) = if ici { (th.choix, th.sur_choix, th.sur_choix) } else { (th.champ, th.encre, th.attenue) };
        let e = col().w_full().px(12.0).py(8.0).gap(3.0).fill(fond)
            .child(row().w_full().gap(8.0).items_center().child(mot(nom, 16.0, 700.0, encre).truncate().grow(1.0).min_w(0.0)).child(mot(chez, 13.0, 500.0, sous)))
            .child(mot(texte, 15.0, 500.0, encre).wrap());
        let id = id.to_owned();
        appuyable(e, &format!("ia/modele/{id}"), &format!("{nom}. {texte}"), true, th, move |s: &mut Etat| {
            s.choisir_modele(&id);
            s.fermer_fenetre();
        }).role("radio").checked(ici)
    };
    let defaut = match outil {
        Outil::ClaudeCode => "Claude Code choisit selon votre compte. Bien pour commencer.",
        Outil::OpenCode => "Studio prend le premier modèle gratuit de la liste.",
    };
    let mut c = col().w_full().gap(10.0).child(ligne("", "Par défaut", "", defaut));
    match i.liste.as_ref().filter(|l| l.0 == outil).map(|l| &l.1) {
        Some(Ok(tous)) => {
            let cherche = i.cherche.text.trim().to_lowercase();
            let montres = if i.avance { tous.iter().filter(|m| format!("{} {}", m.id, m.nom).to_lowercase().contains(&cherche)).take(60).collect() } else { courte(tous) };
            // Le modèle choisi se voit toujours, même s'il n'est pas dans la sélection.
            let hors = tous.iter().filter(|m| m.id == choisi && !i.avance && !montres.contains(m));
            if i.avance {
                c = c.child(TextInput::new(&i.cherche).label("Chercher un modèle").placeholder("Chercher un modèle").width(Some(LARGE)).on_edit(|s: &mut Etat| &mut s.ia.cherche).build(&th.kit));
            }
            let vide = montres.is_empty();
            c = c.children(hors.chain(montres.iter().copied()).map(|m| ligne(&m.id, &m.nom, m.id.split_once('/').map_or("", |x| x.0), m.phrase)))
                .children(vide.then(|| phrase(th, "Aucun modèle avec ce nom.")));
            if tous.len() > courte(tous).len() {
                c = c.child(bouton("ia/tous", Some(if i.avance { &ic::HAUT } else { &ic::BAS }), &if i.avance { "Montrer la sélection".to_owned() } else { format!("Les {} modèles", tous.len()) })
                    .el(th, |s: &mut Etat| s.ia.avance = !s.ia.avance).w_full());
            }
        }
        Some(Err(e)) => {
            c = c.child(phrase(th, &format!("La liste n'a pas pu être lue. {e}")))
                .child(row().child(bouton("ia/modeles/reessayer", None, "Réessayer").actif(i.lecture.is_none()).el(th, |s: &mut Etat| s.lire_les_modeles())));
        }
        None => c = c.child(mot(format!("Lecture des modèles de {}…", outil.nom()), 15.0, 500.0, th.attenue)),
    }
    // shortcut: pas de nom tapé à la main pour opencode, il pourrait être payant ; à rouvrir avec une clé payante.
    c = c.children((outil == Outil::ClaudeCode).then(|| {
        let taper = TextInput::new(&i.modele).label("Un autre modèle").placeholder("Son nom exact").width(Some(LARGE - 90.0)).on_edit(|s: &mut Etat| &mut s.ia.modele)
            .on_submit(|s: &mut Etat, _: &mut Tx| s.utiliser_le_modele_tape());
        bloc(th, "Un autre, si vous connaissez son nom", row().w_full().gap(8.0).child(taper.build(&th.kit))
            .child(bouton("ia/modele/taper", None, "Utiliser").el(th, |s: &mut Etat| s.utiliser_le_modele_tape())))
    }));
    c
        .child(row().w_full().gap(8.0).items_center()
            .child(mot(format!("Assistant : {}", outil.nom()), 15.0, 500.0, th.attenue)).child(spacer())
            .child(bouton("ia/changer-assistant", None, "Changer d'assistant").el(th, |s: &mut Etat| s.ouvrir_les_assistants())))
}

impl Etat {
    fn utiliser_le_modele_tape(&mut self) {
        let m = self.ia.modele.text.clone();
        self.choisir_modele(&m);
        self.fermer_fenetre();
    }
}
