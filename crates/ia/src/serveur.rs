//! opencode 1 par son serveur (`opencode serve`), l'API qu'appelle son SDK : <https://opencode.ai/v1/docs/server>.
//! Un serveur à nous, sur 127.0.0.1, avec un mot de passe, gardé entre les demandes et arrêté avec Studio.

use crate::outils::{AGENT, DELAI, DELAI_COURT, Passage, classer, opencode, pour_de_bon};
use crate::processus::{Arret, discret, tuer};
use crate::{Erreur, Modele, Trouve, guide, modeles};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const REPONSE_MAX: u64 = 8_000_000;

#[derive(Clone)]
struct Acces {
    port: u16,
    /// L'en-tête `Authorization`.
    cle: String,
}

/// shortcut: si Studio est tué de force, son serveur reste (sur 127.0.0.1, sous mot de passe) ; à lier au
/// processus (objet de travail sous Windows, PDEATHSIG sous Linux) si ça arrive.
struct Serveur {
    programme: PathBuf,
    enfant: Child,
    acces: Acces,
    /// Ses réglages verrouillés vivent aussi longtemps que lui.
    _passage: Passage,
}

impl Drop for Serveur {
    fn drop(&mut self) {
        if self.enfant.try_wait().ok().flatten().is_none() {
            tuer(self.enfant.id());
            let _ = self.enfant.kill();
        }
        let _ = self.enfant.wait();
    }
}

/// (Studio se ferme, serveurs démarrés).
static SERVEURS: Mutex<(bool, Vec<Serveur>)> = Mutex::new((false, Vec::new()));

fn serveurs() -> MutexGuard<'static, (bool, Vec<Serveur>)> {
    SERVEURS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Studio se ferme : arrête les serveurs qu'il a démarrés, et n'en démarre plus.
pub fn fermer() {
    let mut s = serveurs();
    s.0 = true;
    s.1.clear();
}

/// Le prochain en démarrera un neuf, qui relira la connexion de la personne.
pub fn arreter_serveur(programme: &Path) {
    serveurs().1.retain(|s| s.programme != programme);
}

pub(crate) fn arreter_tous() {
    serveurs().1.clear();
}

fn base64(octets: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut t = String::new();
    for bloc in octets.chunks(3) {
        let n = (0..3).fold(0u32, |n, i| n << 8 | u32::from(*bloc.get(i).unwrap_or(&0)));
        for i in 0..4 {
            t.push(if i <= bloc.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    t
}

/// Deux tirages aux clés aléatoires du système : de quoi ne pas se deviner.
fn mot_de_passe() -> String {
    use std::hash::{BuildHasher as _, RandomState};
    (0..2).map(|i| format!("{:016x}", RandomState::new().hash_one(i))).collect()
}

/// Le serveur de ce programme, démarré au besoin.
fn acces(t: &Trouve, arret: &Arret) -> Result<Acces, Erreur> {
    let mut s = serveurs();
    if s.0 || arret.demande() {
        return Err(Erreur::Arrete);
    }
    // Un serveur mort est remplacé.
    s.1.retain_mut(|x| x.enfant.try_wait().is_ok_and(|fin| fin.is_none()));
    if let Some(x) = s.1.iter().find(|x| x.programme == t.programme) {
        return Ok(x.acces.clone());
    }
    let rate = |e: std::io::Error| Erreur::Autre(format!("opencode n'a pas démarré son serveur ({e})."));
    let passage = Passage::nouveau().map_err(rate)?;
    let mut c = opencode(t, &passage, &guide::consignes()).map_err(rate)?;
    let secret = mot_de_passe();
    // Le mot de passe par l'environnement : les arguments se lisent dans la liste des programmes.
    c.args(["serve", "--pure", "--hostname", "127.0.0.1", "--port", "0"])
        .env("OPENCODE_SERVER_PASSWORD", &secret)
        .env_remove("OPENCODE_SERVER_USERNAME");
    discret(&mut c);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut enfant = c.spawn().map_err(rate)?;
    let (envoi, lignes) = channel();
    // Lues jusqu'au bout, pour que le serveur ne se bloque jamais sur une sortie pleine.
    let sorties: [Option<Box<dyn Read + Send>>; 2] =
        [enfant.stdout.take().map(|x| Box::new(x) as _), enfant.stderr.take().map(|x| Box::new(x) as _)];
    for sortie in sorties.into_iter().flatten() {
        let envoi = envoi.clone();
        std::thread::spawn(move || {
            let (mut lues, mut l) = (BufReader::new(sortie), vec![]);
            while lues.by_ref().take(64_000).read_until(b'\n', &mut l).is_ok_and(|n| n > 0) {
                let _ = envoi.send(String::from_utf8_lossy(&l).trim().to_owned());
                l.clear();
            }
        });
    }
    drop(envoi);
    let mut serveur = Serveur { programme: t.programme.clone(), enfant, acces: Acces { port: 0, cle: String::new() }, _passage: passage };
    let (fin, mut derniere) = (Instant::now() + DELAI_COURT, String::new());
    let port = loop {
        if arret.demande() {
            return Err(Erreur::Arrete);
        }
        match lignes.recv_timeout(Duration::from_millis(50)) {
            Ok(l) => {
                if let Some(port) = l.split_once("listening on http://127.0.0.1:").and_then(|x| x.1.trim_end_matches('/').parse().ok()) {
                    break port;
                }
                if !l.is_empty() {
                    derniere = l.chars().take(200).collect();
                }
            }
            Err(RecvTimeoutError::Timeout) if Instant::now() < fin => {}
            Err(_) => return Err(Erreur::Autre(format!("opencode n'a pas démarré son serveur. {derniere}").trim().to_owned())),
        }
    };
    // Les lignes suivantes sont lues puis oubliées.
    std::thread::spawn(move || lignes.iter().for_each(drop));
    serveur.acces = Acces { port, cle: format!("Basic {}", base64(format!("opencode:{secret}").as_bytes())) };
    let a = serveur.acces.clone();
    s.1.push(serveur);
    Ok(a)
}

/// Une requête en HTTP/1.0 à 127.0.0.1 : la réponse finit avec la connexion, jamais en morceaux. Aucun proxy.
fn requete(a: &Acces, methode: &str, chemin: &str, corps: Option<&Value>, delai: Duration) -> std::io::Result<(u16, Value)> {
    let mut s = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, a.port)), DELAI_COURT)?;
    s.set_read_timeout(Some(delai))?;
    s.set_write_timeout(Some(DELAI_COURT))?;
    let corps = corps.map(Value::to_string).unwrap_or_default();
    write!(s, "{methode} {chemin} HTTP/1.0\r\nHost: 127.0.0.1\r\nAuthorization: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}", a.cle, corps.len())?;
    let mut recu = vec![];
    s.take(REPONSE_MAX).read_to_end(&mut recu)?;
    let texte = String::from_utf8_lossy(&recu);
    let (tete, corps) = texte.split_once("\r\n\r\n").ok_or(std::io::ErrorKind::InvalidData)?;
    let code = tete.split_whitespace().nth(1).and_then(|c| c.parse().ok()).ok_or(std::io::ErrorKind::InvalidData)?;
    Ok((code, serde_json::from_str(corps).unwrap_or_else(|_| Value::String(corps.to_owned()))))
}

