//! Des bruitages calculés, sans aucun fichier livré, et une liste de sons libres à télécharger un par un.

mod atelier;
pub mod en_ligne;
mod sons;

pub use atelier::{FREQUENCE, PAR_IMAGE};
use atelier::{Atelier, Son};
use projet::{Action, Genre, Images};
pub use sons::TOUS;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Usage {
    Transitions,
    Apparitions,
    Impacts,
    Ecran,
    Objets,
}

impl Usage {
    pub const TOUS: [Self; 5] = [Self::Transitions, Self::Apparitions, Self::Impacts, Self::Ecran, Self::Objets];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Transitions => "Transitions",
            Self::Apparitions => "Apparitions",
            Self::Impacts => "Impacts et suspense",
            Self::Ecran => "Écran",
            Self::Objets => "Objets",
        }
    }
}

pub struct Bruitage {
    /// Nom sans accent, pour la ligne de commande.
    pub cle: &'static str,
    pub nom: &'static str,
    pub usage: Usage,
    /// Quand s'en servir.
    pub pour: &'static str,
    faire: fn(&mut Atelier) -> Son,
}

/// 1 est la valeur normale partout. Compté en centièmes : le même réglage redonne le même son.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reglages {
    pub hauteur: f32,
    pub duree: f32,
    pub force: f32,
    /// 0 est la version d'origine.
    pub variante: u32,
}

impl Default for Reglages {
    fn default() -> Self {
        Self { hauteur: 1.0, duree: 1.0, force: 1.0, variante: 0 }
    }
}

impl Reglages {
    pub const HAUTEURS: (f32, f32) = (0.5, 2.0);
    pub const DUREES: (f32, f32) = (0.5, 2.0);
    pub const FORCES: (f32, f32) = (0.5, 1.5);

    fn centiemes(self) -> [u32; 3] {
        let c = |v: f32, (min, max): (f32, f32)| if v.is_finite() { (v.clamp(min, max) * 100.0).round() as u32 } else { 100 };
        [c(self.hauteur, Self::HAUTEURS), c(self.duree, Self::DUREES), c(self.force, Self::FORCES)]
    }
}

pub fn trouver(cle: &str) -> Option<&'static Bruitage> {
    TOUS.iter().find(|b| b.cle == cle)
}

impl Bruitage {
    /// Le son, à 48 kHz sur une voie. Sa longueur est un nombre entier d'images du film.
    pub fn fabriquer(&self, r: Reglages) -> Vec<f32> {
        let [h, d, f] = r.centiemes().map(|v| v as f32 / 100.0);
        let brut = (self.faire)(&mut Atelier::nouveau(self.cle, r.variante, h, d));
        atelier::finir(brut, f)
    }

    /// Nom du fichier : il se lit dans « Mes sons » et dans la timeline.
    fn fichier(&self, r: Reglages) -> String {
        let mut nom = self.nom.to_owned();
        if r.variante > 0 {
            nom += &format!(" {}", r.variante + 1);
        }
        let [h, d, f] = r.centiemes();
        if [h, d, f] != [100; 3] {
            nom += &format!(" ({h}-{d}-{f})");
        }
        nom + ".wav"
    }

    /// Range le son dans `dossier`, s'il n'y est pas déjà. Rend le fichier et sa durée.
    // shortcut: les bruitages rangés ne sont jamais effacés (moins de 300 Ko chacun), prévoir un ménage s'ils s'accumulent.
    pub fn ranger(&self, r: Reglages, dossier: &Path) -> std::io::Result<(PathBuf, Images)> {
        let (f, son) = (dossier.join(self.fichier(r)), self.fabriquer(r));
        if !f.is_file() {
            std::fs::create_dir_all(dossier)?;
            partage::remplacer(&f, &wav(&son))?;
        }
        Ok((f, (son.len() / PAR_IMAGE) as Images))
    }
}

/// Où Studio garde les bruitages : les films s'en servent, rien n'y est effacé.
pub fn dossier() -> PathBuf {
    partage::donnees().join("sons")
}

/// L'action qui pose un son neuf sur la piste Sons.
pub fn poser(chemin: PathBuf, duree: Images, debut: Images) -> Action {
    Action::Importer { chemin, genre: Genre::Son, duree, a_du_son: true, bruitage: Some(debut), proportion: 0.0, calque: None }
}

/// Fichier WAV, 16 bits, une voie.
pub fn wav(son: &[f32]) -> Vec<u8> {
    let taille = son.len() as u32 * 2;
    let mut o = Vec::with_capacity(44 + son.len() * 2);
    o.extend(b"RIFF");
    o.extend((36 + taille).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16_u32.to_le_bytes());
    o.extend(1_u16.to_le_bytes());
    o.extend(1_u16.to_le_bytes());
    o.extend((FREQUENCE as u32).to_le_bytes());
    o.extend((FREQUENCE as u32 * 2).to_le_bytes());
    o.extend(2_u16.to_le_bytes());
    o.extend(16_u16.to_le_bytes());
    o.extend(b"data");
    o.extend(taille.to_le_bytes());
    o.extend(son.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()));
    o
}

