//! Sortie son. Le nombre d'échantillons réellement joués sert d'horloge à la vidéo.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

pub const FREQUENCE: u32 = 48_000;

/// Temps de lecture. Suit la carte son, ou l'horloge du PC s'il n'y en a pas.
#[derive(Clone)]
pub enum Horloge {
    Son { joue: Arc<Mutex<Joue>> },
    Pc { depart: Instant },
}

impl Horloge {
    pub fn secondes(&self) -> f64 {
        match self {
            Self::Son { joue } => {
                let j = joue.lock().unwrap_or_else(|e| e.into_inner());
                let maintenant = Instant::now();
                let depuis = maintenant.saturating_duration_since(j.entendu).as_secs_f64()
                    - j.entendu.saturating_duration_since(maintenant).as_secs_f64();
                entendu(j.avant, j.ecrits, depuis)
            }
            Self::Pc { depart } => depart.elapsed().as_secs_f64(),
        }
    }
    pub fn suit_le_son(&self) -> bool {
        matches!(self, Self::Son { .. })
    }
}

/// Dernier morceau donné à la carte son : il ne sera entendu qu'un peu plus tard.
pub struct Joue {
    /// Instants donnés avant ce morceau, et en tout.
    avant: u64,
    ecrits: u64,
    /// Quand le début de ce morceau est entendu.
    entendu: Instant,
}

/// Une carte son redemande un morceau plusieurs fois par seconde. Muette plus longtemps, elle est perdue :
/// casque débranché, sortie coupée.
const PERDUE: f64 = 1.5;

/// Temps du film entendu, `depuis` secondes après le début du dernier morceau (négatif : pas encore).
/// Ne dépasse pas ce qui a été donné : sans son prêt, l'horloge attend. Carte son perdue : elle repart
/// de là, sinon l'image resterait figée.
fn entendu(avant: u64, ecrits: u64, depuis: f64) -> f64 {
    let s = |n: u64| n as f64 / f64::from(FREQUENCE);
    (s(avant) + depuis).clamp(0.0, s(ecrits)) + (depuis - PERDUE).max(0.0)
}

/// Sortie ouverte. La lecture s'arrête quand elle est détruite.
pub struct Sortie {
    _flux: cpal::Stream,
    joue: Arc<Mutex<Joue>>,
    manques: Arc<AtomicU64>,
}

impl Sortie {
    /// Ouvre la sortie par défaut. Envoyer des morceaux stéréo entrelacés dans le canal rendu.
    pub fn ouvrir() -> Result<(Self, SyncSender<Vec<f32>>), String> {
        let sortie = cpal::default_host()
            .default_output_device()
            .ok_or("Aucune sortie son trouvée sur ce PC.")?;
        let voies = sortie.default_output_config().map_err(|e| e.to_string())?.channels();
        let config = cpal::StreamConfig {
            channels: voies,
            sample_rate: FREQUENCE,
            // Sous Linux, le tampon par défaut (40 ms) se vide sur un petit PC : le son craque et l'image se décale.
            buffer_size: if cfg!(target_os = "linux") { cpal::BufferSize::Fixed(FREQUENCE / 10) } else { cpal::BufferSize::Default },
        };
        let (tx, rx) = sync_channel::<Vec<f32>>(8);
        let joue = Arc::new(Mutex::new(Joue { avant: 0, ecrits: 0, entendu: Instant::now() }));
        let manques = Arc::new(AtomicU64::new(0));
        let mut melange = Remplisseur { rx, courant: Vec::new(), lu: 0 };
        let (j, m) = (joue.clone(), manques.clone());
        let flux = sortie
            .build_output_stream(
                config,
                move |s: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    let voulu = s.len() / usize::from(voies);
                    let servis = melange.remplir(s, usize::from(voies));
                    let t = info.timestamp();
                    let attente = t.playback.saturating_duration_since(t.callback).min(Duration::from_secs(1));
                    let mut j = j.lock().unwrap_or_else(|e| e.into_inner());
                    *j = Joue { avant: j.ecrits, ecrits: j.ecrits + servis as u64, entendu: Instant::now() + attente };
                    drop(j);
                    m.fetch_add((voulu - servis) as u64, Ordering::Relaxed);
                },
                |e| eprintln!("son : {e}"),
                None,
            )
            .map_err(|e| e.to_string())?;
        flux.play().map_err(|e| e.to_string())?;
        Ok((Self { _flux: flux, joue, manques }, tx))
    }

    pub fn horloge(&self) -> Horloge {
        Horloge::Son { joue: self.joue.clone() }
    }

    /// La carte son ne demande plus rien.
    pub fn perdue(&self) -> bool {
        self.joue.lock().unwrap_or_else(|e| e.into_inner()).entendu.elapsed().as_secs_f64() > PERDUE
    }

    /// Échantillons demandés par la carte son alors que rien n'était prêt.
    pub fn manques(&self) -> u64 {
        self.manques.load(Ordering::Relaxed)
    }
}

