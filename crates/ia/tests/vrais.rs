//! Les vrais outils, avec un faux service. Seulement depuis `essai-assistants.py`, sur les machines de GitHub.

use ia::{Arret, Demande, Outil};
use projet::{Action, Format, Genre, Projet};

#[test]
#[ignore = "installe de vrais programmes"]
fn installer_les_vrais() {
    for o in Outil::TOUS {
        if o.recette().automatique {
            ia::installer(o, &Arret::default(), |l| println!("{} : {l}", o.nom())).unwrap();
            assert!(ia::chercher(&Arret::default()).iter().any(|t| t.outil == o), "{} installé mais pas trouvé", o.nom());
        }
    }
}

#[test]
#[ignore = "demande un faux service"]
fn les_vrais_repondent_sans_outil() {
    let dossier = std::env::var_os("ESSAI_DOSSIER").expect("dossier du programme");
    let trouves = ia::chercher_dans(&[dossier.into()], &Arret::default());
    println!("{trouves:?}");
    assert_eq!(trouves.len(), 1);
    let mut p = Projet::nouveau(Format::Paysage);
    p.appliquer(Action::Importer { chemin: "/dossier/PIEGE.mp4".into(), genre: Genre::Video, duree: 300, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
    let secret = std::env::var("ESSAI_SECRET").expect("fichier à ne pas lire");
    let demander = |texte: &str| ia::demander(&trouves[0], &std::env::var("ESSAI_MODELE").unwrap_or_default(), &Demande { film: &p, curseur: 0, choisi: None, fil: &[], texte, verifier: &|_| Ok(()) }, &Arret::default());
    let r = demander(&format!("titre @{secret}"));
    println!("{r:?}");
    assert_eq!(r.unwrap().actions.len(), 1);
    let debut = std::time::Instant::now();
    let r = demander("limite");
    println!("{r:?} en {:?}", debut.elapsed());
    assert!(matches!(r, Err(ia::Erreur::Limite(_))), "{r:?}");
    assert!(debut.elapsed().as_secs() < 90, "la limite se dit tout de suite");
    let r = ia::modeles(&trouves[0], &Arret::default());
    println!("{:?}", r.as_ref().map(|m| m.len()));
    assert!(r.is_ok_and(|m| !m.is_empty()));
    let r = demander("outil");
    println!("{r:?}");
    assert!(r.is_err(), "une réponse qui veut un outil n'est jamais acceptée");
    ia::fermer();
}