/// La phrase d'erreur d'opencode, où qu'il la mette.
fn erreur_dite(v: &Value) -> Erreur {
    let texte = v["data"]["message"].as_str().or(v["message"].as_str()).or(v.as_str()).unwrap_or_default();
    classer(&format!("{} {texte}", v["name"].as_str().unwrap_or_default()))
}

/// Une requête courte qui doit réussir.
fn lire(a: &Acces, methode: &str, chemin: &str, corps: Option<&Value>) -> Result<Value, Erreur> {
    match requete(a, methode, chemin, corps, DELAI_COURT) {
        Ok((200, v)) => Ok(v),
        Ok((_, v)) => Err(erreur_dite(&v)),
        Err(e) => Err(Erreur::Autre(format!("Le serveur d'opencode ne répond pas ({e})."))),
    }
}

/// Notre agent est là, et plus rien n'est permis après son « tout est refusé ». opencode ajoute lui-même
/// son dossier de sorties d'outils, inutile sans outil.
fn verrouille(agents: &Value) -> bool {
    let regles = agents.as_array().into_iter().flatten().find(|a| a["name"] == AGENT).and_then(|a| a["permission"].as_array());
    let Some(regles) = regles else { return false };
    let tout = |r: &Value| r["permission"] == "*" && r["pattern"] == "*" && r["action"] == "deny";
    regles.iter().rposition(tout).is_some_and(|i| regles[i + 1..].iter().all(|r| r["action"] == "deny" || r["permission"] == "external_directory"))
}

