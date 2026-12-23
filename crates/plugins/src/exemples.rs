//! Les plugins livrés avec Studio. Aucun n'est installé d'avance.

pub const EXEMPLES: [&str; 3] = [
    include_str!("../exemples/nuit-d-ete.studioplugin"),
    include_str!("../exemples/generique.studioplugin"),
    include_str!("../exemples/trajets.studioplugin"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Composant, Demande, Plugin, Valeur, Valeurs, executer};
    use projet::{Action, Format, Forme, Projet};
    use serde_json::Value;

    fn plugin(i: usize) -> Plugin {
        Plugin::lire(EXEMPLES[i].as_bytes()).unwrap()
    }

    /// Un clic, et le film une fois ses demandes faites.
    fn clic(p: &Plugin, bouton: &str, film: &Projet, choisi: Option<u32>, valeurs: &Valeurs) -> (Option<String>, Vec<Value>, Projet) {
        let r = executer(p, &Demande::Clic(bouton.into()), ia::decrire(film, 0, choisi), valeurs).unwrap();
        let apres = if r.actions.is_empty() { film.clone() } else { ia::resoudre(film, &r.actions).unwrap().1 };
        (r.dire, r.actions, apres)
    }

    #[test]
    fn nuit_d_ete_a_ses_scenes_ses_palettes_et_son_theme() {
        let p = plugin(0);
        assert_eq!((p.scenes.len(), p.palettes.len(), p.theme.is_some(), p.agit()), (2, 2, true, false));
    }

    #[test]
    fn le_generique_se_cree_dans_medias() {
        let p = plugin(1);
        for format in [Format::Paysage, Format::Portrait] {
            let film = Projet::nouveau(format);
            let r = executer(&p, &Demande::Panneau, ia::decrire(&film, 0, None), &Valeurs::new()).unwrap();
            let mut v: Valeurs = r.panneau.iter().filter_map(Composant::valeur).map(|(c, v)| (c.to_owned(), v)).collect();
            let (_, _, apres) = clic(&p, "creer", &film, None, &v);
            assert_eq!((apres.scenes.len(), apres.est_rangee(apres.scenes[0].id), apres.calques.len()), (1, true, 5));
            v.insert("noms".into(), Valeur::Texte(" , ".into()));
            assert!(clic(&p, "creer", &film, None, &v).1.is_empty(), "aucun nom : rien n'est créé");
        }
    }

    #[test]
    fn un_trajet_se_calcule_une_fois_et_reste_dans_le_film() {
        let p = plugin(2);
        for (format, duree) in [(Format::Paysage, 150), (Format::Portrait, 9000), (Format::Paysage, 6)] {
            let mut film = Projet::nouveau(format);
            let id = film.appliquer(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None }).unwrap().unwrap();
            let mut c = film.calques[0].clone();
            c.duree = duree;
            film.appliquer(Action::ModifierCalque { calque: c }).unwrap();
            for b in &p.boutons {
                let c = &clic(&p, &b.id, &film, Some(id), &Valeurs::new()).2.calques[0];
                assert!((1..=70).contains(&c.y.cles.len()), "{} : {}", b.id, c.y.cles.len());
                assert!(c.y.cles.iter().all(|k| (-0.2..1.2).contains(&k.valeur)), "{}", b.id);
            }
            assert!(clic(&p, "rond", &film, None, &Valeurs::new()).0.unwrap().contains("choisissez"));
        }
    }
}
