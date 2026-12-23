//! Le bac à sable : un script y travaille sur une description du film, et ne rend que des demandes.
//!
//! Il n'a aucun moyen de toucher au disque, au réseau ou à un programme : ces fonctions n'existent
//! pas dans ce langage. Restent les boucles sans fin et la mémoire, que ce fichier borne.

use crate::fichier::{Evenement, Plugin, lisible};
use rhai::packages::{ArithmeticPackage, BasicArrayPackage, BasicFnPackage, BasicIteratorPackage, BasicMapPackage, BasicMathPackage, BasicStringPackage, LogicPackage, MoreStringPackage, Package};
use rhai::{AST, Dynamic, Engine, EvalAltResult, ImmutableString, OptimizationLevel, Scope};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

/// Temps laissé à un script, sur un vieux PC comme sur un neuf.
const DUREE: Duration = Duration::from_secs(2);
const OPERATIONS: u64 = 5_000_000;
/// Dans une seule valeur, tout compris : un film de 500 titres tient dedans.
const ELEMENTS: usize = 20_000;
const TEXTE: usize = 100_000;
const VARIABLES: usize = 60;
/// Listes dans des listes, dans ce qu'un script rend.
const PROFONDEUR: usize = 12;
/// Un script imbriqué ne doit jamais dépasser la pile : ça, rien ne le rattrape.
const PILE: usize = 16 << 20;
/// Ce que Studio peut prendre de plus pendant qu'un script travaille.
const MEMOIRE: usize = 200 << 20;
const COMPOSANTS_MAX: usize = 30;

/// Ce que la personne a réglé dans le panneau d'un plugin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Valeur {
    Oui(bool),
    Nombre(f64),
    Texte(String),
}

pub type Valeurs = BTreeMap<String, Valeur>;