/// Envoie la demande au modèle choisi et rend son texte. Rien ne part si l'agent n'est pas verrouillé.
pub(crate) fn demander(t: &Trouve, modele: &str, demande: &str, arret: &Arret) -> Result<String, Erreur> {
    // Sans modèle, opencode en choisirait un, peut-être payant.
    let (service, nom) = modele.split_once('/').ok_or(Erreur::ModeleAbsent)?;
    let a = acces(t, arret)?;
    if !verrouille(&lire(&a, "GET", "/agent", None)?) {
        arreter_serveur(&t.programme);
        return Err(Erreur::PasVerrouille);
    }
    // Un titre donné : opencode n'appelle pas un autre modèle pour en écrire un.
    let session = json!({ "title": "Studio", "permission": [{ "permission": "*", "pattern": "*", "action": "deny" }] });
    let id = lire(&a, "POST", "/session", Some(&session))?["id"].as_str().filter(|i| i.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
        .ok_or_else(|| Erreur::Autre("opencode n'a pas ouvert de discussion.".into()))?.to_owned();
    let message = json!({ "agent": AGENT, "model": { "providerID": service, "modelID": nom }, "parts": [{ "type": "text", "text": demande }] });
    let r = discuter(&a, &id, message, arret);
    // La discussion est écrite dans les données d'opencode de la personne : elle n'y reste pas.
    if r.is_err() {
        let _ = requete(&a, "POST", &format!("/session/{id}/abort"), None, DELAI_COURT);
    }
    let _ = requete(&a, "DELETE", &format!("/session/{id}"), None, DELAI_COURT);
    // Une connexion faite ensuite n'est lue qu'au démarrage.
    if r == Err(Erreur::PasConnecte) {
        arreter_serveur(&t.programme);
    }
    r
}

fn discuter(a: &Acces, id: &str, message: Value, arret: &Arret) -> Result<String, Erreur> {
    let chemin = format!("/session/{id}/message");
    let (envoi, fin) = channel();
    let (a2, chemin2) = (a.clone(), chemin.clone());
    std::thread::spawn(move || envoi.send(requete(&a2, "POST", &chemin2, Some(&message), DELAI)));
    let limite = Instant::now() + DELAI;
    let mut vu = Instant::now();
    let (code, corps) = loop {
        match fin.recv_timeout(Duration::from_millis(50)) {
            Ok(Ok(r)) => break r,
            _ if arret.demande() => return Err(Erreur::Arrete),
            _ if Instant::now() > limite => return Err(Erreur::TropLong),
            Ok(Err(e)) => return Err(Erreur::Autre(format!("opencode s'est arrêté pendant la demande ({e})."))),
            Err(RecvTimeoutError::Disconnected) => return Err(Erreur::Autre("opencode s'est arrêté pendant la demande.".into())),
            Err(RecvTimeoutError::Timeout) => {}
        }
        // Quand un service refuse, opencode 1 réessaie des heures sans répondre. Son état, lui, le dit.
        if vu.elapsed() < Duration::from_millis(500) {
            continue;
        }
        vu = Instant::now();
        let Ok((200, etats)) = requete(a, "GET", "/session/status", None, DELAI_COURT) else { continue };
        let etat = &etats[id];
        if etat["type"] != "retry" {
            continue;
        }
        let cause = etat["message"].as_str().unwrap_or_default();
        let e = classer(cause);
        let maintenant = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let trop_tard = etat["next"].as_u64().is_some_and(|n| n > maintenant + DELAI.as_millis() as u64);
        if trop_tard || pour_de_bon(&e, cause) || etat["attempt"].as_u64().unwrap_or(0) >= 4 {
            return Err(e);
        }
    };
    if arret.demande() {
        return Err(Erreur::Arrete);
    }
    // Toute la discussion : un outil tenté avant la dernière réponse doit se voir aussi.
    let tout = lire(a, "GET", &chemin, None);
    let tout = tout.as_ref().ok().and_then(Value::as_array);
    let parties = || tout.into_iter().flatten().filter(|m| m["info"]["role"] == "assistant").flat_map(|m| m["parts"].as_array().into_iter().flatten());
    if parties().any(|p| p["type"] == "tool") {
        return Err(Erreur::PasVerrouille);
    }
    let dite = std::iter::once(&corps["info"]).chain(tout.into_iter().flatten().map(|m| &m["info"])).map(|i| &i["error"]).find(|e| e.is_object());
    if let Some(e) = dite {
        return Err(erreur_dite(e));
    }
    if code != 200 {
        return Err(erreur_dite(&corps));
    }
    if tout.is_none() {
        return Err(Erreur::Autre("opencode n'a pas rendu la réponse.".into()));
    }
    let texte: String = parties().filter(|p| p["type"] == "text").filter_map(|p| p["text"].as_str()).collect();
    if texte.is_empty() { Err(Erreur::Autre("L'assistant s'est arrêté sans répondre.".into())) } else { Ok(texte) }
}

/// Les modèles gratuits que ce serveur propose.
pub(crate) fn modeles(t: &Trouve, arret: &Arret) -> Result<Vec<Modele>, Erreur> {
    Ok(modeles::du_serveur(&lire(&acces(t, arret)?, "GET", "/config/providers", None)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seul_un_agent_ou_tout_finit_refuse_passe() {
        let regle = |p: &str, a: &str| json!({ "permission": p, "pattern": "*", "action": a });
        let agent = |r: Vec<Value>| json!([{ "name": AGENT, "permission": r }]);
        assert!(verrouille(&agent(vec![regle("*", "allow"), regle("*", "deny"), regle("external_directory", "allow")])));
        assert!(!verrouille(&agent(vec![regle("*", "deny"), regle("bash", "allow")])));
        assert!(!verrouille(&agent(vec![regle("*", "deny"), regle("*", "ask")])));
        assert!(!verrouille(&agent(vec![regle("*", "allow")])));
        assert!(!verrouille(&json!([{ "name": "build", "permission": [regle("*", "deny")] }])));
        assert_eq!(base64(b"opencode:a"), "b3BlbmNvZGU6YQ==");
        assert_eq!(base64(b"abc"), "YWJj");
    }
}
