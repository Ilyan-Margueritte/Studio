//! Les deux assistants que Studio sait utiliser : où ils sont, comment les verrouiller, comment lire leur réponse.

use crate::processus::{Arret, executer, executer_en_ecoutant};
use crate::Erreur;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// Réponse complète, lectures de la demande et réflexion comprises.
pub(crate) const DELAI: Duration = Duration::from_secs(300);
const MAISON: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
pub(crate) const DELAI_COURT: Duration = Duration::from_secs(30);
/// Nom de l'agent dans opencode. Peu probable ailleurs : un agent du même nom s'ajouterait au nôtre.
pub(crate) const AGENT: &str = "studio-film";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outil {
    ClaudeCode,
    OpenCode,
}

impl Outil {
    pub const TOUS: [Self; 2] = [Self::ClaudeCode, Self::OpenCode];

    pub fn nom(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::OpenCode => "opencode",
        }
    }

    /// Pour les réglages enregistrés.
    pub fn cle(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::OpenCode => "opencode",
        }
    }

    pub fn site(self) -> &'static str {
        match self {
            Self::ClaudeCode => "https://code.claude.com/docs/en/setup",
            Self::OpenCode => "https://opencode.ai/docs/",
        }
    }

    /// Le vrai programme dans un dossier, jamais un script `.cmd` : il passerait par l'interpréteur de Windows.
    fn dans(self, d: &Path) -> Option<PathBuf> {
        let (simple, npm): (_, &[&str]) = match self {
            Self::ClaudeCode => ("claude", &["@anthropic-ai/claude-code/bin/claude.exe"]),
            Self::OpenCode => ("opencode", &["@opencode/cli/bin/opencode.exe", "opencode-ai/bin/opencode.exe"]),
        };
        let direct = d.join(format!("{simple}{}", std::env::consts::EXE_SUFFIX));
        let par_npm = npm.iter().map(|n| d.join("node_modules").join(n)).filter(|_| cfg!(windows));
        std::iter::once(direct).chain(par_npm).find(|f| f.is_file())
    }
}

/// Un assistant présent et reconnu.
#[derive(Clone, Debug, PartialEq)]
pub struct Trouve {
    pub outil: Outil,
    pub programme: PathBuf,
    pub majeure: u32,
    /// `None` : l'outil ne le dit pas sans qu'on lui parle.
    pub connecte: Option<bool>,
}

