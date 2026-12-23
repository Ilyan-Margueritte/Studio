//! La fenêtre « Paramètres » : ce que Studio retient d'un film à l'autre.

use crate::etat::{Etat, Fenetre};
use crate::icones as ic;
use crate::theme::{bouton, mot};
use crate::travaux::Fait;
use projet::Format;
use rune::{El, FileDialogOptions, Tx, col, row};

pub fn bouton_parametres(s: &Etat) -> El {
    bouton("parametres", Some(&ic::REGLAGES), "").aide("Paramètres").el(&s.theme, |s: &mut Etat| s.voir_parametres())
}

impl Etat {
    pub fn voir_parametres(&mut self) {
        self.ouvrir_fenetre(Fenetre::Parametres);
        self.confort.place = None;
        if let Some(t) = &self.travaux {
            t.a_part(|| {
                let copies = std::fs::read_dir(partage::donnees().join("copies"));
                Fait::Place(copies.into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum())
            });
        }
    }

    fn choisir_dossier(&mut self, tx: &mut Tx) {
        let o = FileDialogOptions { title: "Dossier des vidéos".into(), directory: self.gouts.videos.clone(), ..Default::default() };
        tx.open_folder(o, |s: &mut Self, r, _| match r {
            Ok(Some(d)) => {
                s.gouts.videos = Some(d);
                s.gouts.garder();
            }
            Ok(None) => {}
            Err(e) => {
                crate::dossier::noter(&format!("choix du dossier : {e}"));
                s.confort.erreur = Some("La fenêtre de choix n'a pas pu s'ouvrir. Réessayez.".into());
            }
        });
    }
}

const TELECHARGER: &str = "https://ilyan-margueritte.github.io/Studio/telecharger.html";

/// « 850 Mo », « 1,2 Go ».
fn taille(octets: u64) -> String {
    let mo = octets as f64 / 1e6;
    if mo < 1000.0 { format!("{mo:.0} Mo") } else { format!("{:.1} Go", mo / 1000.0).replace('.', ",") }
}

pub fn fenetre(s: &Etat) -> El {
    let th = &s.theme;
    let g = &s.gouts;
    let ligne = |nom: &'static str, contenu: El| {
        row().w_full().gap(12.0).items_center().child(mot(nom, 15.0, 600.0, th.encre).w(168.0).shrink_by(0.0)).child(contenu.grow(1.0).min_w(0.0).gap(8.0).items_center())
    };
    let choix = |cle: &'static str, nom: &'static str, choisi: bool, f: fn(&mut Etat)| {
        bouton(cle, None, nom).fort_si(choisi).el(th, f).role("radio").checked(choisi)
    };
    let vertical = s.format_neuf == Format::Portrait;
    let videos = g.videos.as_ref().map_or("Le dernier utilisé".into(), |d| d.file_name().unwrap_or(d.as_os_str()).to_string_lossy().into_owned());
    let place = s.confort.place.map_or("Calcul…".into(), |p| format!("{}. Elles rendent la lecture fluide.", taille(p)));
    let version = match &s.maj {
        Some(p) => format!("Studio {}. La version {} s'installera à la fermeture.", env!("CARGO_PKG_VERSION"), p.version),
        None if cfg!(windows) => format!("Studio {}. Il se met à jour tout seul.", env!("CARGO_PKG_VERSION")),
        None => match &s.version_disponible {
            Some(v) => format!("Studio {}. La version {v} existe.", env!("CARGO_PKG_VERSION")),
            None => format!("Studio {}. Il vous dira quand une nouvelle version existe.", env!("CARGO_PKG_VERSION")),
        },
    };
    col().gap(10.0)
        .children(crate::confort::erreur(s))
        .child(ligne("Thème", row()
            .child(choix("param/sombre", "Sombre", g.sombre && !g.comme_le_pc, |s| s.choisir_theme(true, false)))
            .child(choix("param/clair", "Clair", !g.sombre && !g.comme_le_pc, |s| s.choisir_theme(false, false)))
            .child(choix("param/pc", "Comme le PC", g.comme_le_pc, |s| s.choisir_theme(s.confort.pc_sombre.get().unwrap_or(s.theme.sombre), true)))))
        .child(ligne("Nouveaux films", row()
            .child(choix("param/large", "Large", !vertical, |s| s.format_neuf = Format::Paysage))
            .child(choix("param/vertical", "Vertical", vertical, |s| s.format_neuf = Format::Portrait))))
        .child(ligne("Qualité des vidéos", row()
            .child(choix("param/belle", "Belle (1080p)", !s.leger, |s| s.leger = false))
            .child(choix("param/rapide", "Plus rapide (720p)", s.leger, |s| s.leger = true))))
        .child(ligne("Dossier des vidéos", row()
            .child(bouton("param/dossier", None, "Choisir…").aide("Choisir le dossier proposé pour vos vidéos").el(th, |s: &mut Etat, tx: &mut Tx| s.choisir_dossier(tx)))
            .child(mot(videos.as_str(), 15.0, 500.0, th.attenue).truncate().min_w(0.0).help_when_truncated(videos.as_str()))))
        .child(ligne("Mouvements de Studio", row()
            .child(choix("param/anime", "Tous", !g.calme, |s| s.calmer(false)))
            .child(choix("param/calme", "Le moins possible", g.calme, |s| s.calmer(true)))))
        .child(ligne("Aimant", row()
            .child(choix("param/aimant", "Activé", s.aimant, |s| s.aimant = true))
            .child(choix("param/libre", "Coupé", !s.aimant, |s| s.aimant = false))))
        .child(ligne("Sous-titres et IA", row().child(bouton("param/ecoute", None, "Régler l'écoute").el(th, |s: &mut Etat| s.ouvrir_fenetre(Fenetre::Parole)))
            .child(bouton("param/ia", None, "Choisir l'assistant").aide("Installer, connecter ou changer l'assistant du Studio IA").el(th, |s: &mut Etat| {
                s.ouvrir_ia();
                s.ouvrir_les_assistants();
            }))))
        .child(ligne("Plugins", row().child(bouton("param/plugins", None, "Voir les plugins").aide("Ajouter des scènes, des couleurs et des outils à Studio").el(th, |s: &mut Etat| s.voir_les_plugins()))))
        .child(ligne("Copies légères", row().h(32.0).child(mot(place, 15.0, 500.0, th.attenue).wrap())))
        .child(mot(version, 14.0, 500.0, th.attenue).wrap())
        .children(s.version_disponible.is_some().then(|| row().child(bouton("param/telecharger", None, "Télécharger la nouvelle version")
            .aide("Ouvrir la page de téléchargement de Studio").el(th, |_: &mut Etat, tx: &mut Tx| _ = tx.open_url(TELECHARGER)))))
}

impl Etat {
    fn calmer(&mut self, calme: bool) {
        self.gouts.calme = calme;
        self.gouts.garder();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn taille() {
        assert_eq!([0, 850_000_000, 1_240_000_000].map(super::taille), ["0 Mo", "850 Mo", "1,2 Go"]);
    }
}
