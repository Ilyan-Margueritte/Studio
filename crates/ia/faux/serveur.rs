//! Le faux `opencode serve` : juste ce que Studio appelle. Des fichiers à côté du programme le règlent
//! (« ouvert » : agent sans verrou) et disent ce qu'il a reçu (« serveur », « recus »).

use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Discussions = Arc<Mutex<HashMap<String, String>>>;

pub fn servir(dossier: &Path) -> ! {
    let secret = std::env::var("OPENCODE_SERVER_PASSWORD").unwrap_or_default();
    crate::exiger(secret.len() >= 32, "serveur sans mot de passe");
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    std::fs::write(dossier.join("serveur"), std::process::id().to_string()).unwrap();
    println!("opencode server listening on http://127.0.0.1:{}", ecoute.local_addr().unwrap().port());
    // Un essai raté ne laisse pas ce programme pour toujours.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(120));
        std::process::exit(0);
    });
    let discussions = Discussions::default();
    for c in ecoute.incoming() {
        let (d, dossier) = (discussions.clone(), dossier.to_owned());
        std::thread::spawn(move || repondre(c.unwrap(), &d, dossier));
    }
    std::process::exit(0);
}

fn repondre(mut c: TcpStream, discussions: &Discussions, dossier: PathBuf) {
    let mut lu = BufReader::new(c.try_clone().unwrap());
    let mut premiere = String::new();
    lu.read_line(&mut premiere).unwrap();
    let (mut autorise, mut taille) = (false, 0);
    loop {
        let mut l = String::new();
        lu.read_line(&mut l).unwrap();
        if l.trim().is_empty() {
            break;
        }
        // Le vrai refuse sans mot de passe ; ici on veut seulement voir qu'il est envoyé.
        autorise |= l.starts_with("Authorization: Basic ");
        taille = l.strip_prefix("Content-Length: ").map_or(taille, |x| x.trim().parse().unwrap());
    }
    let mut corps = vec![0; taille];
    lu.read_exact(&mut corps).unwrap();
    let corps: Value = serde_json::from_slice(&corps).unwrap_or_default();
    let mut mots = premiere.split_whitespace();
    let (methode, chemin) = (mots.next().unwrap_or_default(), mots.next().unwrap_or_default());
    let morceaux: Vec<&str> = chemin.split('/').skip(1).collect();
    let demande = |id: &str| discussions.lock().unwrap().get(id).cloned().unwrap_or_default();
    let voulu = |demande: &str, mot: &str| demande.contains(&format!("\"demande\":\"{mot}"));
    let (code, r) = match (methode, morceaux.as_slice()) {
        _ if !autorise => (401, json!({})),
        ("GET", ["agent"]) => {
            let fin = if dossier.join("ouvert").exists() { "allow" } else { "deny" };
            (200, json!([{ "name": "studio-film", "permission": [{ "permission": "*", "pattern": "*", "action": fin }] }]))
        }
        ("GET", ["config", "providers"]) => (200, json!({ "providers": [{ "id": "essai", "models": {
            "opus": { "name": "Opus d'essai", "cost": { "input": 0, "output": 0 } } } }] })),
        ("POST", ["session"]) => {
            crate::exiger(corps["permission"][0]["action"] == "deny", "discussion sans verrou");
            let mut d = discussions.lock().unwrap();
            let id = format!("ses_{}", d.len());
            d.insert(id.clone(), String::new());
            (200, json!({ "id": id }))
        }
        ("GET", ["session", "status"]) => {
            let d = discussions.lock().unwrap();
            let etats = d.iter().filter(|(_, t)| voulu(t, "limite"))
                .map(|(id, _)| (id.clone(), json!({ "type": "retry", "attempt": 1, "message": "Free usage limit reached.", "next": 0 })));
            (200, Value::Object(etats.collect()))
        }
        ("POST", ["session", id, "message"]) => {
            let texte = corps["parts"][0]["text"].as_str().unwrap_or_default().to_owned();
            crate::exiger(corps["agent"] == "studio-film" && corps["model"]["providerID"] == "essai", "message mal adressé");
            crate::exiger(!texte.contains("secret"), "un chemin est parti");
            writeln!(std::fs::File::options().append(true).create(true).open(dossier.join("recus")).unwrap(), "x").unwrap();
            discussions.lock().unwrap().insert((*id).into(), texte.clone());
            if voulu(&texte, "dors") || voulu(&texte, "limite") {
                std::thread::sleep(Duration::from_secs(60));
            }
            (200, json!({ "info": {} }))
        }
        ("GET", ["session", id, "message"]) => {
            let d = demande(id);
            let mut messages = vec![json!({ "info": { "role": "user" }, "parts": [{ "type": "text", "text": d }] })];
            if voulu(&d, "outil") {
                // Tenté avant la dernière réponse.
                messages.push(json!({ "info": { "role": "assistant" }, "parts": [{ "type": "tool", "tool": "bash" }] }));
            }
            messages.push(if voulu(&d, "connecte") {
                json!({ "info": { "role": "assistant", "error": { "name": "ProviderAuthError", "data": { "message": "no key" } } }, "parts": [] })
            } else {
                json!({ "info": { "role": "assistant" }, "parts": [{ "type": "text", "text": crate::reponse(&d) }] })
            });
            (200, Value::Array(messages))
        }
        _ => (200, json!(true)),
    };
    let r = r.to_string();
    let _ = write!(c, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{r}", r.len());
}
