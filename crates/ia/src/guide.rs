//! Les consignes de l'assistant : son identité, puis les modes d'emploi partagés avec `studio-cli`.

const GUIDE: &str = include_str!("guide.md");
const MONTER: &str = include_str!("../../../agent/monter-un-film/SKILL.md");
const ANIMER: &str = include_str!("../../../agent/animer-un-film/SKILL.md");

const PLUGIN: &str = include_str!("../../../agent/creer-un-plugin/SKILL.md");
const EXEMPLES: [&str; 2] = [include_str!("../../plugins/exemples/generique.studioplugin"), include_str!("../../plugins/exemples/trajets.studioplugin")];
/// Des scènes toutes prêtes, montrées à l'assistant comme modèles de composition et de rythme.
const MODELES: [&str; 4] = ["Affiche", "Citation", "Liste", "Chapitre"];

/// Une ligne qui en contient un parle de la ligne de commande : l'assistant n'en a pas.
const LIGNE_DE_COMMANDE: [&str; 7] = ["studio-cli", "crates/", "`voir`", "`lire`", "`ecouter`", "ommande", "PowerShell"];

pub fn consignes() -> String {
    let mut c = GUIDE.to_owned();
    c.push_str("\n# Monter\n");
    for titre in ["## 2.", "## 3."] {
        c.push_str(&partie(MONTER, titre));
    }
    c.push_str("\n# Animer\n");
    for titre in ["## 1.", "## 2.", "## 3."] {
        c.push_str(&partie(ANIMER, titre));
    }
    c.push_str("\n# Des scènes complètes, pour une image large\nInspire-toi de leur composition et de leur rythme, puis change les textes, les couleurs et les formes selon la demande.\n");
    for s in scenes_modeles() {
        c.push_str(&format!("{s}\n"));
    }
    c.push_str("\n# Créer un plugin\nRéponds {\"message\":\"…\",\"plugin\":{…}} : `plugin` est le fichier entier. Studio l'essaie, te renvoie l'erreur s'il y en a une, puis demande son accord à la personne. Ne dis jamais qu'il est installé.\n");
    for titre in ["## Comprendre la demande", "## Le fichier", "## Le script", "## Un effet", "## Ce qui coupe"] {
        c.push_str(&partie(PLUGIN, titre));
    }
    c.push_str("\n## Deux plugins entiers\n");
    for e in EXEMPLES {
        c.push_str(e);
    }
    c
}

/// Le film animé montré en exemple à l'assistant. Studio s'en sert aussi pour ses captures.
pub fn film_d_exemple() -> crate::Reponse {
    let l = GUIDE.lines().find(|l| l.starts_with("{\"message\":\"Voici")).expect("vérifié par un essai");
    crate::Reponse::lire(l).expect("vérifié par un essai")
}

fn scenes_modeles() -> Vec<serde_json::Value> {
    let toutes: Vec<serde_json::Value> = serde_json::from_str(include_str!("../../projet/src/pretes.json")).expect("vérifié par un essai");
    toutes.into_iter().filter(|s| MODELES.iter().any(|m| s["nom"] == *m)).map(|mut s| {
        s["action"] = "creer_scene".into();
        s["debut"] = 0.into();
        s
    }).collect()
}

/// Une partie d'un mode d'emploi. Des lignes `studio-cli faire`, on garde les actions.
fn partie(texte: &str, titre: &str) -> String {
    let lignes = texte.lines().skip_while(|l| !l.starts_with(titre)).enumerate().take_while(|(i, l)| *i == 0 || !l.starts_with("## "));
    let mut p = String::new();
    for (_, l) in lignes {
        if l.starts_with("studio-cli faire") {
            for action in l.split('\'').filter(|a| a.starts_with('{')) {
                p.push_str(action);
                p.push('\n');
            }
        } else if !l.starts_with("```") && !LIGNE_DE_COMMANDE.iter().any(|m| l.contains(m)) {
            p.push_str(l);
            p.push('\n');
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::PERMISES;

    #[test]
    fn les_consignes_parlent_de_toutes_les_actions_et_de_tous_les_effets() {
        let c = consignes();
        assert!(!c.contains("studio-cli") && !c.contains('@'), "l'assistant n'a pas de ligne de commande");
        assert!(!c.contains("_media\""), "l'assistant ne touche pas aux fichiers");
        for a in PERMISES {
            assert!(c.contains(&format!("\"action\":\"{a}\"")), "{a} n'est pas expliquée");
        }
        for e in projet::Effet::PASSAGES.iter().chain(&projet::Effet::SANS_FIN) {
            let nom = serde_json::to_value(e).unwrap();
            assert!(c.contains(&format!("`{}`", nom.as_str().unwrap())), "{nom} n'est pas expliqué");
        }
        assert!(c.contains("Règles de mouvement") && c.contains("Une idée par scène"), "une partie a changé de titre");
        assert!(c.contains("anniversaire") && c.contains("fn clic(") && c.contains("Ce qui coupe un plugin"), "les plugins ne sont plus expliqués");
    }

    #[test]
    fn les_exemples_du_guide_sont_de_vraies_actions() {
        for l in GUIDE.lines().filter(|l| l.starts_with("{\"action\"")) {
            let json = l.split(" — ").next().unwrap();
            let v: serde_json::Value = serde_json::from_str(json).unwrap_or_else(|e| panic!("{json} : {e}"));
            assert!(PERMISES.contains(&v["action"].as_str().unwrap()), "{json}");
        }
        let exemple = GUIDE.lines().find(|l| l.starts_with("{\"message\":\"Je")).unwrap();
        let r = crate::Reponse::lire(exemple).unwrap();
        let p = projet::Projet::nouveau(projet::Format::Paysage);
        let (_, apres) = crate::resoudre(&p, &r.actions).unwrap();
        assert_eq!((apres.scenes.len(), apres.calques.len(), apres.duree()), (1, 2, 90));
        let (_, apres) = crate::resoudre(&p, &film_d_exemple().actions).unwrap();
        assert_eq!((apres.scenes.len(), apres.duree()), (3, 270));
        assert_eq!(scenes_modeles().len(), MODELES.len());
        for s in scenes_modeles() {
            crate::resoudre(&p, &[s]).unwrap();
        }
    }
}
