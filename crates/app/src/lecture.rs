//! Fil de lecture : montre les images du film au rythme du son.

use crate::mesures::Compteurs;
use audio::{Horloge, Sortie};
use film::{Images, Ou, Son};
use projet::{IMAGES_PAR_SECONDE, Projet};
use rune::{Pixels, Waker};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// Détruire la lecture l'arrête, sans attendre : l'interface ne se fige jamais.
/// Pour se déplacer dans le film, on lance une nouvelle lecture à la place de l'ancienne.
pub struct Lecture {
    arret: Arc<AtomicBool>,
    position: Arc<AtomicU32>,
    finie: Arc<AtomicBool>,
}

impl Lecture {
    /// `jouer` à `false` montre seulement l'image `depart`.
    #[allow(clippy::too_many_arguments)]
    pub fn lancer(projet: Arc<Projet>, ou: Ou, depart: u32, jouer: bool, image: Pixels, c: Arc<Compteurs>, reveil: Waker) -> Self {
        let l = Self {
            arret: Arc::default(),
            position: Arc::new(AtomicU32::new(depart)),
            finie: Arc::default(),
        };
        let (arret, position, finie) = (l.arret.clone(), l.position.clone(), l.finie.clone());
        std::thread::spawn(move || {
            lire(projet, ou, depart, jouer, &image, &c, &arret, &position, &reveil);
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

#[allow(clippy::too_many_arguments)]
fn lire(
    projet: Arc<Projet>,
    ou: Ou,
    depart: u32,
    jouer: bool,
    image: &Pixels,
    c: &Compteurs,
    arret: &AtomicBool,
    position: &AtomicU32,
    reveil: &Waker,
) {
    let taille = projet.format.taille_apercu();
    let mut images = Images::nouveau(projet.clone(), ou.clone(), depart, taille);
    // La première image est prête avant de lancer le son.
    let mut prochaine = images.suivante();
    let stop = || arret.load(Ordering::Relaxed);
    if !jouer {
        if let Some((_, rgba)) = prochaine.filter(|_| !stop()) {
            image.set(taille.0, taille.1, rgba);
        }
        return;
    }
    if stop() {
        return;
    }

    // `_sortie` garde le son ouvert pendant la lecture.
    let (_sortie, horloge) = match Sortie::ouvrir() {
        Ok((s, tx)) => {
            let mut son = Son::nouveau(projet, ou, depart);
            // S'arrête quand la sortie est détruite.
            std::thread::spawn(move || while son.suivant().is_some_and(|m| tx.send(m).is_ok()) {});
            let h = s.horloge();
            (Some(s), h)
        }
        Err(e) => {
            c.sans_son(e);
            (None, Horloge::Pc { depart: Instant::now() })
        }
    };

    while let Some((n, rgba)) = prochaine {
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
        if retard > 1.0 / f64::from(IMAGES_PAR_SECONDE) {
            c.perdue();
        } else {
            image.set(taille.0, taille.1, rgba);
            position.store(n, Ordering::Relaxed);
            reveil();
            c.envoyee();
        }
        let debut = Instant::now();
        prochaine = images.suivante();
        c.composee(debut.elapsed(), retard);
    }
    c.fini();
}
