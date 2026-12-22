//! Ce que le test mesure : images réellement dessinées par la fenêtre, retards, mémoire, processeur.

use rune::RenderTier;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessesToUpdate, System};

#[derive(Default)]
pub struct Compteurs {
    envoyees: AtomicU64,
    perdues: AtomicU64,
    detail: Mutex<Detail>,
}

#[derive(Default)]
struct Detail {
    derniere_vue: u64,
    /// Instant où chaque image distincte a été dessinée par la fenêtre.
    dessins: Vec<Instant>,
    composition_ms: Vec<f64>,
    retards_ms: Vec<f64>,
    redessins_ms: Vec<f64>,
    mode: Option<RenderTier>,
    son: Option<String>,
    fini: bool,
}

impl Compteurs {
    pub fn envoyee(&self) {
        self.envoyees.fetch_add(1, Relaxed);
    }
    pub fn perdue(&self) {
        self.perdues.fetch_add(1, Relaxed);
    }
    pub fn perdues(&self) -> u64 {
        self.perdues.load(Relaxed)
    }
    pub fn composee(&self, duree: Duration, retard: f64) {
        let mut d = self.detail.lock().unwrap();
        d.composition_ms.push(duree.as_secs_f64() * 1e3);
        d.retards_ms.push(retard * 1e3);
    }
    /// Une image refaite à l'arrêt, après un changement.
    pub fn redessinee(&self, duree: Duration) {
        self.detail.lock().unwrap().redessins_ms.push(duree.as_secs_f64() * 1e3);
    }
    pub fn sans_son(&self, raison: String) {
        self.detail.lock().unwrap().son = Some(raison);
    }
    pub fn fini(&self) {
        self.detail.lock().unwrap().fini = true;
    }
    /// Appelé par la fenêtre après chaque dessin : ne compte que les images nouvelles.
    pub fn dessinee(&self, mode: Option<RenderTier>) {
        let n = self.envoyees.load(Relaxed);
        let mut d = self.detail.lock().unwrap();
        d.mode = mode;
        if n != d.derniere_vue {
            d.derniere_vue = n;
            d.dessins.push(Instant::now());
        }
    }
    pub fn dessin(&self) -> &'static str {
        match self.detail.lock().unwrap().mode {
            Some(RenderTier::HardwareGpu) => "carte graphique",
            Some(RenderTier::SoftwareCpu) => "processeur",
            Some(RenderTier::SoftwareGpu) => "carte graphique simulée",
            _ => "démarrage",
        }
    }

    pub fn rapport(&self, charge: &Charge, erreur: Option<&str>) -> Value {
        let mode = self.dessin();
        let d = self.detail.lock().unwrap();
        let duree = match (d.dessins.first(), d.dessins.last()) {
            (Some(a), Some(b)) => (*b - *a).as_secs_f64(),
            _ => 0.0,
        };
        let ecarts: Vec<f64> =
            d.dessins.windows(2).map(|p| (p[1] - p[0]).as_secs_f64() * 1e3).collect();
        json!({
            "erreur": erreur,
            "dessin": mode,
            "duree_s": duree,
            "images_par_seconde_affichees": if duree > 0.0 { ecarts.len() as f64 / duree } else { 0.0 },
            "images_affichees": d.dessins.len(),
            "images_envoyees": self.envoyees.load(Relaxed),
            "images_perdues": self.perdues(),
            "ecart_entre_images_ms": { "p50": centile(&ecarts, 0.5), "p95": centile(&ecarts, 0.95), "max": centile(&ecarts, 1.0) },
            "preparation_ms": { "p50": centile(&d.composition_ms, 0.5), "p95": centile(&d.composition_ms, 0.95) },
            "retard_sur_horloge_ms": { "p50": centile(&d.retards_ms, 0.5), "p95": centile(&d.retards_ms, 0.95) },
            "redessiner_a_l_arret_ms": { "fois": d.redessins_ms.len(), "p50": centile(&d.redessins_ms, 0.5), "p95": centile(&d.redessins_ms, 0.95) },
            "horloge": d.son.as_ref().map_or("son".into(), |e| format!("PC ({e})")),
            "lecture_terminee": d.fini,
            "memoire_max_mo": { "studio": charge.app_max, "ffmpeg": charge.ffmpeg_max, "total": charge.total_max },
            "coeurs_utilises": centile(&charge.coeurs, 0.5),
        })
    }
}

fn centile(v: &[f64], c: f64) -> Option<f64> {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v.get(((v.len().max(1) - 1) as f64 * c).round() as usize).copied()
}

/// Mémoire et processeur du programme et de ses `ffmpeg`, relevés chaque seconde.
pub struct Charge {
    systeme: Option<System>,
    total: f64,
    app_max: f64,
    ffmpeg_max: f64,
    total_max: f64,
    coeurs: Vec<f64>,
}

impl Default for Charge {
    fn default() -> Self {
        Self { systeme: System::new().ok(), total: 0.0, app_max: 0.0, ffmpeg_max: 0.0, total_max: 0.0, coeurs: vec![] }
    }
}

impl Charge {
    pub fn relever(&mut self) {
        let Some(systeme) = &mut self.systeme else { return };
        systeme.refresh_processes(ProcessesToUpdate::All, true);
        let moi = Pid::from_u32(std::process::id());
        let (mut app, mut ffmpeg, mut cpu) = (0.0, 0.0, 0.0);
        for (pid, p) in systeme.processes() {
            // Sous Linux, les fils d'exécution apparaissent aussi comme des processus.
            if p.thread_kind().is_some() {
                continue;
            }
            let mo = p.memory() as f64 / 1_048_576.0;
            if *pid == moi {
                app += mo;
            } else if p.parent() == Some(moi) {
                ffmpeg += mo;
            } else {
                continue;
            }
            cpu += f64::from(p.cpu_usage()) / 100.0;
        }
        self.total = app + ffmpeg;
        self.app_max = self.app_max.max(app);
        self.ffmpeg_max = self.ffmpeg_max.max(ffmpeg);
        self.total_max = self.total_max.max(self.total);
        self.coeurs.push(cpu);
    }

    /// Description du PC, pour le diagnostic.
    pub fn pc(&mut self) -> String {
        let systeme = System::long_os_version().unwrap_or_else(|_| "système inconnu".into());
        let coeurs = std::thread::available_parallelism().map_or(0, |n| n.get());
        let Some(s) = &mut self.systeme else { return format!("{systeme}\n{coeurs} cœurs") };
        s.refresh_memory();
        s.refresh_cpu_all();
        let nom = s.cpus().first().map_or("", |c| c.brand());
        let go = |o: u64| o as f64 / 1_073_741_824.0;
        format!("{systeme}\nProcesseur : {nom}, {coeurs} cœurs\nMémoire : {:.1} Go, dont {:.1} Go libres", go(s.total_memory()), go(s.available_memory()))
    }
}

#[cfg(test)]
mod tests {
    use super::centile;

    #[test]
    fn centiles() {
        assert_eq!(centile(&[], 0.5), None);
        assert_eq!(centile(&[3.0, 1.0, 2.0], 0.5), Some(2.0));
        assert_eq!(centile(&[3.0, 1.0, 2.0], 1.0), Some(3.0));
    }
}
