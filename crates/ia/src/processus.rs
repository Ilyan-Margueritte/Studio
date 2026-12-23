//! Lance un programme sans fenêtre, lit ses lignes au fur et à mesure, et sait l'arrêter avec ses enfants.

use crate::Erreur;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

const SORTIE_MAX: usize = 8_000_000;
const ERREURS_MAX: usize = 64_000;

/// Arrête le programme en cours, depuis n'importe où.
#[derive(Default)]
pub struct Arret(Mutex<(bool, Option<u32>)>);

impl Arret {
    pub fn arreter(&self) {
        let mut a = self.0.lock().expect("jamais empoisonné");
        a.0 = true;
        // Le verrou reste pris : ce numéro est encore celui de notre programme.
        if let Some(pid) = a.1 {
            tuer(pid);
        }
    }

    pub fn demande(&self) -> bool {
        self.0.lock().expect("jamais empoisonné").0
    }
}

/// Sans fenêtre noire sous Windows ; dans son propre groupe ailleurs, pour arrêter aussi ses enfants.
pub(crate) fn discret(c: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        c.creation_flags(0x0800_0000);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        c.process_group(0);
    }
}

pub(crate) fn tuer(pid: u32) {
    #[cfg(windows)]
    let mut c = {
        let mut c = Command::new(crate::systeme("taskkill.exe"));
        c.args(["/PID", &pid.to_string(), "/T", "/F"]);
        c
    };
    #[cfg(not(windows))]
    let mut c = {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", &format!("kill -KILL -{pid}")]);
        c
    };
    discret(&mut c);
    let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Tue le programme si on part avant sa fin.
struct EnCours<'a> {
    enfant: Child,
    arret: &'a Arret,
}

impl EnCours<'_> {
    fn fini(&mut self) -> Option<bool> {
        let mut a = self.arret.0.lock().expect("jamais empoisonné");
        let etat = self.enfant.try_wait().ok().flatten()?;
        a.1 = None;
        Some(etat.success())
    }
}

impl Drop for EnCours<'_> {
    fn drop(&mut self) {
        let mut a = self.arret.0.lock().expect("jamais empoisonné");
        if let Some(pid) = a.1.take() {
            tuer(pid);
            let _ = self.enfant.kill();
            let _ = self.enfant.wait();
        }
    }
}

/// `ligne` reçoit chaque ligne de sortie, et peut tout arrêter. Rend la réussite et les messages d'erreur.
pub fn executer(c: Command, entree: &str, delai: Duration, arret: &Arret, ligne: impl FnMut(&str) -> Result<(), Erreur>) -> Result<(bool, String), Erreur> {
    executer_en_ecoutant(c, entree, delai, arret, ligne, |_| None)
}

/// Comme `executer`. `grave` lit aussi chaque message d'erreur dès qu'il arrive : s'il en rend une, tout s'arrête.
pub fn executer_en_ecoutant(mut c: Command, entree: &str, delai: Duration, arret: &Arret, mut ligne: impl FnMut(&str) -> Result<(), Erreur>, mut grave: impl FnMut(&str) -> Option<Erreur> + Send + 'static) -> Result<(bool, String), Erreur> {
    discret(&mut c);
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut p = {
        let mut a = arret.0.lock().expect("jamais empoisonné");
        if a.0 {
            return Err(Erreur::Arrete);
        }
        let enfant = c.spawn().map_err(|e| Erreur::Autre(format!("L'assistant ne démarre pas ({e}).")))?;
        a.1 = Some(enfant.id());
        EnCours { enfant, arret }
    };
    let (mut vers, sortie, erreurs) = (p.enfant.stdin.take(), p.enfant.stdout.take(), p.enfant.stderr.take());
    let entree = entree.to_owned();
    // À part : un programme qui écrit avant d'avoir tout lu ne se bloque pas.
    std::thread::spawn(move || vers.take().map(|mut v| v.write_all(entree.as_bytes())));
    let arretee: Arc<Mutex<Option<Erreur>>> = Arc::default();
    let trouvee = arretee.clone();
    let erreurs = std::thread::spawn(move || {
        let (mut t, mut l) = (String::new(), vec![]);
        let Some(e) = erreurs else { return t };
        let mut lues = BufReader::new(e);
        while lues.by_ref().take(ERREURS_MAX as u64).read_until(b'\n', &mut l).is_ok_and(|n| n > 0) {
            let ligne = String::from_utf8_lossy(&l);
            if let Some(e) = grave(&ligne) {
                trouvee.lock().expect("jamais empoisonné").get_or_insert(e);
            }
            if t.len() < ERREURS_MAX {
                t.push_str(&ligne);
            }
            l.clear();
        }
        t
    });
    let (envoi, lignes) = channel();
    std::thread::spawn(move || {
        let Some(sortie) = sortie else { return };
        let mut lues = BufReader::new(sortie.take(SORTIE_MAX as u64 + 1));
        let (mut l, mut total) = (vec![], 0);
        while lues.read_until(b'\n', &mut l).is_ok_and(|n| n > 0) {
            total += l.len();
            let texte = (total <= SORTIE_MAX).then(|| String::from_utf8_lossy(&l).trim().to_owned());
            if envoi.send(texte).is_err() {
                return;
            }
            l.clear();
        }
    });
    let fin = Instant::now() + delai;
    let mut ouverte = true;
    let reussi = loop {
        if arret.demande() {
            return Err(Erreur::Arrete);
        }
        if let Some(e) = arretee.lock().expect("jamais empoisonné").take() {
            return Err(e);
        }
        if Instant::now() > fin {
            return Err(Erreur::TropLong);
        }
        if !ouverte {
            match p.fini() {
                Some(r) => break r,
                None => std::thread::sleep(Duration::from_millis(30)),
            }
            continue;
        }
        match lignes.recv_timeout(Duration::from_millis(50)) {
            // Le journal dit souvent mieux pourquoi : sa raison passe devant.
            Ok(Some(l)) => ligne(&l).map_err(|e| arretee.lock().expect("jamais empoisonné").take().unwrap_or(e))?,
            Ok(None) => return Err(Erreur::Autre("La réponse de l'assistant est trop longue.".into())),
            Err(RecvTimeoutError::Disconnected) => ouverte = false,
            // Fini, mais un enfant garde la sortie ouverte : on ne l'attend pas.
            Err(RecvTimeoutError::Timeout) => {
                if let Some(r) = p.fini() {
                    while let Ok(Some(l)) = lignes.recv_timeout(Duration::from_millis(100)) {
                        ligne(&l)?;
                    }
                    break r;
                }
            }
        }
    };
    // Fini parce qu'on vient de l'arrêter : ce n'est pas une panne.
    if arret.demande() {
        return Err(Erreur::Arrete);
    }
    // Si un enfant garde aussi les erreurs ouvertes, on s'en passe.
    let limite = Instant::now() + Duration::from_millis(500);
    while !erreurs.is_finished() && Instant::now() < limite {
        std::thread::sleep(Duration::from_millis(10));
    }
    let texte = if erreurs.is_finished() { erreurs.join().unwrap_or_default() } else { String::new() };
    Ok((reussi, texte))
}