/// `PATH`, puis les dossiers d'installation habituels : `PATH` ne change qu'au prochain démarrage.
fn dossiers() -> Vec<PathBuf> {
    let env = |nom: &str| std::env::var_os(nom).map(PathBuf::from);
    let mut d: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(maison) = env(MAISON) {
        d.extend([".local/bin", ".opencode/bin", ".npm-global/bin", ".bun/bin"].map(|x| maison.join(x)));
    }
    if cfg!(windows) {
        d.extend(env("APPDATA").map(|a| a.join("npm")));
        d.extend(env("LOCALAPPDATA").map(|a| a.join("Microsoft").join("WinGet").join("Links")));
    } else {
        d.extend(["/usr/local/bin", "/usr/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    }
    // Un dossier relatif viserait n'importe quoi.
    d.retain(|x| x.is_absolute());
    d
}

pub fn chercher(arret: &Arret) -> Vec<Trouve> {
    // La personne vient peut-être de se connecter ou de mettre à jour : un serveur neuf le verra.
    crate::serveur::arreter_tous();
    chercher_dans(&dossiers(), arret)
}

pub fn chercher_dans(dossiers: &[PathBuf], arret: &Arret) -> Vec<Trouve> {
    Outil::TOUS.into_iter().filter_map(|o| dossiers.iter().filter_map(|d| o.dans(d)).find_map(|f| reconnaitre(o, f, arret))).collect()
}

fn reconnaitre(outil: Outil, programme: PathBuf, arret: &Arret) -> Option<Trouve> {
    let mut version = String::new();
    let mut c = Command::new(&programme);
    c.arg("--version");
    executer(c, "", DELAI_COURT, arret, |l| {
        version.push_str(l);
        Ok(())
    }).ok().filter(|(reussi, _)| *reussi)?;
    if outil == Outil::ClaudeCode && !version.contains("(Claude Code)") {
        return None;
    }
    let chiffres = version.trim_start_matches(|c: char| !c.is_ascii_digit());
    let majeure = chiffres.split('.').next()?.parse().ok()?;
    let connue = match outil {
        Outil::ClaudeCode => 2..=2,
        Outil::OpenCode => 1..=2,
    };
    // shortcut: une version majeure inconnue peut changer ses verrous ; à relire puis à ajouter ici.
    if !connue.contains(&majeure) {
        return None;
    }
    let connecte = (outil == Outil::ClaudeCode).then(|| {
        let mut c = Command::new(&programme);
        c.args(["auth", "status"]);
        // Seule la réussite compte : le texte parle du compte de la personne.
        executer(c, "", DELAI_COURT, arret, |_| Ok(())).is_ok_and(|(reussi, _)| reussi)
    });
    Some(Trouve { outil, programme, majeure, connecte })
}

/// Un dossier à nous, effacé à la fin. L'assistant travaille dans `vide`, qui l'est vraiment.
pub(crate) struct Passage(PathBuf);

impl Passage {
    pub(crate) fn nouveau() -> std::io::Result<Self> {
        static NUMERO: AtomicU32 = AtomicU32::new(0);
        let nom = format!("studio-ia-{}-{}", std::process::id(), NUMERO.fetch_add(1, Ordering::Relaxed));
        let d = std::env::temp_dir().join(nom);
        let mut faire = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut faire, 0o700);
        faire.create(&d)?;
        let p = Self(d);
        for sous in ["vide", "maison"] {
            std::fs::create_dir(p.0.join(sous))?;
        }
        Ok(p)
    }

    fn ecrire(&self, nom: &str, texte: &str) -> std::io::Result<PathBuf> {
        let f = self.0.join(nom);
        std::fs::create_dir_all(f.parent().expect("dans notre dossier"))?;
        std::fs::write(&f, texte)?;
        Ok(f)
    }
}

impl Drop for Passage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Envoie `demande` avec `consignes` pour identité, et rend le texte de la réponse.
pub fn envoyer(t: &Trouve, modele: &str, consignes: &str, demande: &str, arret: &Arret) -> Result<String, Erreur> {
    // La version 1 passe par son serveur. La version 2, dont l'API diffère, garde sa commande.
    if t.outil == Outil::OpenCode && t.majeure == 1 {
        return crate::serveur::demander(t, modele, demande, arret);
    }
    let disque = |e: std::io::Error| Erreur::Autre(format!("La demande ne peut pas être préparée ({e})."));
    let passage = Passage::nouveau().map_err(disque)?;
    let mut c = match t.outil {
        Outil::ClaudeCode => claude(&t.programme, &passage, consignes),
        Outil::OpenCode => opencode_run(t, &passage, consignes),
    }.map_err(disque)?;
    c.current_dir(passage.0.join("vide")).env("PWD", passage.0.join("vide"));
    if !modele.is_empty() {
        c.args(["--model", modele]);
    }
    let mut lu = Lecture::default();
    let mut essais = 0;
    let (reussi, erreurs) = executer_en_ecoutant(c, demande, DELAI, arret, |l| match serde_json::from_str::<Value>(l) {
        Ok(v) if t.outil == Outil::ClaudeCode => lu.claude(&v),
        Ok(v) => lu.opencode(&v),
        Err(_) => Ok(()),
    }, move |l| attente_sans_fin(l, &mut essais))?;
    // Agent introuvable : opencode prend alors le sien, qui a des outils.
    if t.outil == Outil::OpenCode && erreurs.contains("alling back to default agent") {
        return Err(Erreur::PasVerrouille);
    }
    match lu.texte {
        Some(texte) if reussi && (lu.sans_outil || t.outil == Outil::OpenCode) => Ok(texte),
        Some(_) if reussi => Err(Erreur::PasVerrouille),
        _ if erreurs.contains("unknown option") || erreurs.contains("nrecognized flag") => Err(Erreur::AMettreAJour(t.outil)),
        _ => Err(classer(&erreurs)),
    }
}

fn claude(programme: &Path, p: &Passage, consignes: &str) -> std::io::Result<Command> {
    let mut c = Command::new(programme);
    c.args(["-p", "--output-format", "stream-json", "--verbose"])
        // Aucun outil, ni les siens ni ceux d'un serveur MCP.
        .args(["--tools", "", "--disallowedTools", "mcp__*", "--strict-mcp-config", "--permission-mode", "dontAsk"])
        // Ni consignes, ni extensions, ni automatismes de la personne. Sa connexion et son modèle restent.
        .args(["--safe-mode", "--setting-sources", "user", "--disable-slash-commands", "--no-chrome"])
        .args(["--no-session-persistence", "--max-turns", "1", "--system-prompt-file"])
        .arg(p.ecrire("consignes.md", consignes)?)
        // Une réponse qui s'emballe coûterait cher : la nôtre tient largement dedans.
        .env("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "32000");
    Ok(c)
}

/// Une demande à un agent sans aucun droit (version 2).
fn opencode_run(t: &Trouve, p: &Passage, consignes: &str) -> std::io::Result<Command> {
    let mut c = opencode(t, p, consignes)?;
    c.args(["run", "--standalone", "--agent", AGENT, "--format", "json", "--title", "Studio"]);
    Ok(c)
}

/// Un dossier de réglages à nous remplace celui de la personne. Ses identifiants sont ailleurs : opencode les lit lui-même.
/// shortcut: un service ajouté à la main dans son `opencode.json` n'est donc pas vu ; à relire si on le demande.
pub(crate) fn opencode(t: &Trouve, p: &Passage, consignes: &str) -> std::io::Result<Command> {
    let rien = json!([{ "action": "*", "resource": "*", "effect": "deny" }]);
    let (reglages, droits) = if t.majeure == 1 {
        let rien = json!({ "*": "deny" });
        let reglages = json!({
            "permission": rien, "default_agent": AGENT, "share": "disabled", "autoupdate": false,
            // Les autres agents aussi, au cas où l'un d'eux répondrait à notre place.
            "agent": { "build": { "permission": rien }, "plan": { "permission": rien } },
        });
        (reglages, "permission:\n  \"*\": deny\n")
    } else {
        let reglages = json!({
            "permissions": rien, "default_agent": AGENT, "share": "disabled", "update": "disable",
            "agents": { "build": { "permissions": rien }, "plan": { "permissions": rien } },
        });
        // Lancé avec « --standalone », un serveur rien qu'à nous : celui de la personne garderait ses propres réglages.
        (reglages, "permissions:\n  - action: \"*\"\n    resource: \"*\"\n    effect: deny\n")
    };
    p.ecrire("reglages/opencode/opencode.json", &reglages.to_string())?;
    let entete = format!("---\ndescription: Monteur et motion designer de Studio\nmode: primary\n{droits}---\n\n");
    p.ecrire(&format!("reglages/opencode/agents/{AGENT}.md"), &(entete + consignes))?;
    let mut c = Command::new(&t.programme);
    c.current_dir(p.0.join("vide")).env("PWD", p.0.join("vide"))
        .env("XDG_CONFIG_HOME", p.0.join("reglages"))
        .env("OPENCODE_CONFIG_DIR", p.0.join("reglages").join("opencode"))
        .env("OPENCODE_DISABLE_PROJECT_CONFIG", "1")
        .env("OPENCODE_DISABLE_CLAUDE_CODE", "1")
        .env("OPENCODE_DISABLE_EXTERNAL_SKILLS", "1")
        .env("OPENCODE_DISABLE_AUTOUPDATE", "1");
    if t.majeure == 1 {
        // La version 1 lit encore `~/.opencode`, et lance les programmes qui y sont inscrits : son dossier
        // personnel devient le nôtre. Ses identifiants restent où ils sont, lus par lui seul.
        let maison = std::env::var_os(MAISON).map(PathBuf::from).unwrap_or_default();
        for (v, d) in [("XDG_DATA_HOME", ".local/share"), ("XDG_CACHE_HOME", ".cache"), ("XDG_STATE_HOME", ".local/state")] {
            c.env(v, std::env::var_os(v).map_or_else(|| maison.join(d), PathBuf::from));
        }
        c.env("HOME", p.0.join("maison")).env("USERPROFILE", p.0.join("maison"));
    }
    for v in ["OPENCODE_CONFIG", "OPENCODE_CONFIG_CONTENT", "OPENCODE_PERMISSION", "OPENCODE_AUTO_SHARE", "OPENCODE_CONFIG_PROJECT_DISABLE"] {
        c.env_remove(v);
    }
    Ok(c)
}

#[derive(Default)]
struct Lecture {
    texte: Option<String>,
    /// Claude Code a annoncé une liste d'outils vide.
    sans_outil: bool,
    /// Essais de suite sans réponse du réseau.
    coupures: u32,
}

impl Lecture {
    fn claude(&mut self, v: &Value) -> Result<(), Erreur> {
        match (v["type"].as_str(), v["subtype"].as_str()) {
            (Some("system"), Some("init")) => {
                let outils = v["tools"].as_array().ok_or(Erreur::PasVerrouille)?;
                // Celui-ci ne fait que terminer la discussion.
                if outils.iter().any(|o| o != "EndConversation") {
                    return Err(Erreur::PasVerrouille);
                }
                self.sans_outil = true;
            }
            (Some("system"), Some("api_retry")) => {
                self.coupures = if v["error_status"].is_null() { self.coupures + 1 } else { 0 };
                match v["error"].as_str().unwrap_or_default() {
                    "authentication_failed" | "oauth_org_not_allowed" | "account_on_hold" => return Err(Erreur::PasConnecte),
                    "rate_limit" => return Err(Erreur::Limite(String::new())),
                    "billing_error" => return Err(Erreur::Payant),
                    _ if self.coupures >= 3 => return Err(Erreur::PasDeReseau),
                    _ => {}
                }
            }
            (Some("assistant"), _) => {
                let blocs = v["message"]["content"].as_array();
                if blocs.is_some_and(|b| b.iter().any(|b| b["type"] == "tool_use")) {
                    return Err(Erreur::PasVerrouille);
                }
            }
            (Some("result"), _) => {
                let texte = v["result"].as_str().unwrap_or_default();
                if v["is_error"].as_bool() != Some(false) {
                    return Err(classer(texte));
                }
                self.texte = Some(texte.to_owned());
            }
            _ => {}
        }
        Ok(())
    }

    fn opencode(&mut self, v: &Value) -> Result<(), Erreur> {
        match v["type"].as_str() {
            Some("tool_use") => Err(Erreur::PasVerrouille),
            Some("error") => {
                let e = &v["error"];
                let texte = e["data"]["message"].as_str().or(e["message"].as_str()).unwrap_or_default();
                Err(classer(&format!("{} {texte}", e["name"].as_str().unwrap_or_default())))
            }
            Some("text") => {
                self.texte.get_or_insert_default().push_str(v["part"]["text"].as_str().unwrap_or_default());
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// Une ligne du journal d'opencode : le service a refusé, et opencode va réessayer. Une panne qui passe a
/// droit à quelques essais ; une limite atteinte ou une connexion refusée ne passera pas.
fn attente_sans_fin(ligne: &str, essais: &mut u32) -> Option<Erreur> {
    if ligne.contains("ProviderModelNotFoundError") {
        return Some(Erreur::ModeleAbsent);
    }
    let suite = ligne.split_once("message=\"stream error\"")?.1;
    // Un autre agent d'opencode (celui des titres) peut échouer sans que notre demande échoue.
    if suite.split_once(" agent=").is_some_and(|x| x.1.split_whitespace().next() != Some(AGENT)) {
        return None;
    }
    let cause = suite.split_once("error.error=")?.1;
    *essais += 1;
    let e = classer(cause);
    (pour_de_bon(&e, cause) || *essais >= 4).then_some(e)
}

/// Un refus qu'un nouvel essai ne changera pas.
pub(crate) fn pour_de_bon(e: &Erreur, cause: &str) -> bool {
    let bas = cause.to_lowercase();
    match e {
        Erreur::PasConnecte | Erreur::Payant => true,
        Erreur::Limite(_) => ["usage limit", "usagelimit", "usage exceeded", "quota"].iter().any(|m| bas.contains(m)),
        _ => false,
    }
}

/// La phrase du service seule : d'un journal entier, on ne garde que la dernière cause. Courte.
fn message_du_service(texte: &str) -> String {
    let cause = texte.rsplit_once("error.error=").map_or(texte, |x| x.1.lines().next().unwrap_or_default()).trim().trim_matches('"');
    let cause = cause.strip_prefix("AI_APICallError: ").unwrap_or(cause);
    cause.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect()
}

/// Les outils ne donnent qu'une phrase en anglais : on y cherche la cause.
/// « limit » seul ne suffit pas : une demande trop longue dépasse aussi une « limite ».
pub(crate) fn classer(texte: &str) -> Erreur {
    let t = texte.to_lowercase();
    let a = |mots: &[&str]| mots.iter().any(|m| t.contains(m));
    if a(&["model not found", "modelnotfound", "model unavailable", "selected model"]) {
        Erreur::ModeleAbsent
    } else if a(&["log in", "logged in", "login", "authenticat", "auth error", "providerauth", "api key", "api-key", "unauthorized", "credential", "sign in"]) {
        Erreur::PasConnecte
    } else if a(&["billing", "billed", "credit balance", "insufficient balance", "insufficient credit", "insufficient_quota", "out of credits", "payment required"]) {
        Erreur::Payant
    } else if a(&["rate limit", "rate_limit", "rate-limit", "ratelimit", "usage limit", "usagelimit", "usage exceeded", "session limit", "weekly limit", "daily limit", "hour limit", "request limit", "hit your limit", "quota", "too many requests"]) {
        Erreur::Limite(message_du_service(texte))
    } else if a(&["unable to connect", "can't reach", "couldn't connect", "no internet", "connection", "network", "fetch failed", "timed out", "enotfound", "socket", "dns"]) {
        Erreur::PasDeReseau
    } else {
        let court = message_du_service(texte);
        Erreur::Autre(if court.is_empty() { "L'assistant s'est arrêté sans répondre.".into() } else { format!("L'assistant a répondu : {court}") })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_outil_annonce_ou_utilise_arrete_tout() {
        let init = |outils: Value| Lecture::default().claude(&json!({"type": "system", "subtype": "init", "tools": outils}));
        assert_eq!(init(json!(["Read"])), Err(Erreur::PasVerrouille));
        assert_eq!(init(json!(null)), Err(Erreur::PasVerrouille));
        assert_eq!(init(json!(["EndConversation"])), Ok(()));
        assert_eq!(Lecture::default().claude(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use"}]}})), Err(Erreur::PasVerrouille));
        assert_eq!(Lecture::default().opencode(&json!({"type": "tool_use", "part": {}})), Err(Erreur::PasVerrouille));
    }

    #[test]
    fn une_limite_dite_seulement_au_journal_arrete_l_attente() {
        let ligne = |e: &str| format!("timestamp=2026-12-23T13:18:13.824Z level=ERROR run=75c38953 message=\"stream error\" providerID=opencode modelID=big-pickle agent=studio-film error.error=\"AI_APICallError: {e}\"");
        assert_eq!(attente_sans_fin(&ligne("Free usage limit reached. Free models work in OpenCode"), &mut 0), Some(Erreur::Limite("Free usage limit reached. Free models work in OpenCode".into())));
        assert_eq!(attente_sans_fin(&ligne("Your balance is empty, this model is billed"), &mut 0), Some(Erreur::Payant));
        assert_eq!(attente_sans_fin(&ligne("Invalid API key"), &mut 0), Some(Erreur::PasConnecte));
        assert_eq!(attente_sans_fin("level=ERROR message=\"autre chose\" quota", &mut 0), None);
        let titre = ligne("Your balance is empty").replace("agent=studio-film", "agent=title");
        assert_eq!(attente_sans_fin(&titre, &mut 0), None);
        let mut essais = 0;
        assert!((0..3).all(|_| attente_sans_fin(&ligne("Rate limit, retry in 2s"), &mut essais).is_none()));
        assert!(matches!(attente_sans_fin(&ligne("Overloaded"), &mut essais), Some(Erreur::Autre(_))));
    }

    #[test]
    fn les_erreurs_connues_sont_reconnues() {
        let limite = |t: &str| Erreur::Limite(t.into());
        for (t, e) in [
            ("Not logged in · Please run /login", Erreur::PasConnecte),
            ("ProviderAuthError Anthropic API key is missing", Erreur::PasConnecte),
            ("You've hit your session limit · resets 3pm", limite("You've hit your session limit · resets 3pm")),
            ("429 Too Many Requests", limite("429 Too Many Requests")),
            ("Credit balance is too low", Erreur::Payant),
            ("Your balance is empty. This model is billed from your balance.", Erreur::Payant),
            ("Unable to connect to API (ENOTFOUND)", Erreur::PasDeReseau),
            ("Model unavailable: opencode/x", Erreur::ModeleAbsent),
            ("There's an issue with the selected model (x). It may not exist or you may not have access to it.", Erreur::ModeleAbsent),
        ] {
            assert_eq!(classer(t), e, "{t}");
        }
        // Une « limite » qui n'est pas un quota : on montre la phrase du service.
        for t in ["context limit exceeded", "Input exceeds the context window limit", "max_tokens is above the limit for this model"] {
            assert!(matches!(classer(t), Erreur::Autre(m) if m.contains(t)), "{t}");
        }
        assert_eq!(message_du_service("timestamp=x level=ERROR error.error=\"AI_APICallError: Boom\"\n"), "Boom");
        assert!(matches!(classer("Opus is experiencing high load"), Erreur::Autre(t) if t.contains("high load")));
    }
}