/// Un morceau de panneau. Studio le dessine avec ses propres composants.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "genre", rename_all = "snake_case", deny_unknown_fields)]
pub enum Composant {
    Titre { texte: String },
    Texte { texte: String },
    Bouton { id: String, nom: String, #[serde(default)] fort: bool },
    Curseur { id: String, nom: String, min: f64, max: f64, valeur: f64 },
    Choix { id: String, nom: String, options: Vec<String>, valeur: String },
    Champ { id: String, nom: String, #[serde(default)] valeur: String },
    Case { id: String, nom: String, #[serde(default)] valeur: bool },
}

impl Composant {
    /// Son réglage, s'il en a un.
    pub fn valeur(&self) -> Option<(&str, Valeur)> {
        Some(match self {
            Self::Curseur { id, valeur, .. } => (id, Valeur::Nombre(*valeur)),
            Self::Choix { id, valeur, .. } | Self::Champ { id, valeur, .. } => (id, Valeur::Texte(valeur.clone())),
            Self::Case { id, valeur, .. } => (id, Valeur::Oui(*valeur)),
            Self::Titre { .. } | Self::Texte { .. } | Self::Bouton { .. } => return None,
        })
    }

    fn verifier(&self) -> Result<(), String> {
        let cle = |id: &str, nom: &str| {
            lisible("L'identifiant d'un réglage", id, 40)?;
            lisible("Le nom d'un réglage", nom, 60)
        };
        match self {
            Self::Titre { texte } => lisible("Un titre", texte, 60),
            Self::Texte { texte } => lisible("Un texte", texte, 400),
            Self::Bouton { id, nom, .. } | Self::Case { id, nom, .. } => cle(id, nom),
            Self::Champ { id, nom, valeur } => {
                cle(id, nom)?;
                if valeur.chars().count() > 300 { Err("Un champ contient un texte trop long.".into()) } else { Ok(()) }
            }
            Self::Curseur { id, nom, min, max, valeur } => {
                cle(id, nom)?;
                let bons = [min, max, valeur].iter().all(|v| v.is_finite() && v.abs() <= 1e6);
                if bons && min < max && (min..=max).contains(&valeur) { Ok(()) } else { Err(format!("Le curseur « {nom} » a des bornes impossibles.")) }
            }
            Self::Choix { id, nom, options, valeur } => {
                cle(id, nom)?;
                options.iter().try_for_each(|o| lisible("Un choix", o, 60))?;
                if (2..=12).contains(&options.len()) && options.contains(valeur) { Ok(()) } else { Err(format!("Le choix « {nom} » doit avoir de 2 à 12 options, dont celle en place.")) }
            }
        }
    }
}

/// Ce qu'on demande à un script.
#[derive(Clone, Debug, PartialEq)]
pub enum Demande {
    /// Un bouton, du menu ou du panneau.
    Clic(String),
    Evenement(Evenement),
    /// Que montrer dans son panneau ?
    Panneau,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reponse {
    /// Une phrase pour la personne.
    pub dire: Option<String>,
    /// Des demandes au même format que celles de l'assistant : `ia::resoudre` les contrôle.
    pub actions: Vec<Value>,
    pub panneau: Vec<Composant>,
}

/// Le plugin n'a pas pu finir : il est coupé.
#[derive(Clone, Debug, PartialEq)]
pub enum Panne {
    /// Le film est trop gros pour un script : ce n'est pas la faute du plugin.
    Film,
    Lent,
    Gourmand,
    /// Le détail est pour qui a écrit le plugin.
    Script(String),
}

impl std::fmt::Display for Panne {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Film => "ce film est trop long",
            Self::Lent => "il était trop lent",
            Self::Gourmand => "il demandait trop de mémoire",
            Self::Script(_) => "il contient une erreur",
        })
    }
}

fn moteur(fin: Instant) -> Engine {
    let mut e = Engine::new_raw();
    // Tout sauf le paquet « lang_core » : sa fonction `sleep` endort sans qu'on puisse l'arrêter.
    ArithmeticPackage::new().register_into_engine(&mut e);
    BasicArrayPackage::new().register_into_engine(&mut e);
    BasicFnPackage::new().register_into_engine(&mut e);
    BasicIteratorPackage::new().register_into_engine(&mut e);
    BasicMapPackage::new().register_into_engine(&mut e);
    BasicMathPackage::new().register_into_engine(&mut e);
    BasicStringPackage::new().register_into_engine(&mut e);
    LogicPackage::new().register_into_engine(&mut e);
    MoreStringPackage::new().register_into_engine(&mut e);
    // Les originales écrivent tout le résultat avant qu'on vérifie sa taille : jusqu'à des gigaoctets.
    e.register_fn("replace", |t: &mut ImmutableString, a: &str, b: &str| remplacer(t, a, b));
    e.register_fn("replace", |t: &mut ImmutableString, a: &str, b: char| remplacer(t, a, b.encode_utf8(&mut [0; 4])));
    e.register_fn("replace", |t: &mut ImmutableString, a: char, b: &str| remplacer(t, a.encode_utf8(&mut [0; 4]), b));
    e.register_fn("replace", |t: &mut ImmutableString, a: char, b: char| remplacer(t, a.encode_utf8(&mut [0; 4]), b.encode_utf8(&mut [0; 4])));
    e.disable_symbol("eval");
    e.on_print(|_| {});
    e.on_debug(|_, _, _| {});
    e.set_optimization_level(OptimizationLevel::None);
    e.set_max_operations(OPERATIONS);
    e.set_max_call_levels(24);
    e.set_max_expr_depths(40, 40);
    e.set_max_variables(VARIABLES);
    e.set_max_functions(200);
    e.set_max_string_size(TEXTE);
    e.set_max_array_size(ELEMENTS);
    e.set_max_map_size(ELEMENTS);
    let depart = memoire();
    e.on_progress(move |n| {
        // Les limites de Rhai ne comptent pas tout, comme les noms dans un objet : on regarde aussi le total.
        if n % 256 == 0 && memoire() > depart + MEMOIRE {
            return Some(true.into());
        }
        (Instant::now() > fin).then_some(Dynamic::UNIT)
    });
    e
}

/// Mémoire prise par tout Studio, en octets. Zéro si le système ne la donne pas.
#[cfg(windows)]
fn memoire() -> usize {
    #[repr(C)]
    #[derive(Default)]
    struct Compteurs {
        taille: u32,
        fautes: u32,
        // Le septième est la mémoire réservée par ce programme.
        reste: [usize; 8],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn K32GetProcessMemoryInfo(processus: *mut std::ffi::c_void, compteurs: *mut Compteurs, taille: u32) -> i32;
    }
    let taille = size_of::<Compteurs>() as u32;
    let mut c = Compteurs { taille, ..Default::default() };
    // SAFETY: `c` a la forme de PROCESS_MEMORY_COUNTERS, et sa vraie taille est donnée.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, taille) };
    if ok == 0 { 0 } else { c.reste[6] }
}

#[cfg(not(windows))]
fn memoire() -> usize {
    let pages = std::fs::read_to_string("/proc/self/statm").ok().and_then(|t| t.split_whitespace().nth(1)?.parse::<usize>().ok());
    pages.unwrap_or(0) * 4096
}

fn remplacer(t: &mut ImmutableString, a: &str, b: &str) -> Result<(), Box<EvalAltResult>> {
    if a.is_empty() {
        return Ok(());
    }
    let fois = t.matches(a).count();
    if t.len() + fois * b.len() > TEXTE {
        return Err(EvalAltResult::ErrorDataTooLarge("texte".into(), rhai::Position::NONE).into());
    }
    *t = t.replace(a, b).into();
    Ok(())
}

fn panne(e: &EvalAltResult) -> Panne {
    use EvalAltResult::*;
    match e.unwrap_inner() {
        ErrorTerminated(gourmand, _) if gourmand.as_bool() == Ok(true) => Panne::Gourmand,
        ErrorTerminated(..) | ErrorTooManyOperations(..) => Panne::Lent,
        ErrorDataTooLarge(..) | ErrorTooManyVariables(..) | ErrorStackOverflow(..) => Panne::Gourmand,
        _ => Panne::Script(e.to_string()),
    }
}

/// Fait travailler `f` sur un fil à grande pile, et ne l'attend jamais longtemps.
fn a_part<T: Send + 'static>(f: impl FnOnce(Instant) -> Result<T, Panne> + Send + 'static) -> Result<T, Panne> {
    let (envoi, recu) = channel();
    let fil = std::thread::Builder::new().name("plugin".into()).stack_size(PILE).spawn(move || _ = envoi.send(f(Instant::now() + DUREE)));
    fil.map_err(|e| Panne::Script(e.to_string()))?;
    // Un script s'arrête tout seul après `DUREE`. Une opération native très longue, non : on n'attend plus ce fil.
    recu.recv_timeout(DUREE * 2).unwrap_or_else(|e| Err(if e == std::sync::mpsc::RecvTimeoutError::Timeout { Panne::Lent } else { Panne::Script("arrêt imprévu".into()) }))
}

