//! Les modèles qu'on peut choisir, avec une phrase simple pour chacun. Rien n'est inventé : ceux de Claude Code
//! sont les noms courts de sa documentation, ceux d'opencode viennent d'opencode, avec leur prix.

use crate::outils::{DELAI_COURT, Passage, opencode};
use crate::processus::{Arret, executer};
use crate::{Erreur, Outil, Trouve};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Modele {
    /// Ce que l'outil attend après `--model`.
    pub id: String,
    pub nom: String,
    pub phrase: &'static str,
}

/// <https://code.claude.com/docs/en/model-config>, « Model aliases ». Chacun suit la dernière version.
const CLAUDE: [(&str, &str, &str); 4] = [
    ("opus", "Opus", "Le plus soigné pour créer des scènes animées ou un plugin."),
    ("sonnet", "Sonnet", "Plus léger. Bien pour monter, couper et changer des textes."),
    ("haiku", "Haiku", "Le plus rapide. Pour les petites demandes simples."),
    ("fable", "Fable", "Pour les demandes très difficiles. Lent, et parfois payé en plus de l'abonnement."),
];

/// Demande à l'outil ce que ce compte peut utiliser. Aucune question ne part vers un modèle.
pub fn modeles(t: &Trouve, arret: &Arret) -> Result<Vec<Modele>, Erreur> {
    if t.outil == Outil::ClaudeCode {
        return Ok(CLAUDE.map(|(id, nom, phrase)| Modele { id: id.into(), nom: nom.into(), phrase }).into());
    }
    let passage = Passage::nouveau().map_err(|e| Erreur::Autre(format!("La liste des modèles ne peut pas être préparée ({e}).")))?;
    // Les mêmes réglages que pour une demande : la liste ne montre que ce qui marchera.
    let mut c = opencode(t, &passage, "").map_err(|e| Erreur::Autre(e.to_string()))?;
    c.arg("models").args(if t.majeure == 1 { &["--pure", "--verbose"][..] } else { &["--standalone"][..] });
    let mut lignes = String::new();
    let (reussi, _) = executer(c, "", DELAI_COURT * 2, arret, |l| {
        lignes.push_str(l);
        lignes.push('\n');
        Ok(())
    })?;
    let lus = lire(&lignes);
    if reussi && !lus.is_empty() { Ok(lus) } else { Err(Erreur::Autre("opencode n'a pas donné ses modèles.".into())) }
}

/// Une ligne « service/modèle », suivie de sa fiche en JSON dans la version 1.
fn lire(sortie: &str) -> Vec<Modele> {
    let mut v: Vec<(bool, String, Modele)> = vec![];
    let mut reste = sortie;
    while let Some((ligne, apres)) = reste.split_once('\n') {
        reste = apres;
        let id = ligne.trim();
        if !id.contains('/') || id.contains(|c: char| c.is_whitespace() || c == '"') {
            continue;
        }
        let mut fiche = Value::Null;
        if reste.starts_with('{') {
            let mut lue = serde_json::Deserializer::from_str(reste).into_iter::<Value>();
            if let Some(Ok(f)) = lue.next() {
                fiche = f;
                reste = &reste[lue.byte_offset()..];
            }
        }
        let peut = |cle: &str| fiche.pointer(&format!("/capabilities/{cle}")).and_then(Value::as_bool) != Some(false);
        // Images, voix, traduction : ils ne savent pas suivre une consigne.
        if !(peut("toolcall") && peut("input/text") && peut("output/text")) {
            continue;
        }
        let prix = fiche.pointer("/cost/output").and_then(Value::as_f64);
        let nom = fiche["name"].as_str().unwrap_or(id.split_once('/').map_or(id, |x| x.1)).to_owned();
        let date = fiche["release_date"].as_str().unwrap_or_default().to_owned();
        v.push((prix == Some(0.0), date, Modele { id: id.to_owned(), nom, phrase: phrase(prix) }));
    }
    // Les gratuits d'abord, puis les plus récents.
    v.sort_by(|a, b| (b.0, &b.1).cmp(&(a.0, &a.1)));
    v.into_iter().map(|x| x.2).collect()
}

/// `prix` : dollars pour un million de mots écrits, environ. C'est tout ce qu'opencode dit de comparable.
fn phrase(prix: Option<f64>) -> &'static str {
    match prix {
        None => "Son prix n'est pas donné. Regardez-le chez opencode.",
        Some(0.0) => "Gratuit, avec une limite. Bien pour essayer.",
        Some(p) if p < 3.0 => "Peu cher. Pour couper, déplacer, changer un texte.",
        Some(p) if p < 15.0 => "Prix moyen. Pour une scène animée ou un petit montage.",
        Some(p) if p <= 60.0 => "Plus cher. Pour un film animé entier ou un plugin.",
        Some(_) => "Très cher. Rarement utile pour un film.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_liste_d_opencode_se_lit_avec_ou_sans_fiches() {
        let fiche = |nom: &str, prix: f64, date: &str, outils: bool| {
            format!("{{\n\"name\": \"{nom}\",\n\"cost\": {{ \"output\": {prix} }},\n\"release_date\": \"{date}\",\n\"capabilities\": {{ \"toolcall\": {outils}, \"output\": {{ \"text\": true }} }}\n}}\n")
        };
        let v1 = format!("une ligne de bruit\nopencode/cher\n{}opencode/libre\n{}nvidia/qwen/image\n{}opencode/neuf\n{}", fiche("Cher", 200.0, "2026-01-01", true), fiche("Libre", 0.0, "2025-01-01", true), fiche("Image", 0.0, "2026-01-01", false), fiche("Neuf", 2.0, "2026-12-01", true));
        let lus = lire(&v1);
        assert_eq!(lus.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["opencode/libre", "opencode/neuf", "opencode/cher"]);
        assert!(lus[0].nom == "Libre" && lus[0].phrase.starts_with("Gratuit") && lus[2].phrase.starts_with("Très cher"));
        let v2 = lire("nvidia/z-ai/glm-5.3-flash\nopencode/big-pickle\n");
        assert_eq!((v2.len(), v2[0].nom.as_str()), (2, "z-ai/glm-5.3-flash"));
        assert!(lire("Erreur : rien\n").is_empty());
    }
}
