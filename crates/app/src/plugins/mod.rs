//! Les plugins dans Studio : les installer, leur donner la parole un à la fois, et couper ceux qui tombent en panne.

mod vue;

pub use vue::{accepter, boutons_motion, fenetre, onglet, palettes, retirer};

use crate::dossier;
use crate::etat::{Etat, Fenetre, Onglet, Page};
use crate::theme::Theme;
use crate::travaux::Fait;
use plugins::{Composant, Demande, EXTENSION, Evenement, Magasin, Panne, Plugin, Reponse, Valeur, Valeurs, executer};
use projet::ScenePrete;
use rune::{FileDialogOptions, TextEdit, Tx};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::time::Duration;

/// Un panneau se recalcule au plus deux fois par seconde.
const PAUSE: f64 = 0.5;

pub struct Plugins {
    pub magasin: Magasin,
    /// Lu, montré, pas encore accepté.
    pub examine: Option<(Plugin, Vec<u8>)>,
    pub panneaux: HashMap<String, Vec<Composant>>,
    /// Ce que la personne a réglé dans chaque panneau.
    valeurs: HashMap<String, Valeurs>,
    /// Les champs de texte des panneaux.
    pub champs: HashMap<(String, String), TextEdit>,
    file: VecDeque<(String, Demande)>,
    en_cours: bool,
    /// Les panneaux décrivent un film qui a changé.
    vieux: bool,
    prochain: f64,
}

impl Default for Plugins {
    fn default() -> Self {
        Self { magasin: Magasin::absent(), examine: None, panneaux: HashMap::new(), valeurs: HashMap::new(), champs: HashMap::new(), file: VecDeque::new(), en_cours: false, vieux: false, prochain: 0.0 }
    }
}

impl Plugins {
    /// Les réglages d'un panneau : ceux de la personne, sinon ceux du plugin.
    fn valeurs(&self, id: &str) -> Valeurs {
        let normales = self.panneaux.get(id).into_iter().flatten().filter_map(Composant::valeur).map(|(c, v)| (c.to_owned(), v));
        let mut v: Valeurs = normales.collect();
        // Un réglage qui n'est plus dans le panneau ne compte plus.
        v.extend(self.valeurs.get(id).into_iter().flatten().filter(|(c, _)| self.panneaux.get(id).is_none() || v.contains_key(*c)).map(|(c, v)| (c.clone(), v.clone())).collect::<Vec<_>>());
        v
    }

    /// Un plugin a de quoi remplir l'onglet du montage.
    pub fn a_un_onglet(&self) -> bool {
        self.magasin.actifs().any(|p| p.panneau || p.boutons.iter().any(|b| b.ou.contains(&plugins::Ou::Montage)))
    }

    /// Les scènes toutes prêtes des plugins.
    pub fn scenes(&self) -> impl Iterator<Item = &ScenePrete> {
        self.magasin.actifs().flat_map(|p| p.scenes.iter())
    }

    fn oublier(&mut self, id: &str) {
        self.panneaux.remove(id);
        self.valeurs.remove(id);
        self.champs.retain(|(p, _), _| p != id);
        self.file.retain(|(p, _)| p != id);
    }
}

