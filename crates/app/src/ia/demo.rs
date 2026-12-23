//! La page IA dans tous ses états, pour les captures. Aucun assistant n'est lancé.

use super::discussions::Discussion;
use super::{Etape, Travail};
use crate::demo::montage;
use crate::etat::{Etat, Fenetre, Page};
use crate::theme::Theme;
use ia::{Erreur, Modele, Outil, Reponse, Trouve};
use projet::Format;
use rune::TextEdit;
use serde_json::json;

pub fn sans_assistant(s: &mut Etat) {
    montage(s);
    (s.page, s.ia.trouves) = (Page::Ia, Some(vec![]));
    s.choisir(None);
}

pub fn attente(s: &mut Etat) {
    vide(s);
    s.ia.attente = Some(("Fais une intro avec mon titre qui rebondit".into(), Travail { seconde: 7, ..Travail::nouveau() }));
}

pub fn clair(s: &mut Etat) {
    proposition(s);
    s.theme = Theme::nouveau(false);
}

pub fn erreur(s: &mut Etat) {
    vide(s);
    s.ia.champ = TextEdit::new("Coupe les 3 premières secondes");
    s.ia.erreur = Some(Erreur::PasConnecte.to_string());
    s.ia.deconnecte = true;
}

pub fn assistants(s: &mut Etat) {
    vide(s);
    s.ia.trouves.iter_mut().flatten().for_each(|t| t.connecte = Some(false));
    s.fenetre = Some(Fenetre::Ia);
}

pub fn installer(s: &mut Etat) {
    vide(s);
    s.ia.etape = Etape::Prevenir(Outil::ClaudeCode);
    s.ia.erreur_outil = Some("L'installation n'a pas réussi. Vérifiez Internet et la place sur le disque, puis réessayez.".into());
    s.fenetre = Some(Fenetre::Ia);
}

pub fn vide(s: &mut Etat) {
    montage(s);
    s.choisir(None);
    s.ia.trouves = Some(vec![Trouve { outil: Outil::ClaudeCode, programme: "claude".into(), majeure: 2, connecte: Some(true) }]);
    s.page = Page::Ia;
}

/// Un film neuf : les départs en un clic.
pub fn depart(s: &mut Etat) {
    s.ia.trouves = Some(vec![Trouve { outil: Outil::OpenCode, programme: "opencode".into(), majeure: 1, connecte: None }]);
    s.page = Page::Ia;
    crate::scenes::dessiner_pour_la_demo(s);
    s.figer();
}

pub fn installation(s: &mut Etat) {
    sans_assistant(s);
    s.ia.etape = Etape::Installe(Outil::ClaudeCode);
    s.ia.installation = Some(Travail { seconde: 74, ..Travail::nouveau() });
}

/// opencode sans modèle choisi, quand sa limite gratuite est atteinte.
pub fn limite(s: &mut Etat) {
    depart(s);
    s.ia.champ = TextEdit::new("Crée une intro animée");
    s.ia.erreur = Some(Erreur::Limite.to_string());
    s.ia.changer_de_modele = true;
}

pub fn modeles(s: &mut Etat) {
    depart(s);
    let un = |id: &str, nom: &str, phrase| Modele { id: id.into(), nom: nom.into(), phrase };
    let (gratuit, peu, cher) = ("Gratuit, avec une limite. Bien pour essayer.", "Peu cher. Pour couper, déplacer, changer un texte.", "Plus cher. Pour un film animé entier ou un plugin.");
    s.ia.liste = Some((Outil::OpenCode, Ok(vec![un("opencode/a", "Exemple gratuit", gratuit), un("opencode/b", "Autre gratuit", gratuit), un("opencode/c", "Troisième gratuit", gratuit),
        un("service/d", "Exemple rapide", peu), un("opencode/e", "Exemple soigné", cher)])));
    s.ia.modeles.insert(Outil::OpenCode.cle(), "service/d".into());
    s.ia.etape = Etape::Modele;
    s.fenetre = Some(Fenetre::Ia);
}

