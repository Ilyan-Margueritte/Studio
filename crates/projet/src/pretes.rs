//! Des scènes toutes prêtes : celles de Studio, et celles qu'un plugin apporte.

use super::*;
use crate::scenes::lire_calques;

/// Une scène à créer, écrite pour une image large.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenePrete {
    pub nom: String,
    /// Hauteur qui ne bouge pas quand l'image devient verticale : 0,5 pour le milieu.
    #[serde(default = "milieu")]
    pub ancre: f64,
    #[serde(deserialize_with = "lire_calques")]
    pub calques: Vec<Calque>,
}

fn milieu() -> f64 {
    0.5
}

impl ScenePrete {
    /// De quoi la ranger dans Médias. Dans une image verticale, les écarts entre calques restent les mêmes.
    pub fn creer(&self, format: Format) -> Action {
        let mut calques = self.calques.clone();
        if format == Format::Portrait {
            const RAPPORT: f64 = 16.0 / 9.0;
            let ancre = if self.ancre.is_finite() { self.ancre.clamp(0.0, 1.0) } else { 0.5 };
            for c in &mut calques {
                for (p, centre, fois) in [(Propriete::X, 0.5, RAPPORT), (Propriete::Y, ancre, 1.0 / RAPPORT)] {
                    let l = p.limites();
                    let place = |v: f64| ((centre + (v - centre) * fois).clamp(*l.start(), *l.end()) * 1e4).round() / 1e4;
                    let v = c.valeur_mut(p);
                    v.base = place(v.base);
                    v.cles.iter_mut().for_each(|k| k.valeur = place(k.valeur));
                }
            }
        }
        Action::CreerScene { nom: self.nom.clone(), calques, debut: None }
    }
}

/// Les scènes livrées avec Studio.
pub fn pretes() -> Vec<ScenePrete> {
    serde_json::from_str(include_str!("pretes.json")).expect("vérifié par un essai")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_scene_prete_se_cree_dans_les_deux_formats() {
        let toutes = pretes();
        assert_eq!(toutes.len(), 8);
        for s in &toutes {
            for format in [Format::Paysage, Format::Portrait] {
                let mut p = Projet::nouveau(format);
                let id = p.appliquer(s.creer(format)).unwrap().unwrap();
                assert!((90..=180).contains(&p.bornes(id).1), "{}", s.nom);
                assert!(p.calques.iter().all(|c| c.duree >= 30), "{}", s.nom);
                p.appliquer(Action::PoserScene { id, debut: 0 }).unwrap();
                assert_eq!(Projet::lire(&p.ecrire()).unwrap(), p);
            }
        }
        let bas = toutes.iter().find(|s| s.ancre != 0.5).unwrap();
        let Action::CreerScene { calques, .. } = bas.creer(Format::Portrait) else { unreachable!() };
        assert_eq!(calques[0].y.base, 0.82, "un bas d'écran reste en bas");
    }
}
