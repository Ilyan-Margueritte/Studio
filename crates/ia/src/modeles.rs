//! Les modèles qu'on peut choisir, avec une phrase simple pour chacun. Rien n'est inventé : ceux de Claude Code
//! sont les noms courts de sa documentation, ceux d'opencode viennent d'opencode : les gratuits seulement.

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

const GRATUIT: &str = "Gratuit, avec une limite d'utilisation.";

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
    if !reussi {
        return Err(Erreur::Autre("opencode n'a pas donné ses modèles.".into()));
    }
    if lus.is_empty() { Err(Erreur::Autre("opencode ne propose aucun modèle gratuit sur ce PC.".into())) } else { Ok(lus) }
}

/// Le choix gardé s'il est dans la liste, sinon le premier : jamais celui d'opencode, qui peut être payant.
pub fn modele_gratuit(liste: &[Modele], choisi: &str) -> String {
    let garde = liste.iter().find(|m| m.id == choisi);
    garde.or(liste.first()).map_or_else(String::new, |m| m.id.clone())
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
        // Sans fiche (version 2), seuls les noms qu'opencode réserve à ses modèles gratuits comptent.
        let prix = |sens: &str| fiche.pointer(&format!("/cost/{sens}")).and_then(Value::as_f64);
        let gratuit = if fiche.is_null() {
            id == "opencode/big-pickle" || id.starts_with("opencode/") && id.ends_with("-free") && !id.starts_with("opencode/jev-")
        } else {
            prix("input") == Some(0.0) && prix("output") == Some(0.0)
        };
        if !gratuit {
            continue;
        }
        let nom = fiche["name"].as_str().unwrap_or(id.split_once('/').map_or(id, |x| x.1)).to_owned();
        let date = fiche["release_date"].as_str().unwrap_or_default().to_owned();
        v.push((id.starts_with("opencode/"), date, Modele { id: id.to_owned(), nom, phrase: GRATUIT }));
    }
    // Ceux d'opencode d'abord (aucune clé à avoir), puis les plus récents.
    v.sort_by(|a, b| (b.0, &b.1).cmp(&(a.0, &a.1)));
    v.into_iter().map(|x| x.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_liste_d_opencode_se_lit_avec_ou_sans_fiches() {
        let fiche = |nom: &str, prix: f64, date: &str, outils: bool| {
            format!("{{\n\"name\": \"{nom}\",\n\"cost\": {{ \"input\": {prix}, \"output\": {prix} }},\n\"release_date\": \"{date}\",\n\"capabilities\": {{ \"toolcall\": {outils}, \"output\": {{ \"text\": true }} }}\n}}\n")
        };
        let v1 = format!("une ligne de bruit\nopencode/cher\n{}opencode/libre\n{}nvidia/qwen/image\n{}nvidia/neuf\n{}", fiche("Cher", 2.0, "2026-01-01", true), fiche("Libre", 0.0, "2025-01-01", true), fiche("Image", 0.0, "2026-01-01", false), fiche("Neuf", 0.0, "2026-12-01", true));
        let lus = lire(&v1);
        assert_eq!(lus.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["opencode/libre", "nvidia/neuf"]);
        assert_eq!((modele_gratuit(&lus, "nvidia/neuf"), modele_gratuit(&lus, "opencode/cher")), ("nvidia/neuf".into(), "opencode/libre".into()));
        let v2 = lire("anthropic/opus\nopencode/gpt-5.4-nano\nopencode/big-pickle\nopencode/hy4-flash-free\nopencode/jev-1.13-free\n");
        assert_eq!(v2.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["opencode/big-pickle", "opencode/hy4-flash-free"]);
        assert!(lire("Erreur : rien\n").is_empty());
    }
}
