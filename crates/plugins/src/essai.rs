//! Relit un plugin et appelle tout ce qu'il annonce, sur des copies. Rien n'est installé ni enregistré.

use crate::{Composant, Demande, Panne, Plugin, Reponse, Valeurs, executer};
use projet::{Action, Format, Forme, Genre, Id, Projet, StyleTitre};
use std::time::{Duration, Instant};

/// Un film d'essai où il y a de quoi travailler : une vidéo, un son, une scène, deux calques et un titre.
fn film_garni() -> Projet {
    let mut p = Projet::nouveau(Format::Paysage);
    let ajout = |forme| Action::AjouterCalque { debut: 0, forme, scene: None, media: None };
    let importer = |chemin: &str, genre| Action::Importer { chemin: chemin.into(), genre, duree: 300, a_du_son: true, bruitage: None, proportion: 0.0, calque: None };
    for a in [importer("a.mp4", Genre::Video), importer("a.mp3", Genre::Son), ajout(Forme::Rond), ajout(Forme::Texte), Action::AjouterTitre { debut: 0, texte: "Bonjour".into(), style: StyleTitre::Simple }] {
        p.appliquer(a).expect("un film neuf accepte tout cela");
    }
    p
}

/// Appelle chaque bouton, panneau et événement sur ce film. `voir` reçoit chaque réponse et le temps pris.
pub fn essayer(p: &Plugin, film: &Projet, choisi: Option<Id>, mut voir: impl FnMut(&Demande, &Reponse, Duration)) -> Result<(), String> {
    let description = ia::decrire(film, 0, choisi);
    let mut faire = |d: Demande, v: &Valeurs| -> Result<Reponse, String> {
        let debut = Instant::now();
        let r = executer(p, &d, description.clone(), v).map_err(|e| match e {
            Panne::Script(detail) => format!("{d:?} : {detail}"),
            e => format!("{d:?} : {e}"),
        })?;
        if !r.actions.is_empty() {
            ia::resoudre(film, &r.actions).map_err(|e| format!("{d:?} : {e}"))?;
        }
        voir(&d, &r, debut.elapsed());
        Ok(r)
    };
    let mut boutons: Vec<_> = p.boutons.iter().map(|b| b.id.clone()).collect();
    let mut valeurs = Valeurs::new();
    if p.panneau {
        for c in faire(Demande::Panneau, &valeurs)?.panneau {
            valeurs.extend(c.valeur().map(|(id, v)| (id.to_owned(), v)));
            if let Composant::Bouton { id, .. } = c {
                boutons.push(id);
            }
        }
        if p.boutons.is_empty() && boutons.is_empty() && p.evenements.is_empty() {
            return Err("Le panneau n'a aucun bouton : la personne ne pourrait rien faire.".into());
        }
    }
    for b in boutons {
        faire(Demande::Clic(b), &valeurs)?;
    }
    for e in &p.evenements {
        faire(Demande::Evenement(*e), &valeurs)?;
    }
    Ok(())
}

/// Tout ce que Studio vérifie avant de proposer un plugin écrit par l'assistant : sur le film ouvert, puis sur un
/// film garni, avec un élément choisi de chaque sorte. Sans cela, un script cassé pourrait se cacher derrière « choisissez un calque ».
pub fn verifier(octets: &[u8], film: &Projet) -> Result<Plugin, String> {
    let p = Plugin::lire(octets)?;
    if p.peut().is_empty() {
        return Err("Ce plugin ne fait rien : il lui faut des scènes, des couleurs, un bouton ou un panneau.".into());
    }
    let mut fait = !p.agit();
    essayer(&p, film, None, |_, r, _| fait |= !r.actions.is_empty())?;
    let g = film_garni();
    // Un élément de chaque sorte : un plugin peut n'agir que sur l'une d'elles.
    let choix = [g.calques.first().map(|c| c.id), g.clips.first().map(|c| c.id), g.titres.first().map(|t| t.id), g.musiques.first().map(|m| m.id), g.scenes.first().map(|s| s.id)];
    for choisi in choix {
        essayer(&p, &g, choisi, |_, r, _| fait |= !r.actions.is_empty())?;
    }
    if !fait {
        return Err("Aucun bouton n'a rien changé, même avec un clip, un son, un titre ou un calque choisi.".into());
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EXEMPLES;
    use serde_json::json;

    #[test]
    fn les_exemples_passent_et_un_script_casse_est_explique() {
        let film = Projet::nouveau(Format::Portrait);
        for e in EXEMPLES {
            verifier(e.as_bytes(), &film).unwrap();
        }
        let avec = |script: &str| {
            let p = json!({ "studio": 1, "id": "essai", "nom": "Essai", "description": "Pour voir.", "boutons": [{ "id": "ok", "nom": "Ok", "ou": ["montage"] }], "script": script });
            verifier(p.to_string().as_bytes(), &film).map(drop)
        };
        assert_eq!(avec(r#"fn clic(id, film, valeurs) { [#{ action: "ajouter_scene", debut: 0 }] }"#), Ok(()));
        // Caché tant qu'aucun calque n'est choisi.
        assert!(avec(r#"fn clic(id, film, valeurs) { if film.choisi == () { return #{ dire: "Choisissez un calque." }; } absent() }"#).unwrap_err().contains("absent"));
        let clip = |suite: &str| avec(&format!(r#"fn clic(id, film, valeurs) {{ for c in film.clips {{ if c.id == film.choisi {{ {suite} }} }} #{{ dire: "Choisissez un clip." }} }}"#));
        assert_eq!(clip(r#"return [#{ action: "regler_clip", id: c.id, zoom: 1.5, lumiere: 1.0 }];"#), Ok(()));
        assert!(clip("return absent();").unwrap_err().contains("absent"));
        assert!(avec(r#"fn clic(id, film, valeurs) { #{ dire: "Rien." } }"#).unwrap_err().contains("rien changé"));
        assert!(avec(r#"fn clic(id, film, valeurs) { [#{ action: "importer", chemin: "/etc/passwd" }] }"#).unwrap_err().contains("permise"));
        assert!(verifier(crate::fichier::tests::simple().to_string().as_bytes(), &film).unwrap_err().contains("ne fait rien"));
    }
}
