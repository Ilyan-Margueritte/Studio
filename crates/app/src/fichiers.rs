//! Les fichiers du film : les importer, voir ceux qui manquent, les retrouver ou les retirer.

use crate::dossier;
use crate::etat::{Etat, Fichier, nom};
use crate::icones as ic;
use crate::theme::{bouton, mot};
use crate::travaux::{Demande, Fait};
use media::VIGNETTE_TOUTES_LES;
use projet::{Action, Genre, Id, Images, Media, Piste};
use rune::{El, FileDialogOptions, Pixels, Tx, col, row};
use std::path::{Path, PathBuf};

/// La copie légère d'une vidéo.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Copie {
    #[default]
    Inconnue,
    /// Part déjà faite.
    EnCours(f32),
    Prete,
    Ratee,
}

/// Un import en cours, et où il doit arriver : la personne a pu changer de film ou de page entre-temps.
pub struct Import {
    numero: u32,
    pub film: String,
    /// `Sons` pour un bruitage.
    piste: Piste,
    /// Demandé depuis la page Motion : une photo devient un calque.
    motion: bool,
    position: Images,
}

impl Import {
    fn viser(&self, a: &mut Action) {
        if let Action::Importer { genre, bruitage, calque, .. } = a {
            if *genre == Genre::Son && self.piste == Piste::Sons {
                *bruitage = Some(self.position);
            }
            if *genre == Genre::Image && self.motion {
                *calque = Some(self.position);
            }
        }
    }
}

pub fn extensions(genre: Genre) -> Vec<String> {
    let v: &[&str] = match genre {
        Genre::Image => &["png", "jpg", "jpeg", "webp", "bmp"],
        Genre::Son => &["mp3", "wav", "m4a", "aac", "ogg", "flac", "wma"],
        Genre::Video => &["mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv", "gif"],
    };
    v.iter().map(|e| (*e).to_owned()).collect()
}

impl Etat {
    /// Importe pour le film ouvert. `piste` : `Sons` pose les sons à la tête de lecture.
    pub fn importer_sur(&mut self, fichiers: &[PathBuf], piste: Piste) {
        if let Some(f) = fichiers.iter().find(|f| crate::plugins::est_un_plugin(f)) {
            return self.examiner_un_plugin(f);
        }
        if self.accueil {
            self.nouveau_film(self.format_neuf, crate::etat::Page::Montage);
        }
        // Le film d'avant n'a pas pu être enregistré : on y est encore.
        if self.accueil {
            return;
        }
        // Un film neuf n'est pas encore sur le disque : l'import doit l'y trouver si on le quitte avant.
        if !dossier::chemin(&self.nom).exists() {
            self.a_enregistrer = true;
            self.enregistrer();
        }
        let Some(t) = &self.travaux else { return };
        for f in fichiers {
            self.numero_import += 1;
            let motion = self.page == crate::etat::Page::Motion;
            self.imports.push(Import { numero: self.numero_import, film: self.nom.clone(), piste, motion, position: self.position });
            t.demander(Demande::Importer(self.numero_import, f.clone()));
        }
    }

    pub fn import_recu(&mut self, numero: u32, f: PathBuf, r: Result<Action, String>) {
        let Some(i) = self.imports.iter().position(|i| i.numero == numero) else { return };
        let import = self.imports.remove(i);
        let mut a = match r {
            Ok(a) => a,
            Err(e) => {
                dossier::noter(&format!("import refusé : {e}"));
                return self.dire(format!("{} n'a pas pu être importé. Essayez avec un autre fichier (MP4, PNG, MP3…).", nom(&f)));
            }
        };
        import.viser(&mut a);
        if self.accueil || import.film != self.nom {
            if let Some(t) = &self.travaux {
                t.demander(Demande::Ranger(import.film, f, a));
            }
            return;
        }
        let dans_un_calque = matches!(a, Action::Importer { calque: Some(_), .. });
        let premier = self.projet().duree() == 0;
        let sur_motion = self.page == crate::etat::Page::Motion;
        let id = if dans_un_calque && sur_motion { self.importer_dans_la_scene(a) } else { self.agir(a) };
        self.montrer_l_arrivee(id);
        if dans_un_calque && sur_motion {
            self.suivre_la_scene();
        } else if sur_motion && id.is_some() {
            self.dire("Ce fichier est dans le montage. Seules les photos vont dans Motion.");
        }
        self.preparer_fichiers();
        if premier {
            self.voir_tout();
        }
        if id.is_some() {
            self.prevenir_les_plugins(plugins::Evenement::ImportFini);
        }
    }

