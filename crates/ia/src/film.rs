//! Le film décrit à l'assistant : des numéros, des temps et des textes. Jamais un chemin ni un nom de fichier.

use projet::{Genre, Id, Images, Projet};
use serde_json::{Value, json};

/// shortcut: un film plus gros est refusé en entier ; à découper autour du curseur si ça arrive en vrai.
pub const FILM_MAX: usize = 100_000;

pub fn decrire(p: &Projet, curseur: Images, choisi: Option<Id>) -> Value {
    let ecrire = |v: serde_json::Result<Value>| alleger(v.expect("un film s'écrit toujours en JSON"));
    let clips = p.clips_places().map(|(debut, c)| {
        let mut v = ecrire(serde_json::to_value(c));
        v["debut"] = debut.into();
        v
    });
    // Écrit champ par champ : c'est le seul endroit du film qui connaît un chemin.
    let medias = p.medias.iter().map(|m| match m.genre {
        Genre::Image => json!({ "id": m.id, "genre": m.genre }),
        _ => json!({ "id": m.id, "genre": m.genre, "duree": m.duree, "a_du_son": m.a_du_son }),
    });
    let scenes = p.scenes.iter().map(|s| {
        let (debut, duree) = p.bornes(s.id);
        let mut v = json!({ "id": s.id, "debut": debut, "duree": duree });
        if !s.nom.is_empty() {
            v["nom"] = s.nom.as_str().into();
        }
        if s.rangee {
            v["seulement_dans_medias"] = true.into();
        }
        if p.copies(s.id).count() > 1 {
            // Le même nombre pour toutes les copies liées.
            v["copies"] = s.cle().into();
        }
        v
    });
    json!({
        "format": p.format,
        "duree": p.duree(),
        "curseur": curseur,
        "choisi": choisi,
        "medias": medias.collect::<Vec<_>>(),
        "clips": clips.collect::<Vec<_>>(),
        "titres": p.titres.iter().map(|t| ecrire(serde_json::to_value(t))).collect::<Vec<_>>(),
        "musiques": p.musiques.iter().map(|m| ecrire(serde_json::to_value(m))).collect::<Vec<_>>(),
        "scenes": scenes.collect::<Vec<_>>(),
        "calques": p.calques.iter().map(|c| ecrire(serde_json::to_value(c))).collect::<Vec<_>>(),
        "pistes_coupees": p.coupees,
        "tout_suit": p.tout_suit,
    })
}

/// Enlève le vide et arrondit : `0.09` plutôt que `0.09000000357627869`.
fn alleger(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => json!((n.as_f64().unwrap_or(0.0) * 1e4).round() / 1e4),
        Value::Array(a) => a.into_iter().map(alleger).collect(),
        Value::Object(o) => {
            let vide = |v: &Value| v.is_null() || v.as_array().is_some_and(Vec::is_empty) || v.as_str() == Some("");
            o.into_iter().filter(|(_, v)| !vide(v)).map(|(k, v)| (k, alleger(v))).collect()
        }
        v => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::{Action, Format, Piste};

    #[test]
    fn aucun_chemin_ni_nom_de_fichier_ne_sort() {
        let mut p = Projet::nouveau(Format::Portrait);
        for (chemin, genre) in [("/home/camille/Vidéos/plage.mp4", Genre::Video), ("C:\\Users\\camille\\chanson.mp3", Genre::Son), ("/home/camille/moi.png", Genre::Image)] {
            p.appliquer(Action::Importer { chemin: chemin.into(), genre, duree: 90, a_du_son: true, bruitage: None, proportion: 1.0, calque: None }).unwrap();
        }
        p.appliquer(Action::AjouterTitre { debut: 0, texte: "Été".into(), style: projet::StyleTitre::Grand }).unwrap();
        p.appliquer(Action::AjouterCalque { debut: 0, forme: projet::Forme::Image, scene: None, media: Some(p.medias[2].id) }).unwrap();
        p.appliquer(Action::CouperPiste { piste: Piste::Sons, coupee: true }).unwrap();
        let t = decrire(&p, 12, None).to_string();
        for secret in ["camille", "plage", "chanson", "moi.png", "chemin", "home", "Users"] {
            assert!(!t.contains(secret), "{secret} : {t}");
        }
        assert!(t.contains("Été") && t.contains("\"taille\":0.2") && t.contains("\"curseur\":12"), "{t}");
    }
}
