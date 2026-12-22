//! Les mêmes actions que l'interface, en ligne de commande.

use projet::{Format, Projet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

const AIDE: &str = "\
studio-cli nouveau  <projet.json> [vertical]
studio-cli importer <projet.json> <fichier>...
studio-cli faire    <projet.json> <action en JSON>...
studio-cli exporter <projet.json> <video.mp4>
studio-cli infos    <fichier>
studio-cli copie    <fichier> <copie.mp4>";

type Resultat<T> = Result<T, Box<dyn std::error::Error>>;

fn ouvrir(f: &Path) -> Resultat<Projet> {
    Ok(Projet::lire(&std::fs::read_to_string(f)?)?)
}

fn main() -> Resultat<()> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [commande, fichier, reste @ ..] = args.as_slice() else { return Err(AIDE.into()) };
    match (commande.to_str(), reste) {
        (Some("nouveau"), _) => {
            let vertical = reste.first().is_some_and(|r| r.as_os_str() == "vertical");
            let p = Projet::nouveau(if vertical { Format::Portrait } else { Format::Paysage });
            std::fs::write(fichier, p.ecrire())?;
        }
        (Some("importer" | "faire"), [_, ..]) => {
            let mut p = ouvrir(fichier)?;
            for r in reste {
                let action = if commande.as_os_str() == "importer" {
                    film::importer(&std::path::absolute(r)?)?
                } else {
                    serde_json::from_str(r.to_str().ok_or("action illisible")?)?
                };
                if let Some(id) = p.appliquer(action)? {
                    println!("{id}");
                }
            }
            std::fs::write(fichier, p.ecrire())?;
        }
        (Some("exporter"), [sortie]) => {
            let p = ouvrir(fichier)?;
            let (taille, images, debut) = (p.format.taille_export(), p.duree(), std::time::Instant::now());
            film::exporter(p, taille, sortie, &film::Suivi::default())?;
            println!("{images} images en {:.1} s", debut.elapsed().as_secs_f64());
        }
        (Some("infos"), []) => {
            let i = media::sonder(fichier)?;
            let vignettes = if i.video { media::vignettes(fichier)?.len() } else { 0 };
            let forces = if i.son { media::volumes(fichier)? } else { vec![] };
            let fort = forces.iter().copied().fold(0.0, f32::max);
            println!("{i:?} vignettes={vignettes} volumes={} fort={fort:.2}", forces.len());
        }
        (Some("copie"), [copie]) => media::copie_legere(fichier, copie, &AtomicBool::new(false))?,
        _ => return Err(AIDE.into()),
    }
    Ok(())
}