fn compiler(e: &Engine, script: &str) -> Result<AST, Panne> {
    e.compile(script).map_err(|e| Panne::Script(e.to_string()))
}

/// Le script se lit-il ? Rien n'est exécuté.
pub(crate) fn relire(script: &str) -> Result<(), String> {
    let script = script.to_owned();
    a_part(move |fin| compiler(&moteur(fin), &script).map(drop)).map_err(|p| match p {
        Panne::Script(detail) => format!("Le script de ce plugin contient une erreur : {detail}"),
        p => format!("Le script de ce plugin ne peut pas être lu : {p}."),
    })
}

/// Fait travailler le script d'un plugin. Bloque jusqu'à 4 secondes : à appeler hors de l'interface.
pub fn executer(plugin: &Plugin, demande: &Demande, film: Value, valeurs: &Valeurs) -> Result<Reponse, Panne> {
    let (script, demande, valeurs) = (plugin.script.clone(), demande.clone(), valeurs.clone());
    a_part(move |fin| {
        let e = moteur(fin);
        let ast = compiler(&e, &script)?;
        let entree = |v: &dyn Fn() -> Result<Dynamic, Box<EvalAltResult>>| v().map_err(|e| panne(&e));
        let film = entree(&|| rhai::serde::to_dynamic(&film))?;
        e.ensure_data_size_within_limits(&film).map_err(|_| Panne::Film)?;
        let valeurs = entree(&|| rhai::serde::to_dynamic(&valeurs))?;
        let mut portee = Scope::new();
        let r: Result<Dynamic, _> = match &demande {
            Demande::Clic(id) => e.call_fn(&mut portee, &ast, "clic", (id.clone(), film, valeurs)),
            Demande::Evenement(ev) => {
                let nom = match ev {
                    Evenement::FilmOuvert => "film_ouvert",
                    Evenement::ImportFini => "import_fini",
                };
                e.call_fn(&mut portee, &ast, "evenement", (nom.to_owned(), film))
            }
            Demande::Panneau => e.call_fn(&mut portee, &ast, "panneau", (film, valeurs)),
        };
        let rendu = en_json(&r.map_err(|e| panne(&e))?, 0).map_err(Panne::Script)?;
        (if demande == Demande::Panneau { panneau(rendu) } else { reponse(rendu) }).map_err(Panne::Script)
    })
}