struct Remplisseur {
    rx: Receiver<Vec<f32>>,
    courant: Vec<f32>,
    lu: usize,
}

impl Remplisseur {
    /// Remplit `s` (à `voies` voies) et rend le nombre d'instants servis ; le reste est du silence.
    fn remplir(&mut self, s: &mut [f32], voies: usize) -> usize {
        s.fill(0.0);
        let s_len = s.len();
        for (i, instant) in s.chunks_exact_mut(voies).enumerate() {
            if self.lu + 1 >= self.courant.len() {
                match self.rx.try_recv() {
                    Ok(m) if m.len() >= 2 => (self.courant, self.lu) = (m, 0),
                    // Plus de son du tout : l'horloge continue, sinon la fin de la vidéo se fige.
                    Err(TryRecvError::Disconnected) => return s_len / voies,
                    _ => return i,
                }
            }
            let (g, d) = (self.courant[self.lu], self.courant[self.lu + 1]);
            self.lu += 2;
            if voies == 1 {
                instant[0] = (g + d) / 2.0;
            } else {
                instant[0] = g;
                instant[1] = d;
            }
        }
        s_len / voies
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_horloge_suit_ce_qu_on_entend() {
        let f = u64::from(FREQUENCE);
        assert_eq!(entendu(0, 0, 1.0), 0.0, "rien de donné");
        assert_eq!(entendu(f, 2 * f, -0.25), 0.75, "le morceau d'avant est encore entendu");
        assert_eq!(entendu(f, 2 * f, 0.5), 1.5);
        assert_eq!(entendu(f, 2 * f, 1.4), 2.0, "en panne de son, elle attend");
        assert_eq!(entendu(f, 2 * f, PERDUE + 3.0), 5.0, "carte son perdue : elle repart de là");
    }

    #[test]
    fn remplit_puis_complete_en_silence() {
        let (tx, rx) = sync_channel(2);
        tx.send(vec![0.1, 0.2, 0.3, 0.4]).unwrap();
        let mut r = Remplisseur { rx, courant: vec![], lu: 0 };
        let mut s = [9.0; 6];
        assert_eq!(r.remplir(&mut s, 2), 2);
        assert_eq!(s, [0.1, 0.2, 0.3, 0.4, 0.0, 0.0]);
    }

    #[test]
    fn l_horloge_continue_quand_le_son_est_fini() {
        let (tx, rx) = sync_channel(2);
        tx.send(vec![0.1, 0.2]).unwrap();
        drop(tx);
        let mut r = Remplisseur { rx, courant: vec![], lu: 0 };
        let mut s = [9.0; 6];
        assert_eq!(r.remplir(&mut s, 2), 3);
        assert_eq!(s, [0.1, 0.2, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn mono_moyenne_et_six_voies() {
        let (tx, rx) = sync_channel(2);
        tx.send(vec![1.0, 0.0, 0.5, 0.25]).unwrap();
        let mut r = Remplisseur { rx, courant: vec![], lu: 0 };
        let mut mono = [0.0; 1];
        r.remplir(&mut mono, 1);
        assert_eq!(mono, [0.5]);
        let mut six = [0.0; 6];
        assert_eq!(r.remplir(&mut six, 6), 1);
        assert_eq!(six, [0.5, 0.25, 0.0, 0.0, 0.0, 0.0]);
    }
}
