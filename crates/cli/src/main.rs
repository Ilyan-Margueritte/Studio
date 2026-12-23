//! Les mêmes actions que l'interface, en ligne de commande : pour les essais et pour un agent.

use film::Suivi;
use projet::{Action, Format, Projet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const AIDE: &str = "\
Un <film> est un nom montré par « films » (Film 1), ou le chemin d'un fichier .json.
Il peut être ouvert dans Studio en même temps. 30 images = 1 seconde.

studio-cli films
studio-cli nouveau  <film> [vertical]
studio-cli importer <film> <fichier>...
studio-cli photo    <film> <image> <debut>        pose une photo dans un calque Motion
studio-cli bruitages                              les bruitages de Studio : clé, durée en images, usage
studio-cli bruitage <film> <cle> <debut> [hauteur=1.2] [duree=0.8] [force=1] [variante=1]
studio-cli sons-en-ligne <mot>                    sons libres (CC0) à télécharger : nom et durée. Rien n'est envoyé
studio-cli son-en-ligne <film> <nom> <debut>      télécharge ce son et le pose
studio-cli faire    <film> <action en JSON>...    toutes, ou aucune
studio-cli lire     <film>                        le film en JSON
studio-cli voir     <film> <dossier> <image>...   écrit image-000090.png
studio-cli ecouter  <fichier>                     ce qui est dit : debut et fin en images du fichier
studio-cli sous-titres <film>                     écoute les clips et pose les sous-titres
studio-cli parole   installer                     télécharge le modèle (190 Mo), une fois
studio-cli retrouver <film> <numéro> <fichier>    remplace un fichier déplacé, et ses voisins
studio-cli exporter <film> <video.mp4>
studio-cli mesurer  <film> <image>                temps pour redessiner une image
studio-cli infos    <fichier>
studio-cli plugin   verifier <fichier.studioplugin> [film]   relit un plugin et essaie son script. N'installe rien
studio-cli copie    <fichier> <copie.mp4>";

type Resultat<T> = Result<T, Box<dyn std::error::Error>>;

fn film_de(a: &Path) -> PathBuf {
    match (a.extension(), a.to_str()) {
        (Some(e), _) if e == "json" => a.to_owned(),
        (_, Some(nom)) if !nom.contains(['/', '\\']) => partage::chemin(nom),
        _ => a.to_owned(),
    }
}

fn ouvrir(a: &Path) -> Resultat<Projet> {
    let f = film_de(a);
    let json = std::fs::read_to_string(&f).map_err(|e| format!("{} : {e}", f.display()))?;
    Ok(Projet::lire(&json)?)
}

fn agir(film: &Path, actions: Vec<Action>) -> Resultat<()> {
    for id in partage::agir(&film_de(film), actions, Duration::from_secs(10))?.into_iter().flatten() {
        println!("{id}");
    }
    Ok(())
}

fn moment(image: &Path) -> Resultat<projet::Images> {
    Ok(image.to_str().and_then(|d| d.parse().ok()).ok_or("Donnez l'image de début, par exemple 0.")?)
}

fn parole() -> parole::Parole {
    parole::Parole::nouveau(partage::donnees().join("parole"))
}

fn main() {
    if let Err(e) = faire() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

/// Relit un plugin et appelle tout ce qu'il annonce, sur une copie du film. Rien n'est installé ni enregistré.
fn verifier_un_plugin(f: &Path, film: Option<&Path>) -> Resultat<()> {
    let (p, _) = plugins::Magasin::examiner(f)?;
    println!("{} ({})\n{}", p.nom, p.id, p.description);
    p.peut().iter().for_each(|x| println!("- {x}"));
    let film = film.map_or_else(|| Ok(Projet::nouveau(Format::Paysage)), ouvrir)?;
    let choisi = film.calques.first().map(|c| c.id);
    let essayer = |d: &plugins::Demande, v: &plugins::Valeurs| -> Resultat<plugins::Reponse> {
        let debut = std::time::Instant::now();
        let r = plugins::executer(&p, d, ia::decrire(&film, 0, choisi), v).map_err(|e| format!("{d:?} : {e}. {e:?}"))?;
        if !r.actions.is_empty() {
            ia::resoudre(&film, &r.actions).map_err(|e| format!("{d:?} : {e}"))?;
        }
        println!("{d:?} : {} actions, {} morceaux de panneau, {} ms{}", r.actions.len(), r.panneau.len(), debut.elapsed().as_millis(), r.dire.as_ref().map_or(String::new(), |t| format!(", dit « {t} »")));
        Ok(r)
    };
    let mut boutons: Vec<_> = p.boutons.iter().map(|b| b.id.clone()).collect();
    let mut valeurs = plugins::Valeurs::new();
    if p.panneau {
        for c in essayer(&plugins::Demande::Panneau, &valeurs)?.panneau {
            valeurs.extend(c.valeur().map(|(id, v)| (id.to_owned(), v)));
            if let plugins::Composant::Bouton { id, .. } = c {
                boutons.push(id);
            }
        }
    }
    for b in boutons {
        essayer(&plugins::Demande::Clic(b), &valeurs)?;
    }
    for e in &p.evenements {
        essayer(&plugins::Demande::Evenement(*e), &valeurs)?;
    }
    println!("Ce plugin est correct.");
    Ok(())
}

fn faire() -> Resultat<()> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if args.first().is_some_and(|a| a.as_os_str() == "films") {
        for n in partage::films() {
            println!("{n}");
        }
        return Ok(());
    }
    if args.first().is_some_and(|a| a.as_os_str() == "bruitages") {
        for b in &bruitages::TOUS {
            let images = b.fabriquer(Default::default()).len() / bruitages::PAR_IMAGE;
            println!("{:<17} {images:>3}  {} : {}", b.cle, b.nom, b.pour);
        }
        return Ok(());
    }
    let [commande, fichier, reste @ ..] = args.as_slice() else { return Err(AIDE.into()) };
    match (commande.to_str(), reste) {
        (Some("nouveau"), _) => {
            let vertical = reste.first().is_some_and(|r| r.as_os_str() == "vertical");
            let p = Projet::nouveau(if vertical { Format::Portrait } else { Format::Paysage });
            // Jamais par-dessus un film qui existe.
            let mut f = std::fs::File::create_new(film_de(fichier)).map_err(|e| format!("Ce film n'a pas pu être créé : {e}"))?;
            f.write_all(p.ecrire().as_bytes())?;
        }
        (Some("importer"), [_, ..]) => {
            let actions = reste.iter().map(|r| Ok(film::importer(&std::path::absolute(r)?)?)).collect::<Resultat<_>>()?;
            agir(fichier, actions)?;
        }
        (Some("photo"), [image, debut]) => {
            let mut a = film::importer(&std::path::absolute(image)?)?;
            if let Action::Importer { calque, .. } = &mut a {
                *calque = Some(moment(debut)?);
            }
            agir(fichier, vec![a])?;
        }
        (Some("bruitage"), [cle, debut, options @ ..]) => {
            let b = cle.to_str().and_then(bruitages::trouver).ok_or("Ce bruitage n'existe pas. « studio-cli bruitages » donne la liste.")?;
            let mut r = bruitages::Reglages::default();
            for o in options {
                let (nom, v) = o.to_str().and_then(|o| o.split_once('=')).ok_or("Écrivez les réglages ainsi : hauteur=1.2")?;
                match nom {
                    "hauteur" => r.hauteur = v.parse()?,
                    "duree" => r.duree = v.parse()?,
                    "force" => r.force = v.parse()?,
                    "variante" => r.variante = v.parse()?,
                    _ => return Err(format!("Réglage inconnu : {nom}. Choix : hauteur, duree, force, variante.").into()),
                }
            }
            let debut = moment(debut)?;
            let (f, images) = b.ranger(r, &bruitages::dossier())?;
            agir(fichier, vec![bruitages::poser(f, images, debut)])?;
        }
        (Some("sons-en-ligne"), []) => {
            for s in bruitages::en_ligne::chercher(&fichier.to_string_lossy(), None) {
                println!("{:>3}  {}", s.images(), s.nom);
            }
        }
        (Some("son-en-ligne"), [nom, debut]) => {
            let s = bruitages::en_ligne::catalogue().iter().find(|s| nom.to_str() == Some(s.nom)).ok_or("Ce son n'existe pas. « studio-cli sons-en-ligne <mot> » donne les noms exacts.")?;
            let debut = moment(debut)?;
            let f = bruitages::en_ligne::obtenir(s, &bruitages::dossier(), &AtomicBool::new(false))?;
            agir(fichier, vec![bruitages::poser(f, s.images(), debut)])?;
        }
        (Some("mesurer"), [image]) => {
            let p = Arc::new(ouvrir(fichier)?);
            let n = image.to_str().and_then(|i| i.parse().ok()).ok_or("Donnez un numéro d'image, par exemple 0.")?;
            let taille = p.format.taille_apercu();
            let moyenne = |fois: u32, f: &mut dyn FnMut()| {
                let debut = std::time::Instant::now();
                (0..fois).for_each(|_| f());
                debut.elapsed().as_secs_f64() * 1e3 / f64::from(fois)
            };
            let mut apercu = film::Apercu::nouveau(taille);
            let premiere = moyenne(1, &mut || drop(apercu.image(&p, &film::origine(), n)));
            let suivantes = moyenne(30, &mut || drop(apercu.image(&p, &film::origine(), n)));
            let de_zero = moyenne(5, &mut || drop(film::Images::nouveau(p.clone(), film::origine(), n, taille).suivante()));
            println!("première {premiere:.1} ms, suivantes {suivantes:.1} ms, tout recharger {de_zero:.1} ms");
            // Se déplacer à l'arrêt : 20 pas, dans chaque sens, puis de saut en saut.
            let mut parcours = |nom: &str, images: Vec<u32>| {
                let mut temps: Vec<_> = images.into_iter().map(|i| moyenne(1, &mut || drop(apercu.image(&p, &film::origine(), i.min(p.duree() - 1))))).collect();
                temps.sort_by(f64::total_cmp);
                println!("{nom} : {:.1} ms au milieu, {:.1} ms au pire", temps[temps.len() / 2], temps[temps.len() - 1]);
            };
            parcours("avancer", (n..n + 20).collect());
            parcours("reculer", (n + 60..n + 80).rev().collect());
            parcours("sauter", (0..10).map(|i| i * 7919 % p.duree().max(1)).collect());
        }
        (Some("faire"), [_, ..]) => {
            let actions = reste.iter().map(|r| Ok(serde_json::from_str(r.to_str().ok_or("action illisible")?)?)).collect::<Resultat<_>>()?;
            agir(fichier, actions)?;
        }
        (Some("lire"), []) => println!("{}", ouvrir(fichier)?.ecrire()),
        (Some("voir"), [dossier, instants @ ..]) if !instants.is_empty() => {
            let p = Arc::new(ouvrir(fichier)?);
            let (l, h) = p.format.taille_apercu();
            std::fs::create_dir_all(dossier)?;
            for i in instants {
                let n = i.to_str().and_then(|i| i.parse().ok()).ok_or("Donnez des numéros d'image, par exemple 0 90 180.")?;
                let (_, rgba) = film::Images::nouveau(p.clone(), film::origine(), n, (l, h)).suivante()
                    .ok_or_else(|| format!("Le film s'arrête avant l'image {n} : il en a {}.", p.duree()))?;
                let f = dossier.join(format!("image-{n:06}.png"));
                media::ecrire_png(&rgba, l, h, &f)?;
                println!("{}", f.display());
            }
        }
        (Some("ecouter"), []) => println!("{}", serde_json::to_string_pretty(&parole().ecouter(fichier, &AtomicBool::new(false))?)?),
        (Some("sous-titres"), []) => {
            let p = ouvrir(fichier)?;
            let medias = p.medias.iter().filter(|m| m.a_du_son && p.clips.iter().any(|c| c.media == m.id));
            let dit = medias.map(|m| Ok((m.id, parole().ecouter(&m.chemin, &AtomicBool::new(false))?))).collect::<Resultat<Vec<_>>>()?;
            // Relu après l'écoute : le film a pu changer entre-temps.
            let titres = parole::sous_titres(&ouvrir(fichier)?, &dit);
            println!("{} sous-titres", titres.len());
            agir(fichier, vec![Action::AjouterSousTitres { titres }])?;
        }
        (Some("parole"), []) if fichier.as_os_str() == "installer" => parole().installer(&AtomicBool::new(false))?,
        (Some("retrouver"), [id, choisi]) => {
            let id = id.to_str().and_then(|i| i.parse().ok()).ok_or("Donnez le numéro du fichier : « id » dans « medias ».")?;
            let actions = film::retrouver(&ouvrir(fichier)?, id, &std::path::absolute(choisi)?)?;
            println!("{} fichiers retrouvés", actions.len());
            agir(fichier, actions)?;
        }
        (Some("exporter"), [sortie]) => {
            let p = ouvrir(fichier)?;
            if film::sert_dans_le_film(&p, &std::path::absolute(sortie)?) {
                return Err("Choisissez un autre nom : ce fichier sert dans le film.".into());
            }
            let (taille, images, debut) = (p.format.taille_export(), p.duree(), std::time::Instant::now());
            let suivi = Suivi::default();
            film::exporter(p, taille, sortie, &suivi)?;
            for f in suivi.illisibles.lock().expect("jamais empoisonné").iter() {
                println!("illisible : {f}");
            }
            println!("{images} images en {:.1} s", debut.elapsed().as_secs_f64());
        }
        (Some("plugin"), [f, film @ ..]) if fichier.as_os_str() == "verifier" => verifier_un_plugin(f, film.first().map(PathBuf::as_path))?,
        (Some("infos"), []) => {
            let i = media::sonder(fichier)?;
            let vignettes = if i.video { media::vignettes(fichier, false)?.len() } else { 0 };
            let forces = if i.son { media::volumes(fichier)? } else { vec![] };
            let fort = forces.iter().copied().fold(0.0, f32::max);
            println!("{i:?} vignettes={vignettes} volumes={} fort={fort:.2}", forces.len());
        }
        (Some("copie"), [copie]) => {
            let (mut vignettes, debut) = (0, std::time::Instant::now());
            media::copie_legere(fichier, copie, &AtomicBool::new(false), |_| vignettes += 1)?;
            println!("vignettes={vignettes} en {:.1} s", debut.elapsed().as_secs_f64());
        }
        _ => return Err(AIDE.into()),
    }
    Ok(())
}