/// La forme d'un son en `n` barres, de 0 à 1 : la plus haute touche toujours le haut.
pub fn forme(son: &[f32], n: usize) -> Vec<f32> {
    let barres: Vec<f32> = son.chunks(son.len().div_ceil(n).max(1)).map(|m| m.iter().fold(0.0, |a: f32, s| a.max(s.abs()))).collect();
    let haut = barres.iter().copied().fold(1e-9, f32::max);
    barres.iter().map(|b| b / haut).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reglages() -> Vec<Reglages> {
        let r = |hauteur, duree, force, variante| Reglages { hauteur, duree, force, variante };
        vec![r(1.0, 1.0, 1.0, 0), r(0.5, 0.5, 0.5, 1), r(2.0, 2.0, 1.5, 2), r(2.0, 0.5, 1.5, 3), r(0.5, 2.0, 1.5, 4)]
    }

    #[test]
    fn chaque_son_est_propre_a_tous_les_reglages() {
        for b in &TOUS {
            for r in reglages() {
                let (s, ou) = (b.fabriquer(r), format!("{} {r:?}", b.cle));
                assert!(s.iter().all(|x| x.is_finite()), "{ou}");
                let sommet = s.iter().fold(0.0_f32, |a, x| a.max(x.abs()));
                assert!((0.02..0.95).contains(&sommet), "{ou} : sommet {sommet}");
                assert!(s[0].abs() < 0.002 && s.last().unwrap().abs() < 0.002, "{ou} : claque au bord");
                // Le son arrive et repart en pente, jamais d'un coup.
                assert!(s[..10].iter().chain(&s[s.len() - 10..]).all(|x| x.abs() < 0.12), "{ou} : bord trop raide");
                let moyenne = s.iter().sum::<f32>() / s.len() as f32;
                assert!(moyenne.abs() < 0.005, "{ou} : décalé de {moyenne}");
                assert!(s.len() % PAR_IMAGE == 0 && s.len() >= 4 * PAR_IMAGE && s.len() < 8 * FREQUENCE, "{ou} : {}", s.len());
            }
        }
    }

    #[test]
    fn les_sons_ont_a_peu_pres_la_meme_force() {
        let v: Vec<_> = TOUS.iter().map(|b| (b.cle, 20.0 * atelier::niveau(&b.fabriquer(Reglages::default())).log10())).collect();
        let (bas, haut) = v.iter().fold((0.0_f32, -99.0_f32), |(a, b), x| (a.min(x.1), b.max(x.1)));
        assert!(haut - bas < 9.0, "de {bas:.1} à {haut:.1} dB : {v:?}");
    }

    #[test]
    fn le_meme_reglage_redonne_le_meme_son_et_une_variante_un_autre() {
        for b in &TOUS {
            let r = Reglages { hauteur: 1.1, ..Default::default() };
            assert_eq!(b.fabriquer(r), b.fabriquer(r), "{}", b.cle);
            assert_ne!(b.fabriquer(r), b.fabriquer(Reglages { variante: 1, ..r }), "{}", b.cle);
        }
    }

    #[test]
    fn les_reglages_font_ce_qu_ils_disent() {
        // Le nombre de passages par zéro suit la hauteur d'un son pur.
        let bip = |hauteur, duree, force| trouver("bip").unwrap().fabriquer(Reglages { hauteur, duree, force, variante: 0 });
        let passages = |s: &[f32]| s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32;
        assert!((passages(&bip(2.0, 1.0, 1.0)) / passages(&bip(1.0, 1.0, 1.0)) - 2.0).abs() < 0.1);
        assert!(bip(1.0, 2.0, 1.0).len() > bip(1.0, 1.0, 1.0).len() * 3 / 2);
        assert!(atelier::niveau(&bip(1.0, 1.0, 1.5)) > 2.0 * atelier::niveau(&bip(1.0, 1.0, 0.5)));
        assert_eq!(bip(f32::NAN, 99.0, 1.0), bip(1.0, 2.0, 1.0), "un réglage absurde reste jouable");
    }

    #[test]
    fn un_son_se_fabrique_vite() {
        let debut = std::time::Instant::now();
        TOUS.iter().for_each(|b| drop(b.fabriquer(Reglages::default())));
        // Sans optimisation et sur un PC partagé : une limite large, contre un vrai dérapage.
        assert!(debut.elapsed().as_secs() < 20, "{:?}", debut.elapsed());
    }

    #[test]
    fn le_fichier_se_range_une_fois_et_se_relit() {
        let d = std::env::temp_dir().join(format!("studio-bruitages-{}", std::process::id()));
        let r = Reglages { variante: 1, force: 1.2, ..Default::default() };
        let (f, images) = TOUS[0].ranger(r, &d).unwrap();
        assert_eq!(f.file_name().unwrap(), "Souffle court 2 (100-100-120).wav");
        let o = std::fs::read(&f).unwrap();
        assert_eq!(o.len(), 44 + images as usize * PAR_IMAGE * 2);
        assert!(o.starts_with(b"RIFF") && u32::from_le_bytes(o[4..8].try_into().unwrap()) as usize == o.len() - 8);
        std::fs::write(&f, b"deja la").unwrap();
        TOUS[0].ranger(r, &d).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"deja la", "un film s'en sert peut-être");
        let noms: std::collections::HashSet<_> = TOUS.iter().map(|b| b.nom).collect();
        assert_eq!(noms.len(), TOUS.len());
        std::fs::remove_dir_all(d).unwrap();
    }
}
