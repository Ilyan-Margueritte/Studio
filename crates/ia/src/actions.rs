//! Des actions écrites par l'assistant à de vraies [`Action`], vérifiées sur une copie du film.

use projet::{Action, Id, Projet};
use serde_json::{Map, Value};

/// Les seules actions acceptées. Aucune ne lit ni n'écrit sur le disque : `importer`, `retrouver_media` et `retirer_media` n'y sont pas.
/// C'est ici qu'on ajoutera celles des plugins.
pub const PERMISES: [&str; 34] = [
    "changer_format",
    "poser",
    "inserer",
    "enchainer",
    "changer_transition",
    "filtrer",
    "vitesse",
    "cadrer_clip",
    "zoomer_lentement",
    "couper",
    "deplacer_clip",
    "rogner",
    "deplacer",
    "volume",
    "fondre",
    "regler_clip",
    "couper_piste",
    "ajouter_titre",
    "modifier_titre",
    "ajouter_scene",
    "etirer_scene",
    "creer_scene",
    "ajouter_element",
    "poser_scene",
    "ranger_scene",
    "detacher_scene",
    "renommer",
    "dupliquer",
    "ajouter_calque",
    "modifier_calque",
    "regler_calque",
    "animer_calque",
    "ordonner_calque",
    "supprimer",
];
const ACTIONS_MAX: usize = 200;

/// Les vraies actions, et le film une fois faites. Ou pourquoi l'une d'elles est refusée, pour
/// l'assistant : la personne ne lit pas ce texte.
pub fn resoudre(p: &Projet, demandes: &[Value]) -> Result<(Vec<Action>, Projet), String> {
    if demandes.len() > ACTIONS_MAX {
        return Err(format!("Trop d'actions : {ACTIONS_MAX} au plus."));
    }
    let mut essai = p.clone();
    let (mut actions, mut neufs) = (vec![], vec![]);
    for (i, d) in demandes.iter().enumerate() {
        let refus = |e: String| format!("Action {} ({d}) : {e}", i + 1);
        let action = traduire(&essai, d, &neufs).map_err(refus)?;
        neufs.push(essai.appliquer(action.clone()).map_err(|e| refus(e.to_string()))?);
        actions.push(action);
    }
    // Mêmes contrôles qu'à l'ouverture d'un film : rien d'illisible ne sera enregistré.
    Projet::lire(&essai.ecrire())?;
    if !demandes.is_empty() && essai == *p {
        return Err("Ces actions ne changent rien au film.".into());
    }
    Ok((actions, essai))
}

fn traduire(p: &Projet, d: &Value, neufs: &[Option<Id>]) -> Result<Action, String> {
    let mut o = d.as_object().ok_or("ce n'est pas un objet JSON")?.clone();
    let nom = o.get("action").and_then(Value::as_str).unwrap_or_default().to_owned();
    if !PERMISES.contains(&nom.as_str()) {
        return Err("cette action n'est pas permise".into());
    }
    numeros(&mut o, neufs)?;
    match nom.as_str() {
        "modifier_calque" => completer(&mut o, "calque", |id| p.calques.iter().find(|c| c.id == id).map(serde_json::to_value))?,
        "modifier_titre" => completer(&mut o, "titre", |id| p.titres.iter().find(|t| t.id == id).map(serde_json::to_value))?,
        _ => {}
    }
    serde_json::from_value(Value::Object(o)).map_err(|e| e.to_string())
}

/// `-3` désigne l'élément créé par la troisième action.
fn numeros(o: &mut Map<String, Value>, neufs: &[Option<Id>]) -> Result<(), String> {
    for (cle, v) in o.iter_mut() {
        if let ("calque" | "titre", Value::Object(dedans)) = (cle.as_str(), &mut *v) {
            numeros(dedans, neufs)?;
        } else if let ("id" | "scene", Some(n)) = (cle.as_str(), v.as_i64().filter(|n| *n < 0)) {
            let id = usize::try_from(-n - 1).ok().and_then(|i| neufs.get(i).copied().flatten());
            *v = id.ok_or(format!("{n} ne désigne aucun élément créé avant"))?.into();
        }
    }
    Ok(())
}

