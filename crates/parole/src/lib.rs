//! Ce qui est dit dans une vidéo, phrase par phrase. Sur le PC avec Whisper, ou par un service en ligne.

use projet::{Id, Images, Projet, SousTitre};
use rune_sha::Sha256;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Version figée : le fichier ne peut pas changer sans changer d'empreinte.
const MODELE: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small-q5_1.bin";
const MODELE_SHA256: &str = "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb";
pub const MODELE_OCTETS: u64 = 190_085_487;
/// Limite des services en ligne.
const ENVOI_MAX: u64 = 25_000_000;
/// Deux lignes de sous-titre.
const LETTRES: usize = 64;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Phrase {
    /// En images depuis le début du fichier.
    pub debut: Images,
    pub fin: Images,
    pub texte: String,
}

/// Adresse et modèle de services connus.
pub const SERVICES: [(&str, &str, &str); 2] = [
    ("Groq", "https://api.groq.com/openai/v1", "whisper-large-v3-turbo"),
    // shortcut: OpenAI retire ce modèle le 26 février 2027 et n'annonce pas de remplaçant avec le moment des phrases.
    ("OpenAI", "https://api.openai.com/v1", "whisper-1"),
];

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    pub en_ligne: bool,
    pub adresse: String,
    pub modele: String,
    pub cle: String,
}

impl Default for Reglages {
    fn default() -> Self {
        let (_, adresse, modele) = SERVICES[0];
        Self { en_ligne: false, adresse: adresse.into(), modele: modele.into(), cle: String::new() }
    }
}

fn dire(e: std::io::Error) -> String {
    e.to_string()
}

/// Le module, avec son dossier : réglages, modèle et fichiers de passage.
#[derive(Clone)]
pub struct Parole {
    dossier: PathBuf,
}

