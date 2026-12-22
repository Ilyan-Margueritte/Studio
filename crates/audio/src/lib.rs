//! Sortie son. Le nombre d'échantillons réellement joués sert d'horloge à la vidéo.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::Instant;

pub const FREQUENCE: u32 = 48_000;

/// Temps de lecture. Suit la carte son, ou l'horloge du PC s'il n'y en a pas.
#[derive(Clone)]
pub enum Horloge {
    Son { joues: Arc<AtomicU64> },
    Pc { depart: Instant },
}

impl Horloge {
    pub fn secondes(&self) -> f64 {
        match self {
            Self::Son { joues } => joues.load(Ordering::Relaxed) as f64 / f64::from(FREQUENCE),
            Self::Pc { depart } => depart.elapsed().as_secs_f64(),
        }
    }
    pub fn suit_le_son(&self) -> bool {
        matches!(self, Self::Son { .. })
    }
}

/// Sortie ouverte. La lecture s'arrête quand elle est détruite.
pub struct Sortie {
    _flux: cpal::Stream,
    joues: Arc<AtomicU64>,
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
            buffer_size: cpal::BufferSize::Default,
        };
        let (tx, rx) = sync_channel::<Vec<f32>>(8);
        let joues = Arc::new(AtomicU64::new(0));
        let manques = Arc::new(AtomicU64::new(0));
        let mut melange = Remplisseur { rx, courant: Vec::new(), lu: 0 };
        let (j, m) = (joues.clone(), manques.clone());
        let flux = sortie
            .build_output_stream(
                config,
                move |s: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    let voulu = s.len() / usize::from(voies);
                    let servis = melange.remplir(s, usize::from(voies));
                    j.fetch_add(servis as u64, Ordering::Relaxed);
                    m.fetch_add((voulu - servis) as u64, Ordering::Relaxed);
                },
                |e| eprintln!("son : {e}"),
                None,
            )
            .map_err(|e| e.to_string())?;
        flux.play().map_err(|e| e.to_string())?;
        Ok((Self { _flux: flux, joues, manques }, tx))
    }

    pub fn horloge(&self) -> Horloge {
        Horloge::Son { joues: self.joues.clone() }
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