pub fn est_un_plugin(f: &Path) -> bool {
    f.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

impl Etat {
    /// Au démarrage. Aucun script ne travaille ici.
    pub fn ouvrir_les_plugins(&mut self, sans: bool) {
        self.plugins.magasin = Magasin::ouvrir(dossier::donnees().join("plugins"), sans);
        self.remettre_le_theme();
    }

    /// Le thème choisi : celui d'un plugin, sinon clair ou sombre.
    pub fn remettre_le_theme(&mut self) {
        let du_plugin = self.plugins.magasin.theme().map(Theme::du_plugin);
        self.theme = du_plugin.unwrap_or_else(|| Theme::nouveau(self.gouts.sombre));
    }

    pub fn voir_les_plugins(&mut self) {
        self.jouer(false);
        self.ouvrir_fenetre(Fenetre::Plugins);
    }

    pub fn choisir_un_plugin(&mut self, tx: &mut Tx) {
        let o = FileDialogOptions { title: "Installer un plugin".into(), filters: vec![("Plugins de Studio".to_owned(), vec![EXTENSION.to_owned()])], ..Default::default() };
        tx.open_files(o, |s: &mut Self, r, _| match r {
            Ok(Some(f)) => if let Some(f) = f.first() { s.examiner_un_plugin(f) },
            Ok(None) => {}
            Err(e) => {
                dossier::noter(&format!("fenêtre des plugins : {e}"));
                s.confort.erreur = Some("La fenêtre n'a pas pu s'ouvrir. Glissez le fichier du plugin directement dans Studio.".into());
            }
        });
    }

    /// Lit le fichier et montre ce qu'il peut faire. Rien n'est installé avant l'accord.
    pub fn examiner_un_plugin(&mut self, f: &Path) {
        self.jouer(false);
        match Magasin::examiner(f) {
            Ok(p) => {
                self.plugins.examine = Some(p);
                self.ouvrir_fenetre(Fenetre::Plugin);
            }
            Err(e) => {
                dossier::noter(&format!("plugin refusé : {e}"));
                self.ouvrir_fenetre(Fenetre::Plugins);
                self.confort.erreur = Some(e);
            }
        }
    }

    pub fn accepter_le_plugin(&mut self) {
        let Some((p, octets)) = self.plugins.examine.take() else { return };
        self.plugins.oublier(&p.id);
        self.ouvrir_fenetre(Fenetre::Plugins);
        if let Err(e) = self.plugins.magasin.installer(&octets) {
            self.confort.erreur = Some(e);
            return;
        }
        dossier::noter(&format!("plugin installé : {}", p.id));
        self.plugins_changes();
    }

    pub fn activer_un_plugin(&mut self, id: &str, actif: bool) {
        self.confort.erreur = None;
        let r = self.plugins.magasin.activer(id, actif);
        self.plugins.oublier(id);
        self.plugins_changes();
        if let Err(e) = r {
            self.confort.erreur = Some(e);
        }
    }

    pub fn retirer_un_plugin(&mut self, id: &str) {
        self.confort.erreur = None;
        let r = self.plugins.magasin.retirer(id);
        self.plugins.oublier(id);
        self.ouvrir_fenetre(Fenetre::Plugins);
        self.plugins_changes();
        if let Err(e) = r {
            self.confort.erreur = Some(e);
        }
    }

    pub fn prendre_le_theme(&mut self, id: Option<&str>) {
        if let Err(e) = self.plugins.magasin.choisir_theme(id) {
            self.confort.erreur = Some(e);
        }
        self.remettre_le_theme();
    }

    fn plugins_changes(&mut self) {
        self.remettre_le_theme();
        self.plugins.vieux = true;
        if self.onglet == Onglet::Plugins && !self.plugins.a_un_onglet() {
            self.onglet = Onglet::Medias;
        }
    }

    /// Ce qui attendait parlait du film d'avant.
    pub fn plugins_au_nouveau_film(&mut self) {
        self.plugins.file.clear();
        self.plugins.panneaux.clear();
        self.plugins.vieux = true;
    }

    /// Une fermeture normale n'est pas une panne du plugin qui travaillait.
    pub fn quitter_les_plugins(&mut self) {
        if std::mem::take(&mut self.plugins.en_cours) {
            self.plugins.magasin.finir();
        }
    }

    /// Le film a changé : les panneaux ouverts se recalculeront.
    pub fn panneaux_a_revoir(&mut self) {
        self.plugins.vieux = true;
    }

    pub fn regler_un_plugin(&mut self, id: &str, cle: &str, v: Valeur) {
        self.plugins.valeurs.entry(id.to_owned()).or_default().insert(cle.to_owned(), v);
        self.plugins.vieux = true;
    }

    pub fn prevenir_les_plugins(&mut self, quoi: Evenement) {
        let ids: Vec<_> = self.plugins.magasin.actifs().filter(|p| p.evenements.contains(&quoi)).map(|p| p.id.clone()).collect();
        for id in ids {
            self.demander_au_plugin(&id, Demande::Evenement(quoi));
        }
    }

    pub fn demander_au_plugin(&mut self, id: &str, d: Demande) {
        let demande = (id.to_owned(), d);
        if !self.plugins.file.contains(&demande) {
            self.plugins.file.push_back(demande);
        }
        self.faire_travailler_un_plugin();
    }

    /// Un seul script à la fois, sur son propre fil : l'interface n'attend jamais.
    fn faire_travailler_un_plugin(&mut self) {
        let Some(t) = &self.travaux else { return };
        if self.plugins.en_cours || self.accueil {
            return;
        }
        let Some((id, d)) = self.plugins.file.pop_front() else { return };
        let Some(plugin) = self.plugins.magasin.actifs().find(|p| p.id == id).cloned() else { return };
        let (film, valeurs) = (ia::decrire(self.projet(), self.position, self.choix), self.plugins.valeurs(&id));
        let nom = self.nom.clone();
        self.plugins.magasin.commencer(&id);
        t.a_part(move || {
            let r = executer(&plugin, &d, film, &valeurs);
            Fait::Plugin(id, d, nom, r)
        });
        self.plugins.en_cours = true;
    }

    pub fn plugin_a_repondu(&mut self, id: String, d: Demande, film: String, r: Result<Reponse, Panne>) {
        self.plugins.magasin.finir();
        self.plugins.en_cours = false;
        // Coupé ou retiré pendant qu'il travaillait : sa réponse ne compte plus.
        let nom = self.plugins.magasin.actifs().find(|p| p.id == id).map(|p| p.nom.clone());
        if let Some(nom) = nom {
            match r {
                Err(Panne::Film) => {
                    if d != Demande::Panneau {
                        self.dire("Ce film est trop long pour les plugins.");
                    }
                }
                Err(p) => {
                    dossier::noter(&format!("plugin {id} coupé : {p:?}"));
                    self.plugins.magasin.couper(&id, &format!("Coupé : {p}."));
                    self.plugins.oublier(&id);
                    self.plugins_changes();
                    self.dire(format!("Le plugin « {nom} » a été coupé : {p}. Il n'a rien changé cette fois."));
                }
                Ok(r) if d == Demande::Panneau => self.panneau_recu(&id, r.panneau),
                // Le film a été fermé entre-temps.
                Ok(_) if self.accueil || film != self.nom => {}
                Ok(r) => self.suivre_le_plugin(&nom, r, matches!(d, Demande::Evenement(_))),
            }
        }
        self.faire_travailler_un_plugin();
    }

    fn panneau_recu(&mut self, id: &str, panneau: Vec<Composant>) {
        for c in &panneau {
            if let Composant::Champ { id: champ, valeur, .. } = c {
                self.plugins.champs.entry((id.to_owned(), champ.clone())).or_insert_with(|| TextEdit::new(valeur.clone()));
            }
        }
        self.plugins.panneaux.insert(id.to_owned(), panneau);
    }

    /// Ses demandes passent les mêmes contrôles que celles de l'assistant, sur le film tel qu'il est maintenant.
    fn suivre_le_plugin(&mut self, nom: &str, r: Reponse, tout_seul: bool) {
        if !r.actions.is_empty() {
            match ia::resoudre(self.projet(), &r.actions) {
                Ok((actions, _)) => self.lot_ia(actions),
                Err(e) => {
                    dossier::noter(&format!("plugin {nom}, demande refusée : {e}"));
                    return self.dire(format!("« {nom} » n'a rien changé : ce qu'il demande n'est pas possible sur ce film."));
                }
            }
        }
        match r.dire {
            Some(t) => self.annoncer(format!("{nom} : {t}")),
            None if tout_seul && !r.actions.is_empty() => self.annoncer(format!("« {nom} » a modifié le film. « Annuler » remet tout.")),
            None => {}
        }
    }

    /// Recalcule les panneaux qu'on voit, quand plus rien ne bouge.
    pub fn plugins_battre(&mut self, t: f64, tx: &mut Tx) {
        if let Some(attente) = self.revoir_les_panneaux(t) {
            tx.wake_after(Duration::from_secs_f64(attente));
        }
    }

    /// Secondes à attendre s'il est trop tôt.
    fn revoir_les_panneaux(&mut self, t: f64) -> Option<f64> {
        let visible = self.page == Page::Montage && self.onglet == Onglet::Plugins && !self.accueil;
        if !visible || !self.plugins.vieux || self.joue || self.glisse.is_some() || self.plugins.en_cours {
            return None;
        }
        if t < self.plugins.prochain {
            return Some(self.plugins.prochain - t);
        }
        (self.plugins.vieux, self.plugins.prochain) = (false, t + PAUSE);
        let ids: Vec<_> = self.plugins.magasin.actifs().filter(|p| p.panneau).map(|p| p.id.clone()).collect();
        for id in ids {
            self.demander_au_plugin(&id, Demande::Panneau);
        }
        None
    }
}

/// Des plugins dans un dossier à part, pour les captures.
pub fn demo(s: &mut Etat, installes: bool) {
    let mut m = Magasin::ouvrir(std::env::temp_dir().join(format!("studio-plugins-{}", std::process::id())), false);
    for e in plugins::EXEMPLES.into_iter().filter(|_| installes) {
        m.installer(e.as_bytes()).expect("un exemple livré est correct");
    }
    s.plugins.magasin = m;
    // Le même chemin que pour de vrai, sans attendre sur un autre fil.
    let panneaux: Vec<_> = s.plugins.magasin.actifs().filter(|p| p.panneau).cloned().collect();
    for p in panneaux {
        let film = ia::decrire(s.projet(), s.position, s.choix);
        let r = executer(&p, &Demande::Panneau, film, &s.plugins.valeurs(&p.id)).expect("un exemple livré marche");
        s.panneau_recu(&p.id, r.panneau);
    }
}

/// Un clic sur un bouton de plugin, sans attendre.
pub fn demo_clic(s: &mut Etat, id: &str, bouton: &str) {
    let p = s.plugins.magasin.actifs().find(|p| p.id == id).cloned().expect("installé par la démo");
    let film = ia::decrire(s.projet(), s.position, s.choix);
    let r = executer(&p, &Demande::Clic(bouton.into()), film, &s.plugins.valeurs(id)).expect("un exemple livré marche");
    s.suivre_le_plugin(&p.nom, r, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::{Action, Forme};
    use std::sync::Arc;

    fn etat(dossier: &str, plugin: serde_json::Value) -> Etat {
        let d = crate::etat::tests::dossier_d_essai().join(dossier);
        let _ = std::fs::remove_dir_all(&d);
        let mut s = Etat::nouveau(Arc::default());
        s.plugins.magasin = Magasin::ouvrir(d, false);
        s.plugins.magasin.installer(plugin.to_string().as_bytes()).unwrap();
        s.travaux = Some(crate::travaux::Travaux::demarrer(Arc::new(|| {})));
        s.agir(Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None });
        s
    }

    fn attendre(s: &mut Etat) {
        while s.plugins.en_cours {
            match s.travaux.as_ref().unwrap().fait() {
                Some(Fait::Plugin(id, d, film, r)) => s.plugin_a_repondu(id, d, film, r),
                _ => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }

    fn plugin(script: &str) -> serde_json::Value {
        serde_json::json!({ "studio": 1, "id": "essai", "nom": "Essai", "description": "Pour voir.", "boutons": [{ "id": "ok", "nom": "Ok", "ou": ["montage"] }], "script": script })
    }

    #[test]
    fn un_clic_change_le_film_en_une_etape() {
        let mut s = etat("plugin-clic", plugin(r#"fn clic(id, film, valeurs) { #{ dire: "fait", actions: [#{ action: "ajouter_calque", debut: 0, forme: "fond" }, #{ action: "renommer", id: -1, nom: "Fond" }] } }"#));
        s.demander_au_plugin("essai", Demande::Clic("ok".into()));
        assert!(s.plugins.en_cours);
        attendre(&mut s);
        assert_eq!((s.projet().calques.len(), s.confort.annonce.as_ref().unwrap().0.as_str()), (2, "Essai : fait"));
        s.annuler();
        assert_eq!(s.projet().calques.len(), 1, "un seul Annuler");
    }

    #[test]
    fn une_panne_coupe_le_plugin_et_laisse_le_film() {
        let mut s = etat("plugin-panne", plugin("fn clic(id, film, valeurs) { loop {} }"));
        let avant = s.projet().clone();
        s.demander_au_plugin("essai", Demande::Clic("ok".into()));
        attendre(&mut s);
        assert!(s.projet() == &avant && s.plugins.magasin.actifs().count() == 0);
        assert!(s.message.as_ref().unwrap().contains("trop lent"));
        s.demander_au_plugin("essai", Demande::Clic("ok".into()));
        assert!(!s.plugins.en_cours, "coupé, il ne travaille plus");
    }

    #[test]
    fn un_film_ouvert_previent_le_plugin() {
        let mut p = plugin("fn evenement(nom, film) { #{ dire: `${nom} ${film.calques.len()}` } }");
        p["boutons"] = serde_json::json!([]);
        p["evenements"] = serde_json::json!(["film_ouvert"]);
        let mut s = etat("plugin-evenement", p);
        s.prevenir_les_plugins(Evenement::ImportFini);
        assert!(!s.plugins.en_cours, "il ne l'a pas demandé");
        s.prevenir_les_plugins(Evenement::FilmOuvert);
        attendre(&mut s);
        assert_eq!(s.confort.annonce.as_ref().unwrap().0, "Essai : film_ouvert 1");
    }

    #[test]
    fn au_lancement_suivant_le_panneau_se_remplit() {
        let mut p = plugin("fn clic(id, film, valeurs) {} fn panneau(film, valeurs) { [#{ genre: \"titre\", texte: `${film.calques.len()}` }] }");
        p["panneau"] = true.into();
        etat("plugin-relance", p);
        let mut s = Etat::nouveau(Arc::default());
        let d = crate::etat::tests::dossier_d_essai().join("plugin-relance");
        s.plugins.magasin = Magasin::ouvrir(d.clone(), false);
        s.travaux = Some(crate::travaux::Travaux::demarrer(Arc::new(|| {})));
        s.nouveau_film(projet::Format::Paysage, Page::Montage);
        s.onglet = Onglet::Plugins;
        assert_eq!(s.revoir_les_panneaux(10.0), None);
        assert!(s.plugins.en_cours, "le panneau est demandé sans rien toucher");
        // Fermer maintenant n'est pas une panne.
        assert!(d.join("en-cours.txt").exists());
        s.quitter_les_plugins();
        assert_eq!(Magasin::ouvrir(d, false).actifs().count(), 1);
    }

    #[test]
    fn une_demande_interdite_ne_change_rien() {
        let mut s = etat("plugin-interdit", plugin(r#"fn clic(id, film, valeurs) { [#{ action: "ajouter_calque", debut: 0, forme: "fond" }, #{ action: "importer", chemin: "/etc/passwd", genre: "video", duree: 90, a_du_son: false }] }"#));
        let avant = s.projet().clone();
        s.demander_au_plugin("essai", Demande::Clic("ok".into()));
        attendre(&mut s);
        assert!(s.projet() == &avant && s.message.as_ref().unwrap().contains("rien changé"));
        assert_eq!(s.plugins.magasin.actifs().count(), 1, "se tromper de film n'est pas une panne");
    }
}
