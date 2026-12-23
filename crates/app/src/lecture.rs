//! Fil de lecture : montre les images du film au rythme du son.

use crate::mesures::Compteurs;
use audio::{Horloge, Sortie};
use film::{Apercu, Images, Ou, Son};
use projet::{IMAGES_PAR_SECONDE, Projet};
use rune::{Pixels, Waker};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// Détruire la lecture l'arrête, sans attendre : l'interface ne se fige jamais.
/// Pour se déplacer dans le film, on lance une nouvelle lecture à la place de l'ancienne.
pub struct Lecture {
    arret: Arc<AtomicBool>,
    position: Arc<AtomicU32>,
    finie: Arc<AtomicBool>,
}

impl Lecture {
    pub fn lancer(projet: Arc<Projet>, ou: Ou, depart: u32, image: Pixels, c: Arc<Compteurs>, reveil: Waker) -> Self {
        let l = Self {
            arret: Arc::default(),
            position: Arc::new(AtomicU32::new(depart)),
            finie: Arc::default(),
        };
        let (arret, position, finie) = (l.arret.clone(), l.position.clone(), l.finie.clone());
        std::thread::spawn(move || {
            lire(projet, ou, depart, &image, &c, &arret, &position, &reveil);
            finie.store(true, Ordering::Relaxed);
            reveil();
        });
        l
    }

    /// Dernière image montrée.
    pub fn position(&self) -> u32 {
        self.position.load(Ordering::Relaxed)
    }

    pub fn finie(&self) -> bool {
        self.finie.load(Ordering::Relaxed)
    }
}

impl Drop for Lecture {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
    }
}

/// Sans demande pendant ce temps, l'aperçu ferme sa vidéo : elle rend sa mémoire.
const REPOS: Duration = Duration::from_secs(2);

/// Montre une image du film quand la lecture est arrêtée. Garde son moteur d'une fois sur l'autre.
pub struct Fixe {
    demandes: Sender<(Arc<Projet>, Ou, u32)>,
    /// Pendant la lecture, une réponse en retard n'est pas montrée.
    muet: Arc<AtomicBool>,
}

impl Fixe {
    pub fn demarrer(image: Pixels, c: Arc<Compteurs>, reveil: Waker) -> Self {
        let (demandes, recues) = channel::<(Arc<Projet>, Ou, u32)>();
        let muet = Arc::new(AtomicBool::new(false));
        let tais = muet.clone();
        std::thread::spawn(move || {
            let mut apercu: Option<Apercu> = None;
            loop {
                let mut d = match recues.recv_timeout(REPOS) {
                    Ok(d) => d,
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => {
                        if let Some(a) = &mut apercu {
                            a.reposer();
                        }
                        // Plus rien à fermer : dort jusqu'à la prochaine demande.
                        match recues.recv() {
                            Ok(d) => d,
                            Err(_) => return,
                        }
                    }
                };
                // Seule la plus récente compte.
                while let Ok(plus_recente) = recues.try_recv() {
                    d = plus_recente;
                }
                let (projet, ou, n) = d;
                let debut = Instant::now();
                let taille = projet.format.taille_apercu();
                if apercu.as_ref().is_none_or(|a| a.taille() != taille) {
                    apercu = Some(Apercu::nouveau(taille));
                }
                let Some(a) = &mut apercu else { continue };
                let rgba = a.image(&projet, &ou, n);
                c.redessinee(debut.elapsed());
                if !tais.load(Ordering::Relaxed) {
                    image.set(taille.0, taille.1, rgba);
                    reveil();
                }
            }
        });
        Self { demandes, muet }
    }

    pub fn montrer(&self, projet: Arc<Projet>, ou: Ou, n: u32) {
        self.muet.store(false, Ordering::Relaxed);
        let _ = self.demandes.send((projet, ou, n));
    }

    /// La lecture prend la main.
    pub fn taire(&self) {
        self.muet.store(true, Ordering::Relaxed);
    }
}

/// Une image en retard est jetée, mais une lecture à la peine montre toujours quelque chose.
const SANS_IMAGE_MAX: Duration = Duration::from_millis(200);
/// Au-delà, jeter les images une à une ne rattraperait plus le son : on saute.
const RETARD_MAX: f64 = 1.0;

fn a_montrer(retard: f64, sans_image: Duration) -> bool {
    retard <= 1.0 / f64::from(IMAGES_PAR_SECONDE) || sans_image >= SANS_IMAGE_MAX
}