    /// Une photo choisie dans Motion entre dans la scène ouverte, même si elle n'est pas dans le montage.
    pub fn importer_dans_la_scene(&mut self, a: Action) -> Option<Id> {
        if self.scene.is_none() {
            self.nouvelle_scene();
        }
        let (scene, debut) = (self.scene, self.position);
        // `Importer` pose la photo dans le montage : on regarde où, pour l'en enlever aussitôt.
        let mut essai = self.projet().clone();
        let avant = essai.scenes.len();
        let r = essai.appliquer(a.clone()).map(|id| (id, essai.medias.last().map(|m| m.id)));
        let (id, media) = match r {
            Ok((Some(id), media)) => (id, media),
            r => return self.apres(r.map(|_| None), false),
        };
        let de_trop = if essai.scenes.len() > avant { essai.scenes.last().map_or(id, |s| s.id) } else { id };
        let lot = vec![a, Action::AjouterCalque { debut, forme: projet::Forme::Image, scene, media }, Action::Supprimer { id: de_trop }];
        let r = self.film.lot(lot);
        self.apres(r, false).get(1).copied().flatten()
    }

    /// Un import est arrivé dans un film qui n'est plus ouvert.
    pub fn import_range(&mut self, film: String, f: &Path, r: Result<(), String>) {
        match r {
            Ok(()) => {
                self.annoncer(format!("{} est ajouté à « {film} ».", nom(f)));
                if let Some(t) = &self.travaux {
                    t.demander(Demande::Miniature(film));
                }
            }
            Err(e) => {
                dossier::noter(&format!("import non rangé : {e}"));
                self.dire(format!("{} devait aller dans « {film} », mais ce film n'a pas pu être modifié. Rouvrez-le et importez de nouveau.", nom(f)));
            }
        }
    }

    /// Demande ce qui manque pour chaque fichier du film, et si chacun est toujours à sa place.
    pub fn preparer_fichiers(&mut self) {
        let Some(t) = &self.travaux else { return };
        for m in &self.film.projet().medias {
            let connu = self.fichiers.get(&m.chemin).is_some_and(|f| !f.absent);
            if connu {
                t.demander(Demande::Verifier(m.chemin.clone()));
            } else {
                self.fichiers.entry(m.chemin.clone()).or_default();
                t.demander(Demande::Preparer(m.chemin.clone(), m.genre, m.a_du_son));
            }
        }
    }

    pub fn absent(&self, m: &Media) -> bool {
        self.fichiers.get(&m.chemin).is_some_and(|f| f.absent)
    }

    fn absents(&self) -> usize {
        self.projet().medias.iter().filter(|m| self.absent(m)).count()
    }

    pub fn fichier_present(&mut self, f: PathBuf, la: bool) {
        let fiche = self.fichiers.entry(f.clone()).or_default();
        let nouveau = !la && !fiche.absent;
        fiche.absent = !la;
        if nouveau && self.projet().medias_utiles().any(|m| m.chemin == f) {
            self.dire(format!("Fichier introuvable : {}. Il a été déplacé ou effacé. Dans l'onglet Médias ou Sons du montage, cliquez sur « Retrouver ».", nom(&f)));
        }
    }

    pub fn vignette_recue(&mut self, f: PathBuf, rang: usize, v: Vec<u8>) {
        let duree = self.projet().medias.iter().find(|m| m.chemin == f).map_or(0, |m| m.duree);
        let fiche = self.fichiers.entry(f).or_default();
        // La première image, prise en avance, laisse la place.
        fiche.vignettes.truncate(rang);
        fiche.vignettes.push(vignette(v));
        let faite = (rang + 1) as f32 * (VIGNETTE_TOUTES_LES * 30) as f32;
        fiche.copie = Copie::EnCours((faite / duree.max(1) as f32).min(0.99));
    }

    /// Part faite des copies légères de ce film, s'il en reste à faire.
    pub fn preparation(&self) -> Option<f32> {
        let p = self.projet();
        let parts: Vec<_> = (p.medias.iter().filter(|m| m.genre == Genre::Video))
            .filter_map(|m| match self.fichiers.get(&m.chemin)?.copie {
                Copie::EnCours(part) if !self.absent(m) => Some((part, m.duree as f32)),
                _ => None,
            })
            .collect();
        let total: f32 = parts.iter().map(|x| x.1).sum();
        (!parts.is_empty()).then(|| parts.iter().map(|x| x.0 * x.1).sum::<f32>() / total.max(1.0))
    }

    /// Demande où est passé un fichier.
    pub fn demander_ou_est(&mut self, id: Id, tx: &mut Tx) {
        let Some(m) = self.projet().media(id) else { return };
        let genre = match m.genre {
            Genre::Video => "Vidéos",
            Genre::Image => "Photos",
            Genre::Son => "Sons",
        };
        let o = FileDialogOptions {
            title: format!("Où est {} ?", nom(&m.chemin)),
            filters: vec![(genre.into(), extensions(m.genre))],
            ..Default::default()
        };
        tx.open_file(o, move |s: &mut Self, r, _| match r {
            Ok(Some(f)) => s.retrouver(id, f),
            Ok(None) => {}
            Err(e) => {
                dossier::noter(&format!("fenêtre pour retrouver un fichier : {e}"));
                s.dire("La fenêtre n'a pas pu s'ouvrir. Réessayez.");
            }
        });
    }