/// Seulement des nombres, des textes, des listes et des objets, et pas trop imbriqués.
fn en_json(d: &Dynamic, profondeur: usize) -> Result<Value, String> {
    if profondeur > PROFONDEUR {
        return Err("Le résultat est trop imbriqué.".into());
    }
    if d.is_unit() {
        return Ok(Value::Null);
    }
    if let Ok(b) = d.as_bool() {
        return Ok(b.into());
    }
    if let Ok(n) = d.as_int() {
        return Ok(n.into());
    }
    if let Ok(x) = d.as_float() {
        // Un calcul donne souvent 30.0 là où Studio attend 30.
        return Ok(if x.fract() == 0.0 && x.abs() < 1e15 { (x as i64).into() } else { x.into() });
    }
    if let Ok(c) = d.as_char() {
        return Ok(c.to_string().into());
    }
    if let Ok(t) = d.as_immutable_string_ref() {
        return Ok(t.as_str().into());
    }
    if let Ok(a) = d.as_array_ref() {
        return a.iter().map(|x| en_json(x, profondeur + 1)).collect();
    }
    if let Ok(m) = d.as_map_ref() {
        return m.iter().map(|(k, x)| Ok((k.to_string(), en_json(x, profondeur + 1)?))).collect::<Result<serde_json::Map<_, _>, String>>().map(Value::Object);
    }
    Err(format!("Un résultat de ce genre ne sert à rien : {}.", d.type_name()))
}

fn panneau(v: Value) -> Result<Reponse, String> {
    let Value::Array(liste) = v else { return Err("panneau() doit rendre une liste.".into()) };
    if liste.len() > COMPOSANTS_MAX {
        return Err(format!("Le panneau a trop de morceaux : {COMPOSANTS_MAX} au plus."));
    }
    let panneau = liste.into_iter().map(|c| {
        let c: Composant = serde_json::from_value(c.clone()).map_err(|e| format!("Morceau de panneau {c} : {e}"))?;
        c.verifier().map(|()| c)
    }).collect::<Result<_, _>>()?;
    Ok(Reponse { panneau, ..Default::default() })
}

