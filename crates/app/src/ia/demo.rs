//! La page IA dans tous ses états, pour les captures. Aucun assistant n'est lancé.

use super::{Etape, Travail};
use crate::demo::montage;
use crate::etat::{Etat, Fenetre, Page};
use crate::theme::Theme;
use ia::{Erreur, Outil, Reponse, Trouve};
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
    s.ia.avance = true;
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

pub fn zoom(s: &mut Etat) {
    proposition(s);
    s.zoomer(3.0);
    s.faire_defiler(100.0);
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
    let (l, h) = Format::Paysage.taille_apercu();
    let mut image = [0, 0, 0, 255].repeat((l * h) as usize);
    rendu::Moteur::nouveau(l as u16, h as u16).dessiner(s.vu(), s.position, &mut image);
    s.image.set(l, h, image);
    s.figer();
}