    fn retrouver(&mut self, id: Id, f: PathBuf) {
        let (p, film) = (self.projet().clone(), self.nom.clone());
        if let Some(t) = &self.travaux {
            t.a_part(move || Fait::Retrouve(film, film::retrouver(&p, id, &f)));
        }
    }

    pub fn fichiers_retrouves(&mut self, film: &str, r: Result<Vec<Action>, String>) {
        if self.accueil || film != self.nom {
            return;
        }
        match r.and_then(|a| self.film.lot(a).map_err(|e| e.to_string())) {
            Ok(ids) => {
                self.film_change();
                self.preparer_fichiers();
                self.annoncer(match ids.len() {
                    1 => "Le fichier est retrouvé.".into(),
                    n => format!("{n} fichiers sont retrouvés : ils étaient dans le même dossier."),
                });
            }
            Err(e) => self.dire(e),
        }
    }
}

pub fn vignette(rgba: Vec<u8>) -> Pixels {
    Pixels::from_rgba(media::LARGEUR_VIGNETTE, media::HAUTEUR_VIGNETTE, rgba)
}

/// Ce qui se passe avec les fichiers, en haut des onglets Médias et Sons.
pub fn nouvelles(s: &Etat) -> Vec<El> {
    let th = &s.theme;
    let mut v = vec![];
    if s.imports.iter().any(|i| i.film == s.nom) {
        v.push(mot("Import en cours…", 15.0, 600.0, th.encre));
    }
    if let Some(part) = s.preparation() {
        v.push(col().w_full().gap(3.0).role("status")
            .child(mot(format!("Préparation de la lecture fluide… {:.0} %", part * 100.0), 15.0, 600.0, th.encre).wrap())
            .child(mot("Vous pouvez déjà monter votre film.", 14.0, 500.0, th.attenue)));
    }
    let n = s.absents();
    if n > 0 {
        let phrase = if n == 1 { "Un fichier est introuvable.".into() } else { format!("{n} fichiers sont introuvables.") };
        v.push(col().w_full().padding(10.0).gap(3.0).fill(th.choix).role("alert")
            .child(mot(phrase, 15.0, 700.0, th.sur_choix))
            .child(mot("Cliquez sur « Retrouver », puis choisissez-le là où il est maintenant.", 14.0, 500.0, th.sur_choix).wrap()));
    }
    v
}

/// Boutons sous un fichier : le retrouver s'il manque, le retirer s'il ne sert pas.
pub fn boutons(s: &Etat, m: &Media, large: f32) -> Option<El> {
    let (th, id) = (&s.theme, m.id);
    let mut b = vec![];
    if s.absent(m) {
        b.push(bouton(&format!("media/{id}/retrouver"), None, "Retrouver").el(th, move |s: &mut Etat, tx: &mut Tx| s.demander_ou_est(id, tx)).w(large));
    }
    if !s.projet().sert(id) {
        b.push(bouton(&format!("media/{id}/retirer"), None, "Retirer").el(th, move |s: &mut Etat| _ = s.agir(Action::RetirerMedia { id })).w(large));
    }
    (!b.is_empty()).then(|| row().flex_wrap().gap(4.0).children(b))
}

pub const PAS_DE_SON: &str = "Pas de son : vérifiez le casque ou les enceintes";

/// Ce qui se passe pendant la lecture, dans la barre sous l'image : une place fixe, rien ne bouge.
pub fn etat_de_lecture(s: &Etat, large: bool) -> El {
    let th = &s.theme;
    let place = row().grow(1.0).min_w(0.0).gap(6.0).items_center();
    if !large {
        return place;
    }
    if s.sans_son {
        return place.role("status").label(PAS_DE_SON).child(rune::icon(&ic::MUET, 18.0).color(th.encre))
            .child(mot(PAS_DE_SON, 14.0, 600.0, th.encre).truncate().grow(1.0).min_w(0.0));
    }
    match s.preparation() {
        Some(part) => place.child(mot(format!("Préparation de la lecture fluide… {:.0} %", part * 100.0), 14.0, 500.0, th.attenue).truncate().grow(1.0).min_w(0.0)),
        None => place,
    }
}

impl Fichier {
    /// Mot sous une vidéo quand sa lecture n'est pas encore, ou pas du tout, fluide.
    pub fn mot_de_la_copie(&self) -> Option<String> {
        match self.copie {
            _ if self.absent => None,
            Copie::EnCours(part) => Some(format!("Préparation {:.0} %", part * 100.0)),
            Copie::Ratee => Some("Lecture moins fluide".into()),
            Copie::Inconnue | Copie::Prete => None,
        }
    }
}