impl Parole {
    pub fn nouveau(dossier: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dossier);
        Self { dossier }
    }

    fn modele(&self) -> PathBuf {
        self.dossier.join("modele.bin")
    }

    pub fn reglages(&self) -> Reglages {
        std::fs::read(self.dossier.join("parole.json")).ok().and_then(|o| serde_json::from_slice(&o).ok()).unwrap_or_default()
    }

    pub fn regler(&self, r: &Reglages) -> Result<(), String> {
        if r.en_ligne {
            r.verifier()?;
        }
        let f = self.dossier.join("parole.json");
        let mut o = std::fs::File::options();
        o.create(true).write(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let texte = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
        o.open(f).and_then(|mut f| f.write_all(texte.as_bytes())).map_err(dire)
    }

    /// Tout est là pour écouter une vidéo.
    pub fn prete(&self, r: &Reglages) -> bool {
        if r.en_ligne { r.verifier().is_ok() } else { self.modele().is_file() }
    }

    /// Octets déjà reçus pendant `installer`.
    pub fn recus(&self) -> u64 {
        std::fs::metadata(self.dossier.join("modele.partiel")).map_or(0, |m| m.len())
    }

    /// Télécharge le modèle. À ne lancer que si la personne l'a demandé.
    pub fn installer(&self, stop: &AtomicBool) -> Result<(), String> {
        if self.modele().is_file() {
            return Ok(());
        }
        let partiel = self.dossier.join("modele.partiel");
        let mut c = curl();
        c.args(["-sSfL", "--max-time", "7200", "-o"]).arg(&partiel).arg(MODELE);
        let r = lancer(c, None, stop).and_then(|_| {
            if empreinte(&partiel).map_err(dire)? != MODELE_SHA256 {
                return Err("Le fichier téléchargé est abîmé. Réessayez.".into());
            }
            std::fs::rename(&partiel, self.modele()).map_err(dire)
        });
        let _ = std::fs::remove_file(&partiel);
        r
    }

    /// Écoute un fichier en entier. Peut durer aussi longtemps que la vidéo sur un petit PC.
    pub fn ecouter(&self, fichier: &Path, stop: &AtomicBool) -> Result<Vec<Phrase>, String> {
        let r = self.reglages();
        if !self.prete(&r) {
            return Err("La compréhension de la parole n'est pas encore installée.".into());
        }
        // Un dossier à soi : Studio et un agent peuvent écouter en même temps.
        let passage = Passage(self.dossier.join(format!("passage-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], "")));
        std::fs::create_dir_all(&passage.0).map_err(dire)?;
        let mut c = media::commande_de_fond("ffmpeg").map_err(|e| e.to_string())?;
        c.args(["-v", "error", "-y", "-i"]).arg(fichier).args(["-map", "0:a:0", "-ac", "1", "-ar", "16000"]);
        if r.en_ligne {
            c.args(["-c:a", "libmp3lame", "-b:a", "48k"]).arg(passage.0.join("son.mp3"));
            lancer(c, None, stop)?;
            envoyer(&passage.0, &r, stop)
        } else {
            c.arg(passage.0.join("son.wav"));
            lancer(c, None, stop)?;
            self.ecouter_ici(&passage.0, stop)
        }
    }

    fn ecouter_ici(&self, passage: &Path, stop: &AtomicBool) -> Result<Vec<Phrase>, String> {
        let coeurs = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
        let mut c = media::commande_de_fond("whisper/whisper-cli").map_err(|e| e.to_string())?;
        // Chemins relatifs : un nom d'utilisateur avec un accent ne gêne pas.
        c.current_dir(passage).args(["-m", "../modele.bin", "-f", "son.wav", "-l", "auto", "-sns", "-np", "-oj", "-of", "texte", "-t", &coeurs.to_string()]);
        lancer(c, None, stop)?;
        #[derive(Deserialize)]
        struct Sortie {
            transcription: Vec<Morceau>,
        }
        #[derive(Deserialize)]
        struct Morceau {
            offsets: Offsets,
            text: String,
        }
        #[derive(Deserialize)]
        struct Offsets {
            from: f64,
            to: f64,
        }
        let octets = std::fs::read(passage.join("texte.json")).map_err(dire)?;
        let s: Sortie = serde_json::from_str(&String::from_utf8_lossy(&octets)).map_err(|e| e.to_string())?;
        Ok(phrases(s.transcription.into_iter().map(|m| (m.offsets.from / 1000.0, m.offsets.to / 1000.0, m.text))))
    }
}

struct Passage(PathBuf);
impl Drop for Passage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn phrases(v: impl Iterator<Item = (f64, f64, String)>) -> Vec<Phrase> {
    let image = |s: f64| (s.max(0.0) * f64::from(projet::IMAGES_PAR_SECONDE)).round() as Images;
    v.map(|(d, f, t)| Phrase { debut: image(d), fin: image(f), texte: t.trim().to_owned() })
        .filter(|p| p.fin > p.debut && !p.texte.is_empty())
        .collect()
}

impl Reglages {
    fn verifier(&self) -> Result<(), String> {
        let ici = ["http://localhost", "http://127.0.0.1"].iter().any(|d| {
            self.adresse.strip_prefix(d).is_some_and(|r| r.is_empty() || r.starts_with([':', '/']))
        });
        if !ici && !self.adresse.starts_with("https://") || !self.adresse.chars().all(|c| c.is_ascii_graphic()) {
            return Err("L'adresse du service doit commencer par https://".into());
        }
        if self.modele.trim().is_empty() {
            return Err("Il manque le nom du modèle.".into());
        }
        if self.cle.is_empty() && !ici {
            return Err("Il manque la clé API.".into());
        }
        // Écrite dans la configuration de curl : rien ne doit pouvoir en sortir.
        if !self.cle.chars().all(|c| c.is_ascii_graphic() && c != '"' && c != '\\') {
            return Err("Cette clé contient un caractère inattendu. Recopiez-la sans espace.".into());
        }
        Ok(())
    }
}

/// Envoie `son.mp3` au service.
fn envoyer(passage: &Path, r: &Reglages, stop: &AtomicBool) -> Result<Vec<Phrase>, String> {
    r.verifier()?;
    if std::fs::metadata(passage.join("son.mp3")).map_err(dire)?.len() > ENVOI_MAX {
        return Err("Cette vidéo est trop longue pour le service en ligne (une heure environ). Utilisez l'écoute sur ce PC.".into());
    }
    let mut c = curl();
    c.current_dir(passage).args(["-sS", "--fail-with-body", "--max-time", "1800", "--config", "-", "-F", "file=@son.mp3"]);
    c.arg("--form-string").arg(format!("model={}", r.modele.trim()));
    c.args(["--form-string", "response_format=verbose_json", "--form-string", "timestamp_granularities[]=segment"]);
    c.arg("--url").arg(format!("{}/audio/transcriptions", r.adresse.trim_end_matches('/')));
    // La clé passe par l'entrée : les arguments d'une commande sont visibles de tout le PC.
    let secret = if r.cle.is_empty() { String::new() } else { format!("header = \"Authorization: Bearer {}\"\n", r.cle) };
    let reponse = lancer(c, Some(&secret), stop)?;
    #[derive(Deserialize)]
    struct Sortie {
        segments: Vec<Segment>,
    }
    #[derive(Deserialize)]
    struct Segment {
        start: f64,
        end: f64,
        text: String,
    }
    let s: Sortie = serde_json::from_slice(&reponse).map_err(|_| "Ce service n'a pas donné le moment des phrases. Essayez un autre modèle.")?;
    Ok(phrases(s.segments.into_iter().map(|s| (s.start, s.end, s.text))))
}

/// Coupe les longues phrases en morceaux lisibles, en partageant leur durée selon leur longueur.
fn decouper(p: &Phrase) -> Vec<Phrase> {
    let mut morceaux: Vec<String> = vec![];
    for mot in p.texte.split_whitespace() {
        match morceaux.last_mut() {
            Some(m) if m.chars().count() + mot.chars().count() < LETTRES => {
                m.push(' ');
                m.push_str(mot);
            }
            _ => morceaux.push(mot.to_owned()),
        }
    }
    let total: usize = morceaux.iter().map(|m| m.chars().count()).sum();
    let place = |fait: usize| p.debut + (u64::from(p.fin - p.debut) * fait as u64 / total.max(1) as u64) as Images;
    let mut fait = 0;
    morceaux.into_iter().map(|texte| {
        let debut = place(fait);
        fait += texte.chars().count();
        Phrase { debut, fin: place(fait), texte }
    }).collect()
}

/// Place ce qui est dit dans un film déjà coupé et déplacé.
pub fn sous_titres(p: &Projet, dit: &[(Id, Vec<Phrase>)]) -> Vec<SousTitre> {
    let mut v = vec![];
    for (place, c) in p.clips_places() {
        let Some((_, phrases)) = dit.iter().find(|(m, _)| *m == c.media) else { continue };
        for s in phrases.iter().flat_map(decouper) {
            let (a, b) = (s.debut.max(c.depuis), s.fin.min(c.depuis + c.couvre()));
            // Du fichier au film : un clip accéléré se lit plus vite.
            let [a, b] = [a, b].map(|t| c.du_film(i64::from(t) - i64::from(c.depuis)).max(0) as Images);
            // Un bout de mot au bord d'une coupe ne se lirait pas.
            if b >= a + 2 * projet::DUREE_MIN {
                v.push(SousTitre { debut: place + a, duree: b - a, texte: s.texte });
            }
        }
    }
    v
}

/// Celui du système, et nul autre.
pub fn curl() -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let racine = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let mut c = Command::new(PathBuf::from(racine).join("System32").join("curl.exe"));
        c.creation_flags(0x0800_0000);
        c
    }
    #[cfg(not(windows))]
    Command::new("curl")
}

/// Lance un programme et rend ce qu'il écrit. `stop` l'interrompt.
pub fn lancer(mut c: Command, entree: Option<&str>, stop: &AtomicBool) -> Result<Vec<u8>, String> {
    let nom = Path::new(c.get_program()).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    c.stdin(if entree.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut e = c.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("Il manque le programme « {nom} » sur ce PC."),
        _ => format!("{nom} : {e}"),
    })?;
    if let (Some(t), Some(mut s)) = (entree, e.stdin.take()) {
        s.write_all(t.as_bytes()).map_err(dire)?;
    }
    // Lues à part : un programme bavard ne se bloque pas.
    let lire = |mut f: Box<dyn Read + Send>| std::thread::spawn(move || {
        let mut v = vec![];
        let _ = f.read_to_end(&mut v);
        v
    });
    let sortie = lire(Box::new(e.stdout.take().expect("demandée")));
    let erreurs = lire(Box::new(e.stderr.take().expect("demandées")));
    let etat = loop {
        if stop.load(Ordering::Relaxed) {
            let _ = e.kill();
            let _ = e.wait();
            return Err("Arrêté.".into());
        }
        match e.try_wait().map_err(dire)? {
            Some(s) => break s,
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    let (sortie, erreurs) = (sortie.join().unwrap_or_default(), erreurs.join().unwrap_or_default());
    if etat.success() {
        return Ok(sortie);
    }
    let detail = String::from_utf8_lossy(if sortie.is_empty() { &erreurs } else { &sortie }).trim().chars().take(400).collect::<String>();
    Err(format!("{nom} n'a pas réussi : {detail}"))
}

/// SHA-256 d'un fichier.
pub fn empreinte(f: &Path) -> std::io::Result<String> {
    let (mut f, mut h, mut tampon) = (std::fs::File::open(f)?, Sha256::new(), vec![0; 1 << 16]);
    loop {
        let n = f.read(&mut tampon)?;
        if n == 0 {
            return Ok(h.finalize().iter().map(|o| format!("{o:02x}")).collect());
        }
        h.update(&tampon[..n]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::{Action, Format, Genre};
    use std::net::TcpListener;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("studio-parole-{nom}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn phrase(debut: Images, fin: Images, texte: &str) -> Phrase {
        Phrase { debut, fin, texte: texte.into() }
    }

    #[test]
    fn les_sous_titres_suivent_les_coupes() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree: 300, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        let droite = p.appliquer(Action::Couper { image: 100, id: None }).unwrap().unwrap();
        p.appliquer(Action::DeplacerClip { id: droite, rang: 0 }).unwrap();
        let dit = [(p.medias[0].id, vec![phrase(10, 60, "Bonjour"), phrase(95, 150, "à cheval"), phrase(200, 240, "la fin")])];
        let v: Vec<_> = sous_titres(&p, &dit).into_iter().map(|s| (s.debut, s.duree, s.texte)).collect();
        // Le bout de 5 images avant la coupe est trop court pour être lu.
        assert_eq!(v, [(0, 50, "à cheval".into()), (100, 40, "la fin".into()), (210, 50, "Bonjour".into())]);
        p.appliquer(Action::AjouterSousTitres { titres: sous_titres(&p, &dit) }).unwrap();
        assert_eq!(p.titres.len(), 3);
    }

    #[test]
    fn une_longue_phrase_se_partage_sans_trou() {
        let v = decouper(&phrase(0, 300, &"été chaud ".repeat(20)));
        assert!(v.len() > 2 && v.iter().all(|m| m.texte.chars().count() <= LETTRES));
        assert!(v[0].debut == 0 && v.last().unwrap().fin == 300 && v.windows(2).all(|w| w[0].fin == w[1].debut));
        assert!(decouper(&phrase(0, 9, "  ")).is_empty());
    }

    #[test]
    fn le_service_recoit_le_son_et_la_cle_et_rend_des_phrases() {
        let d = dossier("service");
        std::fs::write(d.join("son.mp3"), b"SON-MP3").unwrap();
        let serveur = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = format!("http://{}/v1/", serveur.local_addr().unwrap());
        let recu = std::thread::spawn(move || {
            let (mut c, _) = serveur.accept().unwrap();
            c.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
            let (mut tout, mut t) = (vec![], [0; 4096]);
            while !String::from_utf8_lossy(&tout).ends_with("--\r\n") {
                let n = c.read(&mut t).unwrap();
                assert!(n > 0);
                tout.extend_from_slice(&t[..n]);
            }
            let corps = r#"{"text":"x","segments":[{"id":0,"start":1.0,"end":2.5,"text":" Salut "},{"id":1,"start":3,"end":3,"text":"vide"}]}"#;
            write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}", corps.len()).unwrap();
            String::from_utf8_lossy(&tout).into_owned()
        });
        let r = Reglages { en_ligne: true, adresse, modele: "m".into(), cle: "cle-123".into() };
        assert_eq!(envoyer(&d, &r, &AtomicBool::new(false)).unwrap(), [phrase(30, 75, "Salut")]);
        let recu = recu.join().unwrap();
        assert!(recu.starts_with("POST /v1/audio/transcriptions "), "{recu}");
        for attendu in ["Authorization: Bearer cle-123", "SON-MP3", "verbose_json"] {
            assert!(recu.contains(attendu), "{attendu} absent de {recu}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn les_mauvais_reglages_sont_refuses_et_la_cle_reste_privee() {
        let d = dossier("reglages");
        let p = Parole::nouveau(d.clone());
        assert!(p.reglages() == Reglages::default() && !p.prete(&p.reglages()));
        let bon = Reglages { en_ligne: true, cle: "abc".into(), ..Default::default() };
        p.regler(&bon).unwrap();
        assert!(p.reglages() == bon && p.prete(&bon));
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(d.join("parole.json")).unwrap().permissions()) & 0o777, 0o600);
        for (adresse, cle) in [("http://exemple.fr", "abc"), ("http://localhost.exemple.fr", "abc"), ("https://a b", "abc"), ("https://a", ""), ("https://a", "a\"\nurl=x")] {
            let r = Reglages { adresse: adresse.into(), cle: cle.into(), ..bon.clone() };
            assert!(p.regler(&r).is_err(), "{adresse} {cle}");
        }
        assert!(p.reglages() == bon, "un refus ne change rien");
        std::fs::remove_dir_all(d).unwrap();
    }
}