/// Où reprendre pour être à l'heure, si ouvrir le film demande `ouverture`.
fn reprise(depart: u32, entendu: f64, ouverture: Duration) -> u32 {
    let marge = ouverture.as_secs_f64().clamp(0.2, 2.0);
    depart + ((entendu + marge) * f64::from(IMAGES_PAR_SECONDE)).ceil() as u32
}

/// Son et horloge à partir de `depart`. Sans carte son, l'horloge du PC prend le relais.
fn ouvrir_le_son(projet: &Arc<Projet>, ou: &Ou, depart: u32, c: &Compteurs) -> (Option<Sortie>, Horloge) {
    match Sortie::ouvrir() {
        Ok((s, tx)) => {
            c.son_ouvert();
            let mut son = Son::nouveau(projet.clone(), ou.clone(), depart);
            // S'arrête quand la sortie est détruite.
            std::thread::spawn(move || while son.suivant().is_some_and(|m| tx.send(m).is_ok()) {});
            let h = s.horloge();
            (Some(s), h)
        }
        Err(e) => {
            if c.sans_son(e.clone()) {
                crate::dossier::noter(&format!("pas de son : {e}"));
            }
            (None, Horloge::Pc { depart: Instant::now() })
        }
    }
}

/// Une carte son qui se perd plus souvent que ça dans une même lecture est laissée de côté.
const REPRISES_DU_SON: u32 = 3;

#[allow(clippy::too_many_arguments)]
fn lire(
    projet: Arc<Projet>,
    ou: Ou,
    mut depart: u32,
    image: &Pixels,
    c: &Compteurs,
    arret: &AtomicBool,
    position: &AtomicU32,
    reveil: &Waker,
) {
    let taille = projet.format.taille_apercu();
    let debut = Instant::now();
    let _en_lecture = c.lecture();
    let mut images = Images::nouveau(projet.clone(), ou.clone(), depart, taille);
    // La première image est prête avant de lancer le son.
    let mut prochaine = images.suivante();
    let mut ouverture = debut.elapsed();
    let stop = || arret.load(Ordering::Relaxed);
    if stop() {
        return;
    }

    // `sortie` garde le son ouvert pendant la lecture.
    let (mut sortie, mut horloge) = ouvrir_le_son(&projet, &ou, depart, c);
    let mut reprises = 0;

    let mut derniere = Instant::now();
    while let Some((n, rgba)) = prochaine {
        if sortie.as_ref().is_some_and(Sortie::perdue) {
            // Casque débranché : on continue d'ici sur la sortie qui reste, ou sans son.
            reprises += 1;
            depart = n;
            drop(sortie.take());
            if reprises <= REPRISES_DU_SON {
                (sortie, horloge) = ouvrir_le_son(&projet, &ou, depart, c);
            } else {
                c.sans_son("la sortie son s'arrête sans cesse".into());
                horloge = Horloge::Pc { depart: Instant::now() };
            }
        }
        let prevue = f64::from(n - depart) / f64::from(IMAGES_PAR_SECONDE);
        loop {
            if stop() {
                return;
            }
            let attente = prevue - horloge.secondes();
            if attente <= 0.0 {
                break;
            }
            // Par petits pas : l'horloge du son avance par à-coups et peut s'arrêter.
            std::thread::sleep(Duration::from_secs_f64(attente.min(0.005)));
        }
        let retard = horloge.secondes() - prevue;
        if !a_montrer(retard, derniere.elapsed()) {
            c.perdue();
        } else {
            derniere = Instant::now();
            image.set(taille.0, taille.1, rgba);
            position.store(n, Ordering::Relaxed);
            reveil();
            c.envoyee();
        }
        let debut = Instant::now();
        if retard > RETARD_MAX {
            // Rouvrir prend aussi la copie légère, si elle est devenue prête.
            images = Images::nouveau(projet.clone(), ou.clone(), reprise(depart, horloge.secondes(), ouverture), taille);
            prochaine = images.suivante();
            ouverture = debut.elapsed();
        } else {
            prochaine = images.suivante();
        }
        c.composee(debut.elapsed(), retard);
    }
    c.fini();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_lecture_a_la_peine_montre_des_images_et_se_rattrape() {
        let peu = Duration::from_millis(50);
        assert!(a_montrer(0.01, peu) && !a_montrer(0.5, peu) && a_montrer(5.0, SANS_IMAGE_MAX));
        assert_eq!(reprise(30, 4.0, Duration::from_millis(500)), 30 + 135);
        assert_eq!(reprise(0, 1.0, Duration::ZERO), 36, "toujours un peu d'avance");
    }
}