/// Une modification peut n'écrire que ce qui change : le reste vient de l'élément actuel.
fn completer(o: &mut Map<String, Value>, cle: &str, actuel: impl Fn(Id) -> Option<serde_json::Result<Value>>) -> Result<(), String> {
    let voulu = o.get(cle).and_then(Value::as_object).ok_or(format!("il manque « {cle} »"))?.clone();
    let id = voulu.get("id").and_then(Value::as_u64).and_then(|i| Id::try_from(i).ok()).ok_or("il manque « id »")?;
    let mut complet = actuel(id).ok_or("cet élément n'existe pas")?.map_err(|e| e.to_string())?;
    projet::completer(&mut complet, voulu)?;
    o.insert(cle.to_owned(), complet);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::{Format, Forme, Genre};
    use serde_json::json;

    fn film() -> Projet {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::Importer { chemin: "/secret/vacances.mp4".into(), genre: Genre::Video, duree: 300, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        p
    }

    #[test]
    fn refuse_ce_qui_touche_au_disque_et_ce_qui_est_inconnu() {
        for a in ["importer", "retrouver_media", "retirer_media", "ajouter_sous_titres", "coller", "effacer_le_disque"] {
            let e = resoudre(&film(), &[json!({"action": a, "id": 1, "chemin": "/etc/passwd", "genre": "video", "duree": 30, "a_du_son": false, "titres": []})]).unwrap_err();
            assert!(e.contains("pas permise"), "{e}");
        }
        assert!(resoudre(&film(), &[json!("supprimer")]).is_err());
        assert!(resoudre(&film(), &vec![json!({"action": "ajouter_scene", "debut": 0}); 201]).unwrap_err().contains("Trop"));
    }

    #[test]
    fn coupe_les_trois_premieres_secondes() {
        let p = film();
        let clip = p.clips[0].id;
        let (actions, apres) = resoudre(&p, &[json!({"action": "couper", "image": 90}), json!({"action": "supprimer", "id": clip})]).unwrap();
        assert_eq!((actions.len(), apres.duree(), apres.clips[0].depuis), (2, 210, 90));
        assert_eq!(p.duree(), 300, "le vrai film n'a pas bougé");
    }

    #[test]
    fn un_element_neuf_se_modifie_en_partie() {
        let demandes = [
            json!({"action": "ajouter_scene", "debut": 0}),
            json!({"action": "ajouter_calque", "debut": 0, "forme": "texte", "scene": -1}),
            json!({"action": "modifier_calque", "calque": {"id": -2, "texte": "Salut", "taille": 0.3}}),
        ];
        let (_, apres) = resoudre(&film(), &demandes).unwrap();
        let c = &apres.calques[0];
        assert_eq!((c.texte.as_str(), c.taille.base, c.forme, c.scene), ("Salut", 0.3, Forme::Texte, apres.scenes[0].id));
        let faute = |calque: Value| resoudre(&film(), &[demandes[0].clone(), demandes[1].clone(), json!({"action": "modifier_calque", "calque": calque})]).unwrap_err();
        assert!(faute(json!({"id": -2, "couleure": 1})).contains("couleure"));
        assert!(faute(json!({"id": -9, "texte": "x"})).contains("-9"));
    }

    #[test]
    fn une_scene_se_cree_d_un_coup_et_se_pose() {
        let demandes = [
            json!({"action": "creer_scene", "nom": "Intro", "calques": [{"forme": "fond", "duree": 60}, {"forme": "texte", "texte": "Salut", "taille": 0.3, "duree": 60}]}),
            json!({"action": "poser_scene", "id": -1, "debut": 30}),
            json!({"action": "poser_scene", "id": -1, "debut": 200}),
        ];
        let (_, apres) = resoudre(&film(), &demandes).unwrap();
        assert_eq!((apres.scenes.len(), apres.calques.len(), apres.bornes(apres.scenes[0].id)), (2, 4, (30, 60)));
        assert!(resoudre(&film(), &[json!({"action": "creer_scene", "calques": [{"forme": "rond", "chemin": "/etc"}]})]).unwrap_err().contains("chemin"));
    }

    #[test]
    fn un_element_un_filtre_et_une_transition_se_demandent_en_court() {
        let demandes = [
            json!({"action": "couper", "image": 150}),
            json!({"action": "changer_transition", "id": -1, "transition": "volet"}),
            json!({"action": "filtrer", "id": -1, "style": "chaud", "force": 0.6}),
            json!({"action": "ajouter_element", "debut": 30, "calque": {"forme": "fleche", "duree": 60, "x": 0.3, "entree": {"effet": "gauche", "duree": 12}}}),
            json!({"action": "deplacer", "id": -4, "debut": 45}),
        ];
        let (_, apres) = resoudre(&film(), &demandes).unwrap();
        let c = &apres.clips[1];
        assert_eq!((c.enchaine, c.transition, c.filtre.unwrap().force), (30, projet::Transition::Volet, 0.6));
        let e = apres.element(apres.scenes[0].id).unwrap();
        assert_eq!((e.forme, e.debut, e.duree, e.x.base), (Forme::Fleche, 45, 60, 0.3));
    }

    #[test]
    fn une_seule_action_fausse_refuse_tout() {
        let e = resoudre(&film(), &[json!({"action": "ajouter_scene", "debut": 0}), json!({"action": "supprimer", "id": 99})]).unwrap_err();
        assert!(e.starts_with("Action 2"), "{e}");
        let p = film();
        assert!(resoudre(&p, &[json!({"action": "volume", "id": p.clips[0].id, "volume": 1.0})]).unwrap_err().contains("rien"));
    }
}
