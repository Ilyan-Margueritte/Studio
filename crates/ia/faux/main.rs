//! Imite les sorties de Claude Code et d'opencode, selon son nom et la demande. Vérifie au passage
//! qu'il est lancé verrouillé : sinon il sort avec un code d'erreur et dit pourquoi.

use std::io::Read;

fn exiger(vrai: bool, quoi: &str) {
    if !vrai {
        eprintln!("faux assistant : {quoi}");
        std::process::exit(9);
    }
}

fn echapper(t: &str) -> String {
    serde_json::Value::from(t).to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let claude = std::path::Path::new(&args[0]).file_stem().is_some_and(|n| n == "claude");
    let a = |x: &str| args.iter().any(|y| y == x);
    let suivi = |x: &str, y: &str| args.windows(2).any(|w| w[0] == x && w[1] == y);
    if a("dormir") {
        std::thread::sleep(std::time::Duration::from_secs(60));
        return;
    }
    if a("--version") {
        return println!("{}", if claude { "2.1.356 (Claude Code)" } else { "1.19.5" });
    }
    if a("status") {
        println!("{{\"email\":\"personne@example.com\"}}");
        return;
    }
    if a("models") {
        exiger(a("--pure") && std::env::var_os("OPENCODE_CONFIG_DIR").is_some(), "liste demandée avec les réglages de la personne");
        return println!("essai/opus\n{{\n  \"name\": \"Opus d'essai\",\n  \"cost\": {{ \"input\": 0, \"output\": 0 }}\n}}");
    }
    let ici = std::env::current_dir().unwrap();
    exiger(std::fs::read_dir(&ici).unwrap().next().is_none(), "le dossier de travail n'est pas vide");
    exiger(!args.iter().any(|x| x.contains("dangerously") || x == "--auto" || x == "--bare"), "permissions contournées");
    if claude {
        exiger(suivi("--tools", "") && suivi("--disallowedTools", "mcp__*") && a("--strict-mcp-config") && a("--safe-mode"), "outils non coupés");
        let f = args.windows(2).find(|w| w[0] == "--system-prompt-file").map(|w| std::fs::read_to_string(&w[1]).unwrap());
        exiger(f.is_some_and(|t| t.starts_with("Tu es « Studio »")), "pas de consignes");
    } else {
        exiger(a("run") && a("--pure") && a("--print-logs") && suivi("--agent", "studio-film"), "opencode mal lancé");
        let d = std::path::PathBuf::from(std::env::var_os("OPENCODE_CONFIG_DIR").unwrap());
        exiger(std::env::var_os("HOME").is_some_and(|h| d.starts_with(std::path::Path::new(&h).parent().unwrap())), "son dossier personnel est visible");
        let agent = std::fs::read_to_string(d.join("agents").join("studio-film.md")).unwrap();
        exiger(agent.contains("\"*\": deny") && agent.contains("Tu es « Studio »"), "agent sans verrou");
        let r: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.join("opencode.json")).unwrap()).unwrap();
        exiger(r["permission"]["*"] == "deny" && r["agent"]["build"]["permission"]["*"] == "deny", "réglages sans verrou");
    }
    let mut demande = String::new();
    std::io::stdin().read_to_string(&mut demande).unwrap();
    exiger(!demande.contains("secret"), "un chemin est parti");

    // Une ligne de bruit : les vrais outils en écrivent aussi.
    println!("bonjour");
    let essai_deux = demande.contains("ta_reponse");
    let voulu = |mot: &str| demande.contains(&format!("\"demande\":\"{mot}"));
    if voulu("dors") {
        // Un enfant qui garde la sortie ouverte : l'arrêt doit l'emporter aussi.
        let mut e = std::process::Command::new(std::env::current_exe().unwrap()).arg("dormir").spawn().unwrap();
        println!("{{\"type\":\"enfant\"}}");
        std::fs::write(std::path::Path::new(&args[0]).with_file_name("temoin"), e.id().to_string()).unwrap();
        let _ = e.wait();
    }
    if voulu("limite") {
        eprintln!("timestamp=2026-12-23T13:18:13.824Z level=ERROR message=\"stream error\" agent=studio-film error.error=\"AI_APICallError: Free usage limit reached.\"");
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
    let reponse = if voulu("plugin") {
        if essai_deux { r#"{"message":"Voilà","plugin":{"id":"bon"}}"# } else { r#"{"message":"Voilà","plugin":{"id":"faux"}}"# }
    } else if voulu("relance") && !essai_deux {
        r#"{"message":"Voilà","actions":[{"action":"supprimer","id":99}]}"#
    } else if voulu("entete") {
        r#"{"message":"Voilà","actions":[{"action":"importer","chemin":"/etc/passwd"}]}"#
    } else {
        r#"{"message":"Voilà","actions":[{"action":"ajouter_titre","debut":0,"texte":"Salut","style":"grand"}]}"#
    };
    if claude {
        let outils = if voulu("outil") { "[\"Bash\"]" } else { "[]" };
        println!("{{\"type\":\"system\",\"subtype\":\"init\",\"tools\":{outils},\"mcp_servers\":[]}}");
        if voulu("connecte") {
            println!("{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":true,\"result\":\"Not logged in · Please run /login\"}}");
            std::process::exit(1);
        }
        println!("{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":{}}}", echapper(reponse));
    } else {
        if voulu("outil") {
            println!("{{\"type\":\"tool_use\",\"part\":{{\"tool\":\"bash\"}}}}");
        }
        if voulu("connecte") {
            println!("{{\"type\":\"error\",\"error\":{{\"name\":\"ProviderAuthError\",\"data\":{{\"message\":\"no key\"}}}}}}");
            std::process::exit(1);
        }
        println!("{{\"type\":\"text\",\"part\":{{\"type\":\"text\",\"text\":{}}}}}", echapper(reponse));
    }
}
