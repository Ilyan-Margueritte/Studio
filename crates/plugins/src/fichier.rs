//! Le fichier d'un plugin : un seul fichier JSON, contenus et script compris.
//!
//! Pas d'archive : ni chemin, ni lien, ni fichier qui gonfle en s'ouvrant. Tout ce qui est lu ici
//! vient d'un inconnu ; ce qui n'est pas prévu est refusé.

use projet::ScenePrete;
use serde::{Deserialize, Deserializer};

pub const EXTENSION: &str = "studioplugin";
pub const OCTETS_MAX: u64 = 1_000_000;
const SCRIPT_MAX: usize = 64_000;
/// Version de ce que Studio offre aux plugins.
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ou {
    Montage,
    Motion,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bouton {
    pub id: String,
    pub nom: String,
    pub ou: Vec<Ou>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evenement {
    FilmOuvert,
    ImportFini,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub nom: String,
    pub couleurs: Vec<[u8; 3]>,
}

/// Les couleurs de l'interface. Toutes sont là : on peut vérifier qu'elle reste lisible.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemePlugin {
    pub nom: String,
    pub sombre: bool,
    pub fond: [u8; 3],
    pub panneau: [u8; 3],
    pub champ: [u8; 3],
    pub bouton: [u8; 3],
    pub piste: [u8; 3],
    pub ligne: [u8; 3],
    pub encre: [u8; 3],
    pub attenue: [u8; 3],
    pub choix: [u8; 3],
    pub sur_choix: [u8; 3],
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plugin {
    /// Version du format, 1 aujourd'hui.
    pub studio: u32,
    pub id: String,
    pub nom: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub auteur: String,
    pub description: String,
    #[serde(default)]
    pub scenes: Vec<ScenePrete>,
    #[serde(default)]
    pub palettes: Vec<Palette>,
    #[serde(default)]
    pub theme: Option<ThemePlugin>,
    #[serde(default)]
    pub boutons: Vec<Bouton>,
    /// Le script décrit aussi un panneau.
    #[serde(default)]
    pub panneau: bool,
    #[serde(default)]
    pub evenements: Vec<Evenement>,
    /// Un texte, ou une liste de lignes.
    #[serde(default, deserialize_with = "lire_script")]
    pub script: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Script {
    Texte(String),
    Lignes(Vec<String>),
}

fn lire_script<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Script::deserialize(d)? {
        Script::Texte(t) => t,
        Script::Lignes(l) => l.join("\n"),
    })
}

/// Un texte montré à la personne : court, visible, sans rien qui change le sens de lecture.
pub(crate) fn lisible(quoi: &str, t: &str, max: usize) -> Result<(), String> {
    // Ces signes invisibles peuvent faire lire un autre texte que le vrai.
    let piege = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    if t.trim().is_empty() || t.chars().count() > max {
        return Err(format!("{quoi} doit faire de 1 à {max} caractères."));
    }
    if t.contains(piege) {
        return Err(format!("{quoi} contient des signes invisibles."));
    }
    Ok(())
}

/// Un nom simple, qui sert aussi de nom de fichier sur tous les systèmes.
pub(crate) fn identifiant(id: &str) -> bool {
    let reserves = ["con", "prn", "aux", "nul"];
    let port = |p: &str| id.strip_prefix(p).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    (2..=40).contains(&id.len())
        && id.bytes().all(|o| o.is_ascii_lowercase() || o.is_ascii_digit() || o == b'-')
        && !id.starts_with('-') && !id.ends_with('-')
        && !reserves.contains(&id) && !port("com") && !port("lpt")
}

/// Écart de clarté entre deux couleurs, de 1 à 21, comme le mesurent les règles d'accessibilité.
fn contraste(a: [u8; 3], b: [u8; 3]) -> f64 {
    let clarte = |c: [u8; 3]| {
        let [r, v, b] = c.map(|x| {
            let x = f64::from(x) / 255.0;
            if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * v + 0.0722 * b + 0.05
    };
    let (a, b) = (clarte(a), clarte(b));
    a.max(b) / a.min(b)
}

impl ThemePlugin {
    fn verifier(&self) -> Result<(), String> {
        lisible("Le nom du thème", &self.nom, 40)?;
        let encre = [self.panneau, self.champ, self.bouton, self.piste].map(|f| (self.encre, f, 4.5));
        let autres = [(self.sur_choix, self.choix, 4.5), (self.attenue, self.panneau, 3.0), (self.choix, self.panneau, 1.5)];
        if encre.into_iter().chain(autres).any(|(a, b, mini)| contraste(a, b) < mini) {
            return Err("Les couleurs de ce thème sont trop proches : on ne pourrait plus lire Studio.".into());
        }
        Ok(())
    }
}

impl Plugin {
    /// Lit et contrôle tout le fichier. Le script n'est pas exécuté, seulement relu.
    pub fn lire(octets: &[u8]) -> Result<Self, String> {
        if octets.len() as u64 > OCTETS_MAX {
            return Err("Ce fichier est trop gros pour un plugin.".into());
        }
        if octets.starts_with(b"PK") {
            return Err("Ce fichier est une archive zip. Un plugin de Studio est un seul fichier « .studioplugin ».".into());
        }
        let texte = std::str::from_utf8(octets).map_err(|_| "Ce fichier n'est pas un plugin de Studio.")?;
        let p: Self = serde_json::from_str(texte.trim_start_matches('\u{feff}')).map_err(|e| format!("Ce fichier n'est pas un plugin de Studio, ou il est abîmé ({e})."))?;
        p.verifier()?;
        Ok(p)
    }

    fn verifier(&self) -> Result<(), String> {
        if self.studio != VERSION {
            return Err("Ce plugin demande une version plus récente de Studio.".into());
        }
        if !identifiant(&self.id) {
            return Err("L'identifiant du plugin doit s'écrire avec des petites lettres, des chiffres et des tirets.".into());
        }
        lisible("Le nom du plugin", &self.nom, 40)?;
        lisible("La description du plugin", &self.description, 300)?;
        for (quoi, t) in [("La version du plugin", &self.version), ("L'auteur du plugin", &self.auteur)] {
            if !t.is_empty() {
                lisible(quoi, t, 60)?;
            }
        }
        for (nombre, max, quoi) in [(self.scenes.len(), 40, "scènes"), (self.palettes.len(), 10, "palettes"), (self.boutons.len(), 12, "boutons")] {
            if nombre > max {
                return Err(format!("Ce plugin a trop de {quoi} : {max} au plus."));
            }
        }
        for s in &self.scenes {
            lisible("Le nom d'une scène", &s.nom, 60)?;
            for format in [projet::Format::Paysage, projet::Format::Portrait] {
                // Le même chemin que pour une vraie pose : rien d'illisible n'entrera dans un film.
                let mut p = projet::Projet::nouveau(format);
                let r = p.appliquer(s.creer(format)).map_err(|e| e.to_string()).and_then(|_| projet::Projet::lire(&p.ecrire()));
                r.map_err(|e| format!("La scène « {} » ne marche pas : {e}", s.nom))?;
            }
        }
        for p in &self.palettes {
            lisible("Le nom d'une palette", &p.nom, 40)?;
            if !(1..=12).contains(&p.couleurs.len()) {
                return Err("Une palette a de 1 à 12 couleurs.".into());
            }
        }
        if let Some(t) = &self.theme {
            t.verifier()?;
        }
        for (i, b) in self.boutons.iter().enumerate() {
            lisible("Le nom d'un bouton", &b.nom, 40)?;
            if !identifiant(&b.id) || self.boutons[..i].iter().any(|x| x.id == b.id) {
                return Err(format!("Le bouton « {} » n'a pas un identifiant correct.", b.nom));
            }
        }
        if self.script.len() > SCRIPT_MAX {
            return Err("Le script de ce plugin est trop long.".into());
        }
        if self.agit() && self.script.trim().is_empty() {
            return Err("Ce plugin annonce des boutons ou un panneau, mais il n'a pas de script.".into());
        }
        if !self.script.is_empty() {
            crate::bac::relire(&self.script)?;
        }
        Ok(())
    }

    /// Son script peut travailler.
    pub fn agit(&self) -> bool {
        self.panneau || !self.boutons.is_empty() || !self.evenements.is_empty()
    }

    /// Ce que ce plugin peut faire, en français, pour décider avant de l'accepter.
    pub fn peut(&self) -> Vec<String> {
        let mut v = vec![];
        let plusieurs = |n: usize, un: &str, des: &str| if n == 1 { un.to_owned() } else { format!("{n} {des}") };
        if !self.scenes.is_empty() {
            v.push(format!("Ajoute {} toutes prêtes.", plusieurs(self.scenes.len(), "une scène", "scènes")).replace("une scène toutes prêtes", "une scène toute prête"));
        }
        if !self.palettes.is_empty() {
            v.push(format!("Ajoute {} de couleurs.", plusieurs(self.palettes.len(), "une palette", "palettes")));
        }
        if self.theme.is_some() {
            v.push("Propose d'autres couleurs pour Studio.".into());
        }
        if !self.boutons.is_empty() || self.panneau {
            v.push("Lit le film ouvert et le modifie quand vous cliquez sur ses boutons.".into());
        }
        if self.evenements.contains(&Evenement::FilmOuvert) {
            v.push("Peut modifier un film tout seul quand vous l'ouvrez.".into());
        }
        if self.evenements.contains(&Evenement::ImportFini) {
            v.push("Peut modifier le film tout seul après un import.".into());
        }
        v
    }

    /// Ce qu'aucun plugin ne peut faire.
    pub const JAMAIS: &'static str = "Il ne peut ni lire vos fichiers, ni connaître leurs noms, ni aller sur Internet, ni lancer un programme. « Annuler » défait tout ce qu'il change.";
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{Value, json};

    pub fn simple() -> Value {
        json!({ "studio": 1, "id": "essai", "nom": "Essai", "description": "Pour voir." })
    }

    fn avec(cle: &str, v: Value) -> Result<Plugin, String> {
        let mut p = simple();
        p[cle] = v;
        Plugin::lire(p.to_string().as_bytes())
    }

    #[test]
    fn un_fichier_hostile_est_refuse_sans_planter() {
        assert!(Plugin::lire(simple().to_string().as_bytes()).is_ok());
        for octets in [&b""[..], b"PK\x03\x04 un zip", b"\xff\xfe\x00", b"[]", b"null", b"{", b"{\"studio\":1}"] {
            assert!(Plugin::lire(octets).is_err());
        }
        // Très imbriqué, énorme : refusé avant de tout lire.
        assert!(Plugin::lire("[".repeat(500_000).as_bytes()).is_err());
        assert!(Plugin::lire(format!("{{\"scenes\":{}", "[".repeat(200_000)).as_bytes()).is_err());
        assert!(Plugin::lire(&vec![b' '; OCTETS_MAX as usize + 1]).unwrap_err().contains("trop gros"));
        assert!(avec("inconnu", json!(1)).is_err(), "une clé inconnue n'est pas ignorée en silence");
        assert!(avec("studio", json!(2)).unwrap_err().contains("plus récente"));
    }

    #[test]
    fn un_nom_piege_ne_passe_pas() {
        for id in ["../../film", "..", ".", "a/b", "a\\b", "C:", "Essai", "é", "con", "nul", "com1", "lpt9", "", "a", "-a", "a.b", &"a".repeat(41)] {
            assert!(avec("id", json!(id)).is_err(), "{id}");
        }
        assert!(avec("id", json!("com10")).is_ok() && avec("id", json!("sous-titres-2")).is_ok());
        for nom in ["", "  ", "a\nb", "\u{202e}gpj.exe", "a\u{200b}b", &"a".repeat(41)] {
            assert!(avec("nom", json!(nom)).is_err(), "{nom:?}");
        }
    }

    #[test]
    fn les_contenus_sont_controles() {
        let scene = |calque: Value| avec("scenes", json!([{ "nom": "S", "calques": [calque] }]));
        assert!(scene(json!({ "forme": "rond", "taille": 0.5 })).is_ok());
        for c in [json!({ "forme": "image" }), json!({ "forme": "rond", "media": 3 }), json!({ "forme": "rond", "taille": 1e300 }), json!({ "forme": "rond", "duree": 0 }), json!({ "forme": "rond", "debut": u32::MAX }), json!({ "chemin": "/etc/passwd" }), json!(3)] {
            assert!(scene(c.clone()).is_err(), "{c}");
        }
        assert!(avec("scenes", json!([{ "nom": "S", "calques": vec![json!({ "forme": "rond" }); 61] }])).is_err());
        assert!(avec("palettes", json!([{ "nom": "P", "couleurs": [] }])).is_err());
        assert!(avec("palettes", json!([{ "nom": "P", "couleurs": [[0, 0, 300]] }])).is_err());
        assert!(avec("boutons", json!([{ "id": "ok", "nom": "Ok", "ou": ["montage"] }])).unwrap_err().contains("script"));
        assert!(avec("script", json!("fn a( {")).is_err(), "un script illisible se voit à l'installation");
        assert_eq!(avec("script", json!(["fn a() {", "1 }"])).unwrap().script, "fn a() {\n1 }");
    }

    #[test]
    fn un_theme_illisible_est_refuse() {
        let mut t = json!({ "nom": "Nuit", "sombre": true, "fond": [5, 8, 20], "panneau": [14, 20, 40], "champ": [24, 32, 58], "bouton": [34, 44, 74], "piste": [20, 28, 50], "ligne": [50, 62, 98],
            "encre": [238, 242, 255], "attenue": [160, 172, 205], "choix": [122, 226, 207], "sur_choix": [10, 20, 30] });
        assert!(avec("theme", t.clone()).is_ok());
        t["encre"] = json!([40, 50, 80]);
        assert!(avec("theme", t).unwrap_err().contains("lire Studio"));
    }

    #[test]
    fn ce_qu_il_peut_faire_est_dit() {
        assert!(Plugin::lire(simple().to_string().as_bytes()).unwrap().peut().is_empty());
        let p = avec("scenes", json!([{ "nom": "S", "calques": [{ "forme": "rond" }] }])).unwrap();
        assert_eq!(p.peut(), ["Ajoute une scène toute prête."]);
        let mut p = p;
        p.evenements = vec![Evenement::FilmOuvert];
        assert!(p.peut()[1].contains("tout seul"));
    }
}
