//! Installer et connecter un assistant par sa méthode officielle. Les commandes sont écrites ici en entier :
//! rien de variable n'y entre, et elles ne partent qu'après un clic.

use crate::processus::{Arret, executer};
use crate::{Erreur, Outil, Trouve};
use std::process::Command;
use std::time::Duration;

/// Une connexion lente met longtemps à recevoir 350 Mo.
const DELAI: Duration = Duration::from_secs(45 * 60);

/// Ce que la documentation de l'outil demande de lancer.
pub struct Recette {
    pub commande: &'static str,
    /// D'où vient le programme, montré avant de le lancer.
    pub source: &'static str,
    /// Studio peut la lancer lui-même.
    pub automatique: bool,
}

impl Outil {
    pub fn recette(self) -> Recette {
        let (commande, source, automatique) = match (self, cfg!(windows)) {
            (Self::ClaudeCode, true) => ("irm https://claude.ai/install.ps1 | iex", "claude.ai", true),
            (Self::ClaudeCode, false) => ("curl -fsSL https://claude.ai/install.sh | bash", "claude.ai", true),
            // Sous Windows, opencode n'a pas d'installateur : npm, ou un zip à ranger soi-même.
            (Self::OpenCode, true) => ("npm install -g opencode-ai", "opencode.ai", false),
            (Self::OpenCode, false) => ("curl -fsSL https://opencode.ai/v2/install | bash", "opencode.ai", true),
        };
        Recette { commande, source, automatique }
    }
}

/// Lance l'installateur officiel. `avance` reçoit ses lignes ; il faut ensuite chercher l'outil pour savoir s'il est là.
pub fn installer(outil: Outil, arret: &Arret, avance: impl FnMut(&str)) -> Result<(), Erreur> {
    let r = outil.recette();
    if !r.automatique {
        return Err(Erreur::Autre("Studio ne peut pas installer cet assistant tout seul sur ce PC.".into()));
    }
    lancer(interprete(r.commande), arret, avance)
}

#[cfg(windows)]
fn interprete(commande: &'static str) -> Command {
    let mut c = Command::new(crate::systeme(r"WindowsPowerShell\v1.0\powershell.exe"));
    // Lancé depuis un PowerShell plus récent, celui de Windows hériterait de modules qu'il ne sait pas lire.
    c.args(["-NoProfile", "-NonInteractive", "-Command", commande]).env_remove("PSModulePath");
    c
}

#[cfg(not(windows))]
fn interprete(commande: &'static str) -> Command {
    let mut c = Command::new("bash");
    // Sans pipefail, un téléchargement raté passerait pour une réussite.
    c.args(["-o", "pipefail", "-c", commande]);
    c
}

fn lancer(c: Command, arret: &Arret, mut avance: impl FnMut(&str)) -> Result<(), Erreur> {
    let rate = "L'installation n'a pas réussi. Vérifiez Internet et la place sur le disque, puis réessayez.";
    let (reussi, erreurs) = executer(c, "", DELAI, arret, |l| {
        let l = propre(l);
        if !l.is_empty() {
            avance(&l);
        }
        Ok(())
    }).map_err(|e| if e == Erreur::Arrete { e } else { Erreur::Autre(rate.into()) })?;
    if reussi {
        return Ok(());
    }
    erreurs.lines().map(propre).filter(|l| !l.is_empty()).for_each(|l| avance(&l));
    Err(Erreur::Autre(rate.into()))
}

/// La ligne sans ses couleurs, et seulement son dernier état quand elle se réécrit.
fn propre(l: &str) -> String {
    let (mut t, mut code) = (String::new(), false);
    for c in l.rsplit('\r').next().unwrap_or_default().chars() {
        match c {
            '\u{1b}' => code = true,
            _ if code => code = !c.is_ascii_alphabetic(),
            c if c.is_control() => {}
            c => t.push(c),
        }
    }
    t.trim().chars().take(120).collect()
}

/// Ouvre la connexion de l'outil dans sa propre fenêtre : ce qui s'y tape ne passe jamais par Studio.
/// Rend la commande à taper soi-même si aucune fenêtre ne s'ouvre.
pub fn connecter(t: &Trouve) -> Result<(), String> {
    let a_la_main = || format!("{} auth login", t.programme.display());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let mut c = Command::new(&t.programme);
        // Une console à elle : Studio n'en a pas.
        c.args(["auth", "login"]).creation_flags(0x10);
        attendre(c).ok_or_else(a_la_main)
    }
    #[cfg(not(windows))]
    {
        const FENETRES: [(&str, &str); 7] = [
            ("x-terminal-emulator", "-e"), ("gnome-terminal", "--"), ("ptyxis", "--"), ("kgx", "--"),
            ("konsole", "-e"), ("xfce4-terminal", "-x"), ("xterm", "-e"),
        ];
        FENETRES.into_iter().find_map(|(f, avant)| {
            let mut c = Command::new(f);
            c.arg(avant).arg(&t.programme).args(["auth", "login"]);
            attendre(c)
        }).ok_or_else(a_la_main)
    }
}

/// Lance sans attendre ; un fil s'occupe de la fin, pour ne rien laisser traîner.
fn attendre(mut c: Command) -> Option<()> {
    let mut enfant = c.current_dir(std::env::temp_dir()).spawn().ok()?;
    std::thread::spawn(move || enfant.wait());
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_commandes_viennent_des_sites_officiels_sans_droits_en_plus() {
        for o in Outil::TOUS {
            let r = o.recette();
            assert!(!r.commande.contains("sudo") && !r.commande.contains("http:"), "{}", r.commande);
            assert!(!r.automatique || r.commande.contains(&format!(" https://{}/", r.source)), "{}", r.commande);
        }
        assert_eq!(propre("vieux\r\u{1b}[0;2mInstalling\u{1b}[0m opencode"), "Installing opencode");
    }

    #[cfg(unix)]
    #[test]
    fn une_installation_montre_ses_lignes_et_dit_ses_echecs() {
        let mut lignes = vec![];
        let r = lancer(interprete("echo un; echo; printf '\\033[1mdeux\\033[0m\\n'"), &Arret::default(), |l| lignes.push(l.to_owned()));
        assert_eq!((r, lignes), (Ok(()), vec!["un".to_owned(), "deux".into()]));
        assert!(matches!(lancer(interprete("false | cat"), &Arret::default(), |_| {}), Err(Erreur::Autre(_))), "un téléchargement raté se voit");
        let arret = Arret::default();
        std::thread::scope(|s| {
            let (pret, attend) = std::sync::mpsc::channel();
            let fil = s.spawn({
                let arret = &arret;
                move || lancer(interprete("echo prêt; sleep 60"), arret, |_| pret.send(()).unwrap())
            });
            attend.recv().unwrap();
            arret.arreter();
            assert_eq!(fil.join().unwrap(), Err(Erreur::Arrete));
        });
    }
}