/// Un film entier, écrit par l'exemple du mode d'emploi de l'assistant.
fn film_propose(s: &mut Etat) {
    depart(s);
    let r = ia::film_d_exemple();
    s.proposer("Crée une annonce animée pour ma porte ouverte".into(), r);
    peindre(s);
}

pub fn film(s: &mut Etat) {
    film_propose(s);
    // La deuxième scène, une fois en place.
    s.position = 150;
    peindre(s);
}

pub fn construit(s: &mut Etat) {
    film_propose(s);
    s.garder();
    s.message = None;
    s.confort.annonce = None;
    let scene = s.projet().scenes[0].id;
    s.choisir(Some(scene));
    s.position = 60;
    peindre(s);
}

pub fn calque(s: &mut Etat) {
    construit(s);
    s.choisir(s.projet().calques.iter().find(|c| !c.texte.is_empty()).map(|c| c.id));
    s.motion.animation = true;
    s.figer();
}

pub fn anciennes(s: &mut Etat) {
    vide(s);
    let il_y_a = |minutes: u64| std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64) - minutes * 60_000;
    let dire = |t: &str| ia::Echange { demande: t.into(), reponse: "Voilà.".into(), actions: vec![], plugin: None, suite: "gardé".into() };
    s.ia.discussions = [(4000, "Coupe les silences du début"), (130, "Ajoute une intro animée au début, avec un grand titre"), (3, "Crée un plugin pour les anniversaires")]
        .map(|(age, t)| Discussion { quand: il_y_a(age), fil: vec![dire(t)] }).into();
    s.ia.ouverte = s.ia.discussions.last().map(|d| d.quand);
    s.ia.voir_discussions = true;
}

pub fn plugin(s: &mut Etat) {
    vide(s);
    s.proposer("fais moi un truc pour les noms à la fin".into(), Reponse {
        message: "J'ai préparé un plugin : vous écrivez les noms, il fait la scène du générique.".into(), actions: vec![], plugin: Some(plugins::EXEMPLES[1].into()),
    });
    s.figer();
}

pub fn proposition(s: &mut Etat) {
    vide(s);
    s.proposer("Ajoute un logo".into(), Reponse { message: "Importez d'abord votre logo, je le placerai ensuite. Où le voulez-vous ?".into(), actions: vec![], plugin: None });
    let (clip, titre) = (s.projet().clips[0].id, s.projet().titres[0].id);
    s.proposer("Fais une intro avec mon titre qui rebondit".into(), Reponse {
        message: "Je propose une intro de 3 secondes : un fond jaune, puis votre titre qui rebondit.".into(),
        actions: vec![
            json!({"action": "ajouter_scene", "debut": 0}),
            json!({"action": "ajouter_calque", "debut": 0, "forme": "fond", "scene": -1}),
            json!({"action": "modifier_calque", "calque": {"id": -2, "duree": 90, "couleur": [249, 200, 14]}}),
            json!({"action": "ajouter_calque", "debut": 6, "forme": "texte", "scene": -1}),
            json!({"action": "modifier_calque", "calque": {"id": -4, "texte": "Un été à la mer", "couleur": [23, 24, 28], "taille": 0.2, "duree": 84}}),
            json!({"action": "animer_calque", "id": -4, "moment": "entree", "effet": "rebondit", "duree": 18}),
            json!({"action": "deplacer", "id": titre, "debut": 100}),
            json!({"action": "fondre", "id": clip, "debut": 0, "fin": 15}),
        ],
        plugin: None,
    });
    peindre(s);
}

/// L'image du film et celles des scènes, sans attendre le travail en fond.
fn peindre(s: &mut Etat) {
    crate::scenes::dessiner_pour_la_demo(s);
    let (l, h) = Format::Paysage.taille_apercu();
    let mut image = [0, 0, 0, 255].repeat((l * h) as usize);
    rendu::Moteur::nouveau(l as u16, h as u16).dessiner(s.vu(), s.position, &mut image);
    s.image.set(l, h, image);
    s.figer();
}
