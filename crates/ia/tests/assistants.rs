//! Le chemin complet avec un faux programme : trouver, verrouiller, demander, vérifier, arrêter.

use ia::{Arret, Demande, Erreur, Outil, Reponse, Trouve};
use projet::{Action, Format, Genre, Projet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Un dossier qui contient le faux programme sous les deux noms.
fn installer(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("studio-ia-essai-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for n in ["claude", "opencode"] {
        let f = d.join(format!("{n}{}", std::env::consts::EXE_SUFFIX));
        #[cfg(unix)]
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_faux-assistant"), f).unwrap();
        #[cfg(not(unix))]
        std::fs::copy(env!("CARGO_BIN_EXE_faux-assistant"), f).map(drop).unwrap();
    }
    d
}

fn film() -> Projet {
    let mut p = Projet::nouveau(Format::Paysage);
    p.appliquer(Action::Importer { chemin: "/secret/plage.mp4".into(), genre: Genre::Video, duree: 300, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
    p
}

/// Le premier plugin est refusé : l'assistant doit le corriger.
fn verifier(plugin: &str) -> Result<(), String> {
    if plugin.contains("\"bon\"") { Ok(()) } else { Err("identifiant".into()) }
}

fn modele(t: &Trouve) -> &'static str {
    if t.outil == Outil::OpenCode { "essai/opus" } else { "" }
}

fn demander(t: &Trouve, texte: &str) -> Result<Reponse, Erreur> {
    ia::demander(t, modele(t), &Demande { film: &film(), curseur: 0, choisi: None, fil: &[], texte, verifier: &verifier }, &Arret::default())
}

#[test]
fn les_deux_assistants_repondent_verrouilles() {
    let d = installer("tous");
    let trouves = ia::chercher_dans(&[d.join("absent"), d.clone()], &Arret::default());
    assert_eq!(trouves.iter().map(|t| (t.outil, t.majeure, t.connecte)).collect::<Vec<_>>(), [(Outil::ClaudeCode, 2, Some(true)), (Outil::OpenCode, 1, None)]);
    for t in &trouves {
        let r = demander(t, "titre").unwrap();
        assert_eq!((r.message.as_str(), r.actions.len()), ("Voilà", 1));
        assert_eq!(ia::resoudre(&film(), &r.actions).unwrap().1.titres[0].texte, "Salut");
        assert!(demander(t, "relance").is_ok(), "la seconde réponse est bonne");
        assert!(matches!(demander(t, "entete"), Err(Erreur::Autre(_))), "importer trois fois : refusé");
        assert!(demander(t, "plugin").unwrap().plugin.unwrap().contains("bon"), "corrigé avec la raison du refus");
        assert!(ia::modeles(t, &Arret::default()).unwrap().iter().any(|m| m.nom.contains("Opus")));
        assert_eq!(demander(t, "outil"), Err(Erreur::PasVerrouille));
        assert_eq!(demander(t, "connecte"), Err(Erreur::PasConnecte));
    }
    ia::arreter_serveur(&trouves[1].programme);
    let _ = std::fs::remove_dir_all(d);
}

/// opencode 1 réessaie pendant des heures sans rien dire : son journal suffit à le savoir.
#[test]
fn une_limite_atteinte_se_dit_tout_de_suite() {
    let d = installer("limite");
    let debut = Instant::now();
    for t in ia::chercher_dans(&[d.clone()], &Arret::default()).iter().filter(|t| t.outil == Outil::OpenCode) {
        assert_eq!(demander(t, "limite"), Err(Erreur::Limite("Free usage limit reached.".into())));
        ia::arreter_serveur(&t.programme);
    }
    assert!(debut.elapsed() < Duration::from_secs(30), "{:?}", debut.elapsed());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn arreter_tue_aussi_les_enfants() {
    let d = installer("arret");
    let temoin = d.join("temoin");
    let t = ia::chercher_dans(&[d.clone()], &Arret::default()).remove(0);
    let arret = Arret::default();
    let debut = Instant::now();
    std::thread::scope(|s| {
        let fil = s.spawn(|| ia::demander(&t, "", &Demande { film: &film(), curseur: 0, choisi: None, fil: &[], texte: "dors", verifier: &verifier }, &arret));
        while !std::fs::read_to_string(&temoin).is_ok_and(|t| !t.is_empty()) {
            assert!(debut.elapsed() < Duration::from_secs(20), "le faux programme n'a pas démarré");
            std::thread::sleep(Duration::from_millis(20));
        }
        arret.arreter();
        assert_eq!(fil.join().unwrap(), Err(Erreur::Arrete));
    });
    assert!(debut.elapsed() < Duration::from_secs(30), "l'arrêt n'a pas attendu la fin du sommeil");
    // Tué puis relevé par le système : il disparaît, ou reste un mort que personne n'a encore relevé.
    #[cfg(target_os = "linux")]
    {
        let pid = std::fs::read_to_string(&temoin).unwrap();
        let mort = || std::fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |s| s.rsplit(')').next().is_some_and(|r| r.trim().starts_with('Z')));
        while !mort() {
            assert!(debut.elapsed() < Duration::from_secs(30), "l'enfant vit encore");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

/// Avec un agent mal verrouillé, la demande ne part pas.
#[test]
fn opencode_sans_verrou_ne_recoit_rien() {
    let d = installer("ouvert");
    std::fs::write(d.join("ouvert"), "").unwrap();
    let t = ia::chercher_dans(&[d.clone()], &Arret::default()).remove(1);
    assert_eq!(demander(&t, "titre"), Err(Erreur::PasVerrouille));
    assert!(!d.join("recus").exists(), "rien n'a été envoyé");
    ia::arreter_serveur(&t.programme);
    let _ = std::fs::remove_dir_all(d);
}

/// Arrêter une demande laisse le serveur, qui sert à la suivante. Studio qui se ferme le tue.
/// Seul essai à fermer pour de bon : les autres tournent dans le même programme, d'où son nom à part.
#[test]
#[ignore = "ferme tout le module : lancé seul par le test suivant"]
fn fermeture_a_part() {
    let d = installer("fermeture");
    let t = ia::chercher_dans(&[d.clone()], &Arret::default()).remove(1);
    let arret = Arret::default();
    let pid = || std::fs::read_to_string(d.join("serveur")).unwrap();
    std::thread::scope(|s| {
        let fil = s.spawn(|| ia::demander(&t, "essai/opus", &Demande { film: &film(), curseur: 0, choisi: None, fil: &[], texte: "dors", verifier: &verifier }, &arret));
        let debut = Instant::now();
        while !d.join("recus").exists() {
            assert!(debut.elapsed() < Duration::from_secs(20), "la demande n'est pas partie");
            std::thread::sleep(Duration::from_millis(20));
        }
        arret.arreter();
        assert_eq!(fil.join().unwrap(), Err(Erreur::Arrete));
    });
    let premier = pid();
    assert!(demander(&t, "titre").is_ok());
    assert_eq!(pid(), premier, "le même serveur ressert");
    ia::fermer();
    #[cfg(target_os = "linux")]
    assert!(!std::path::Path::new(&format!("/proc/{premier}")).exists(), "le serveur vit encore");
    assert_eq!(demander(&t, "titre"), Err(Erreur::Arrete), "rien ne redémarre");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn fermer_studio_arrete_son_serveur() {
    let r = std::process::Command::new(std::env::current_exe().unwrap()).args(["fermeture_a_part", "--exact", "--ignored"]).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout));
}
