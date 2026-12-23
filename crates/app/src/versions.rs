//! Garder une version du film, la retrouver, dupliquer un film.

use crate::confort::erreur;
use crate::dossier;
use crate::etat::{Etat, Fenetre, Page};
use crate::icones as ic;
use crate::theme::{Allure, bouton, mot};
use partage::versions::{self, Version};
use rune::{El, TextEdit, col, row};
use rune_kit::TextInput;

const PLEIN: &str = "La version n'a pas pu être gardée : le disque est plein ou bloqué. Rien n'a changé.";

impl Etat {
    pub fn voir_versions(&mut self) {
        self.confort.versions = versions::liste(&self.nom);
        // Prêt à taper un nom : Entrée garde la version.
        self.confort.texte = TextEdit::default();
        self.confort.texte.focused = true;
        self.ouvrir_fenetre(Fenetre::Versions);
    }

    /// Garde le film tel qu'il est, avec le nom tapé dans la fenêtre.
    pub fn garder_version(&mut self) {
        let nom = self.confort.texte.text.clone();
        if self.garder_sous(&nom) {
            self.confort.texte = TextEdit::default();
        }
    }

    fn garder_sous(&mut self, nom: &str) -> bool {
        self.confort.erreur = None;
        // Un film tout neuf n'est pas encore sur le disque : ses versions y seraient seules.
        self.film_change();
        if !self.enregistrer() {
            self.confort.erreur = Some(PLEIN.into());
            return false;
        }
        match versions::garder(&self.nom, nom, self.projet()) {
            Ok(v) => {
                self.confort.versions.insert(0, v);
                true
            }
            Err(e) => {
                dossier::noter(&format!("version non gardée : {e}"));
                self.confort.erreur = Some(PLEIN.into());
                false
            }
        }
    }

    fn lire_version(&mut self, v: &Version) -> Option<projet::Projet> {
        v.lire().inspect_err(|e| {
            dossier::noter(&format!("version illisible : {e}"));
            self.confort.erreur = Some("Cette version n'a pas pu être lue. Votre film n'a pas changé.".into());
        }).ok()
    }

    /// Remet le film comme dans cette version. L'état d'avant est d'abord gardé, et « Annuler » le rend aussi.
    pub fn revenir_a(&mut self, v: &Version) {
        let Some(p) = self.lire_version(v) else { return };
        let deja = self.confort.versions.iter().any(|v| v.lire().is_ok_and(|p| p == *self.projet()));
        if !deja && !self.garder_sous("Avant le retour en arrière") {
            return;
        }
        self.jouer(false);
        self.film.revenir(p);
        self.choisir(None);
        self.film_change();
        if self.page == Page::Motion && self.scene.is_none() {
            self.scene = self.projet().scenes_de_medias().first().map(|s| s.id);
        }
        self.preparer_fichiers();
        self.voir_tout();
        self.fermer_fenetre();
        if self.enregistrer() && self.message.is_none() {
            self.annoncer("Le film est revenu à cette version. « Annuler » rend l'état d'avant.");
        }
    }

    /// Ouvre cette version dans un film à part. Celui-ci ne change pas.
    pub fn rouvrir(&mut self, v: &Version) {
        let Some(p) = self.lire_version(v) else { return };
        if !self.enregistrer() {
            return;
        }
        match versions::nouveau_film(&self.nom, &p) {
            Ok(nom) => self.ouvrir(&nom),
            Err(e) => {
                dossier::noter(&format!("version non rouverte : {e}"));
                self.confort.erreur = Some("Le nouveau film n'a pas pu être créé : le disque est plein ou bloqué.".into());
            }
        }
    }

    pub fn dupliquer_film(&mut self, nom: &str) {
        match versions::dupliquer(nom) {
            Ok(neuf) => {
                self.annoncer(format!("« {neuf} » est prêt."));
                self.lister_les_films();
            }
            Err(e) => {
                dossier::noter(&format!("film non dupliqué : {e}"));
                self.dire(format!("« {nom} » n'a pas pu être dupliqué."));
            }
        }
    }
}

/// « il y a 3 jours ».
// shortcut: la bibliothèque standard ne connaît pas l'heure locale, montrer la date quand une dépendance la donnera.
pub fn age(quand: u64) -> String {
    let maintenant = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64);
    let minutes = maintenant.saturating_sub(quand) / 60_000;
    let dire = |n: u64, un: &str, des: &str| format!("il y a {n} {}", if n > 1 { des } else { un });
    match minutes {
        0 => "à l'instant".into(),
        1..60 => dire(minutes, "minute", "minutes"),
        60..1440 => dire(minutes / 60, "heure", "heures"),
        _ => dire(minutes / 1440, "jour", "jours"),
    }
}

pub fn fenetre(s: &Etat) -> El {
    let th = &s.theme;
    let mut c = col().gap(12.0)
        .child(mot("Une version est une copie du film, comme il est maintenant. Vous pourrez y revenir quand vous voudrez.", 15.0, 500.0, th.encre).wrap())
        .child(row().w_full().gap(8.0).items_center()
            .child(TextInput::new(&s.confort.texte).label("Nom de la version, si vous voulez").placeholder("Nom, si vous voulez").width(Some(370.0))
                .on_edit(|s: &mut Etat| &mut s.confort.texte).on_submit(|s: &mut Etat, _| s.garder_version()).build(&th.kit).key("versions/nom"))
            .child(bouton("versions/garder", Some(&ic::PLUS), "Garder une version").allure(Allure::Fort).el(th, |s: &mut Etat| s.garder_version())))
        .children(erreur(s));
    if s.confort.versions.is_empty() {
        return c.child(mot("Aucune version gardée pour ce film.", 15.0, 500.0, th.attenue));
    }
    for v in &s.confort.versions {
        let (retour, neuf) = (v.clone(), v.clone());
        let quand = age(v.quand);
        let (titre, dessous) = if v.nom.is_empty() { (quand, None) } else { (v.nom.clone(), Some(quand)) };
        let cle = |quoi: &str| format!("versions/{quoi}/{}", v.quand);
        c = c.child(row().key(cle("ligne")).w_full().min_h(52.0).pl(12.0).pr(7.0).py(7.0).gap(8.0).items_center().fill(th.champ)
            .child(col().grow(1.0).min_w(0.0)
                .child(mot(titre.as_str(), 15.0, 600.0, th.encre).truncate().help_when_truncated(titre.as_str()))
                .children(dessous.map(|d| mot(d, 13.0, 500.0, th.attenue))))
            .child(bouton(&cle("retour"), None, "Revenir à celle-ci").el(th, move |s: &mut Etat| s.revenir_a(&retour)))
            .child(bouton(&cle("neuf"), None, "Rouvrir en nouveau film").el(th, move |s: &mut Etat| s.rouvrir(&neuf))));
    }
    c
}

#[cfg(test)]
mod tests {
    #[test]
    fn age() {
        let il_y_a = |minutes: u64| super::age(std::time::UNIX_EPOCH.elapsed().unwrap().as_millis() as u64 - minutes * 60_000);
        assert_eq!([0, 1, 59, 60, 150, 1440, 9000].map(il_y_a), ["à l'instant", "il y a 1 minute", "il y a 59 minutes", "il y a 1 heure", "il y a 2 heures", "il y a 1 jour", "il y a 6 jours"]);
    }
}