/// `()`, une liste d'actions, ou `#{ dire: "…", actions: […] }`.
fn reponse(v: Value) -> Result<Reponse, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Rendu {
        #[serde(default)]
        dire: Option<String>,
        #[serde(default)]
        actions: Vec<Value>,
    }
    let r = match v {
        Value::Null => return Ok(Reponse::default()),
        Value::Array(actions) => Rendu { dire: None, actions },
        v => serde_json::from_value(v).map_err(|e| e.to_string())?,
    };
    if let Some(d) = &r.dire {
        lisible("La phrase à dire", d, 200)?;
    }
    Ok(Reponse { dire: r.dire, actions: r.actions, panneau: vec![] })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plugin(script: &str) -> Plugin {
        let mut p = Plugin::lire(crate::fichier::tests::simple().to_string().as_bytes()).unwrap();
        p.script = script.into();
        p
    }

    fn clic(corps: &str) -> Result<Reponse, Panne> {
        executer(&plugin(&format!("fn clic(id, film, valeurs) {{ {corps} }}")), &Demande::Clic("ok".into()), json!({ "duree": 90, "titres": [{ "id": 4, "texte": "Été" }] }), &Valeurs::new())
    }

    #[test]
    fn un_script_lit_le_film_et_demande_des_actions() {
        let r = clic("let a = []; for t in film.titres { a.push(#{ action: \"deplacer\", id: t.id, debut: film.duree / 2.0 }); } #{ dire: `${id} : ${film.titres[0].texte.to_upper()}`, actions: a }").unwrap();
        assert_eq!(r.dire.as_deref(), Some("ok : ÉTÉ"));
        assert_eq!(r.actions, [json!({ "action": "deplacer", "id": 4, "debut": 45 })]);
        assert_eq!(clic("()").unwrap(), Reponse::default());
        assert_eq!(clic("[]").unwrap(), Reponse::default());
        let t = clic("let t = \"a-b\"; t.replace(\"-\", \"+\"); t.replace('a', 'c'); #{ dire: t }").unwrap();
        assert_eq!(t.dire.as_deref(), Some("c+b"));
    }

    #[test]
    fn une_boucle_sans_fin_ou_trop_de_memoire_s_arrete() {
        let debut = Instant::now();
        assert_eq!(clic("loop {}"), Err(Panne::Lent));
        assert_eq!(clic("clic(id, film, valeurs)"), Err(Panne::Gourmand));
        assert_eq!(clic("let a = [1]; loop { a += a; }"), Err(Panne::Gourmand));
        assert_eq!(clic("let t = \"ab\"; loop { t += t; }"), Err(Panne::Gourmand));
        assert_eq!(clic("let a = []; a.pad(1_000_000_000, 0);"), Err(Panne::Gourmand));
        // Remplacer chaque lettre d'un long texte par un long texte : dix milliards d'octets.
        assert_eq!(clic("let t = \"\"; t.pad(90_000, 'a'); let b = t; t.replace(\"a\", b);"), Err(Panne::Gourmand));
        assert_eq!(clic("let t = \"\"; t.pad(90_000, 'a'); let b = t; t.replace('a', b);"), Err(Panne::Gourmand));
        // Des noms énormes dans un objet : Rhai ne les compte pas, le relevé de mémoire oui.
        assert_eq!(clic("let t = \"\"; t.pad(90_000, 'a'); let m = #{}; for i in 0..19_000 { m[t + i] = 1; }"), Err(Panne::Gourmand));
        // Des listes dans des listes, jusqu'à la limite : ni la pile, ni la conversion ne cèdent.
        assert!(matches!(clic("let a = []; for i in 0..19_000 { a = [a]; } a"), Err(Panne::Script(_) | Panne::Lent | Panne::Gourmand)));
        assert!(debut.elapsed() < Duration::from_secs(30), "{:?}", debut.elapsed());
    }

    #[test]
    fn aucune_porte_vers_le_pc() {
        for s in ["import \"std\" as s;", "eval(\"1\")", "sleep(60)", "sleep(60.0)", "timestamp()", "open(\"/etc/passwd\")", "read_file(\"a\")", "system(\"ls\")", "exit()", "env(\"PATH\")", "http(\"x\")"] {
            assert!(matches!(clic(s), Err(Panne::Script(_))), "{s} : {:?}", clic(s));
        }
        assert_eq!(clic("print(\"a\"); debug(\"b\");").unwrap(), Reponse::default(), "écrire ne sort nulle part");
        assert!(relire(&"(".repeat(60_000)).is_err());
        assert!(relire(&format!("let a = {}1;", "-".repeat(60_000))).is_err());
        assert!(matches!(executer(&plugin("fn autre() {}"), &Demande::Clic("a".into()), json!({}), &Valeurs::new()), Err(Panne::Script(_))));
    }

    #[test]
    fn un_panneau_n_a_que_des_composants_connus() {
        let voir = |corps: &str| executer(&plugin(&format!("fn panneau(film, valeurs) {{ {corps} }}")), &Demande::Panneau, json!({}), &Valeurs::from([("n".into(), Valeur::Nombre(3.0))]));
        let r = voir("[#{ genre: \"curseur\", id: \"n\", nom: \"Nombre\", min: 0, max: 10, valeur: valeurs.n ?? 5 }, #{ genre: \"bouton\", id: \"ok\", nom: \"Faire\" }]").unwrap();
        assert_eq!(r.panneau[0].valeur(), Some(("n", Valeur::Nombre(3.0))));
        assert_eq!(r.panneau.len(), 2);
        for faux in ["3", "[3]", "[#{ genre: \"html\", texte: \"a\" }]", "[#{ genre: \"titre\", texte: \"\" }]", "[#{ genre: \"curseur\", id: \"n\", nom: \"N\", min: 5, max: 1, valeur: 3 }]",
            "[#{ genre: \"choix\", id: \"n\", nom: \"N\", options: [\"a\"], valeur: \"a\" }]", "let a = []; for i in 0..31 { a.push(#{ genre: \"texte\", texte: \"a\" }); } a"] {
            assert!(matches!(voir(faux), Err(Panne::Script(_))), "{faux}");
        }
    }
}
