//! Les filtres de couleur d'un clip : un style tout fait, et sa force.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleFiltre {
    Chaud,
    Froid,
    NoirEtBlanc,
    Ancien,
    Vif,
    Doux,
    Contraste,
    Nuit,
}

impl StyleFiltre {
    pub const TOUS: [Self; 8] = [Self::Chaud, Self::Froid, Self::NoirEtBlanc, Self::Ancien, Self::Vif, Self::Doux, Self::Contraste, Self::Nuit];
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Filtre {
    pub style: StyleFiltre,
    /// De 0 (rien ne change) à 1.
    pub force: f32,
}

pub(crate) fn entiere() -> f32 {
    1.0
}

impl Filtre {
    pub(crate) fn correct(&self) -> bool {
        (0.0..=1.0).contains(&self.force)
    }

    /// Trois lignes, pour le rouge, le vert et le bleu : parts du rouge, du vert et du bleu d'origine,
    /// puis ce qu'on ajoute, sur 255.
    pub fn matrice(&self) -> [[f32; 4]; 3] {
        // Couleurs gardées, force de chaque couleur, contraste, clarté ajoutée.
        let (vives, forces, contraste, plus) = match self.style {
            StyleFiltre::Chaud => (1.1, [1.12, 1.0, 0.78], 1.0, 0.0),
            StyleFiltre::Froid => (0.95, [0.82, 0.98, 1.18], 1.0, 0.0),
            StyleFiltre::NoirEtBlanc => (0.0, [1.0; 3], 1.1, 0.0),
            StyleFiltre::Ancien => (0.25, [1.08, 0.94, 0.72], 0.88, 6.0),
            StyleFiltre::Vif => (1.55, [1.0; 3], 1.08, 0.0),
            StyleFiltre::Doux => (0.7, [1.0; 3], 0.78, 22.0),
            StyleFiltre::Contraste => (1.05, [1.0; 3], 1.4, 0.0),
            StyleFiltre::Nuit => (0.55, [0.42, 0.58, 0.95], 1.0, 0.0),
        };
        const GRIS: [f32; 3] = [0.299, 0.587, 0.114];
        std::array::from_fn(|i| std::array::from_fn(|j| {
            let (sien, neuf) = if j == 3 {
                (0.0, 128.0 * (1.0 - contraste) + plus)
            } else {
                let sien = if i == j { 1.0 } else { 0.0 };
                (sien, forces[i] * contraste * (vives * sien + (1.0 - vives) * GRIS[j]))
            };
            sien + (neuf - sien) * self.force
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Format, Genre, Projet};

    #[test]
    fn un_filtre_se_pose_se_dose_s_enleve_et_suit_les_deux_morceaux() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::Importer { chemin: "v.mp4".into(), genre: Genre::Video, duree: 200, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        let ancien = p.ecrire();
        let id = p.clips[0].id;
        let filtrer = |style, force| Action::Filtrer { id, style, force };
        assert!(p.appliquer(filtrer(Some(StyleFiltre::Froid), 1.5)).is_err() && p.appliquer(filtrer(Some(StyleFiltre::Froid), f32::NAN)).is_err());
        let court: Action = serde_json::from_str(&format!(r#"{{"action":"filtrer","id":{id},"style":"noir_et_blanc"}}"#)).unwrap();
        assert_eq!(court, filtrer(Some(StyleFiltre::NoirEtBlanc), 1.0));
        p.appliquer(court).unwrap();
        p.appliquer(Action::Couper { image: 100, id: None }).unwrap();
        assert!(p.clips.iter().all(|c| c.filtre == Some(Filtre { style: StyleFiltre::NoirEtBlanc, force: 1.0 })));
        assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
        assert!(Projet::lire(&p.ecrire().replacen("\"force\": 1.0", "\"force\": 9.0", 1)).is_err());
        p.appliquer(filtrer(None, 1.0)).unwrap();
        assert_eq!(p.clips[0].filtre, None);
        // Un film d'avant les filtres et les transitions se relit pareil.
        let mut v: serde_json::Value = serde_json::from_str(&ancien).unwrap();
        v["version"] = 4.into();
        v["clips"][0].as_object_mut().unwrap().retain(|k, _| k != "filtre" && k != "transition");
        assert_eq!(Projet::lire(&v.to_string()).unwrap().ecrire(), ancien);
    }

    #[test]
    fn sans_force_un_filtre_ne_change_rien() {
        for style in StyleFiltre::TOUS {
            assert_eq!(Filtre { style, force: 0.0 }.matrice(), [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]);
        }
    }
}
