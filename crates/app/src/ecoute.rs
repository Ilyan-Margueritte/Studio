//! Sous-titres automatiques, et le choix de qui écoute : ce PC, ou un service en ligne.

use crate::confort::deplie;
use crate::etat::{Etat, Fenetre};
use crate::icones as ic;
use crate::theme::{Allure, bouton, mot};
use crate::travaux::Fait;
use crate::vue::bloc;
use parole::{MODELE_OCTETS, Parole, Phrase, Reglages, SERVICES};
use projet::{Action, Id};
use rune::{El, TextEdit, col, el, row};
use rune_kit::TextInput;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const LARGE: f32 = 480.0;

#[derive(Clone, Copy, PartialEq)]
enum Travail {
    Telecharge,
    Ecoute,
}

/// Ce que montre la fenêtre et ce qui tourne en fond.
pub struct Ecoute {
    module: Parole,
    pub en_ligne: bool,
    /// L'adresse et le modèle du service sont montrés.
    avance: bool,
    adresse: TextEdit,
    modele: TextEdit,
    cle: TextEdit,
    erreur: Option<String>,
    travail: Option<Travail>,
    stop: Arc<AtomicBool>,
}

impl Ecoute {
    pub fn nouveau() -> Self {
        let module = Parole::nouveau(partage::donnees().join("parole"));
        let r = module.reglages();
        Self {
            module,
            en_ligne: r.en_ligne,
            avance: false,
            adresse: TextEdit::new(r.adresse),
            modele: TextEdit::new(r.modele),
            cle: TextEdit::new(r.cle),
            erreur: None,
            travail: None,
            stop: Arc::default(),
        }
    }

    fn reglages(&self) -> Reglages {
        let t = |e: &TextEdit| e.text.trim().to_owned();
        Reglages { en_ligne: self.en_ligne, adresse: t(&self.adresse), modele: t(&self.modele), cle: t(&self.cle) }
    }

    pub fn occupe(&self) -> bool {
        self.travail.is_some()
    }

    pub fn arreter(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Etat {
    pub fn sous_titrer(&mut self) {
        if self.ecoute.occupe() {
            return;
        }
        let p = self.projet();
        let medias: Vec<_> = (p.medias.iter())
            .filter(|m| m.a_du_son && p.clips.iter().any(|c| c.media == m.id))
            .map(|m| (m.id, m.chemin.clone()))
            .collect();
        if medias.is_empty() {
            return self.dire("Il n'y a pas de vidéo avec du son dans ce film.");
        }
        if !self.ecoute.module.prete(&self.ecoute.module.reglages()) {
            self.fenetre = Some(Fenetre::Parole);
            return;
        }
        let (module, nom) = (self.ecoute.module.clone(), self.nom.clone());
        self.lancer_parole(Travail::Ecoute, move |stop| {
            let r = medias.into_iter().map(|(id, f)| Ok((id, module.ecouter(&f, stop)?))).collect();
            Fait::Paroles(nom, r)
        });
    }

    fn lancer_parole(&mut self, t: Travail, f: impl FnOnce(&AtomicBool) -> Fait + Send + 'static) {
        self.ecoute.stop = Arc::default();
        self.ecoute.erreur = None;
        if let Some(travaux) = &self.travaux {
            self.ecoute.travail = Some(t);
            let stop = self.ecoute.stop.clone();
            travaux.a_part(move || f(&stop));
        }
    }

    pub fn paroles_recues(&mut self, film: &str, r: Result<Vec<(Id, Vec<Phrase>)>, String>) {
        self.ecoute.travail = None;
        match r {
            // Demandé par la personne : rien à lui apprendre.
            Err(_) if self.ecoute.stop.load(Ordering::Relaxed) => {}
            Err(e) => self.dire(format!("Les sous-titres n'ont pas pu être faits. {e}")),
            Ok(_) if film != self.nom => self.dire(format!("Les sous-titres étaient pour « {film} ». Rouvrez-le et recommencez.")),
            Ok(dit) => {
                let titres = parole::sous_titres(self.projet(), &dit);
                let n = titres.len();
                if n == 0 {
                    return self.dire("Aucune parole n'a été entendue dans ce film.");
                }
                self.agir(Action::AjouterSousTitres { titres });
                if self.message.is_some() {
                    return;
                }
                self.annoncer(format!("{n} sous-titres ajoutés. Relisez-les : cliquez sur l'un d'eux pour le corriger."));
            }
        }
    }

    pub fn modele_recu(&mut self, r: Result<(), String>) {
        self.ecoute.travail = None;
        if let Err(e) = r
            && !self.ecoute.stop.load(Ordering::Relaxed)
        {
            crate::dossier::noter(&format!("modèle de parole : {e}"));
            self.ecoute.erreur = Some("Le téléchargement n'a pas réussi. Vérifiez internet et la place sur le disque, puis réessayez.".into());
        }
    }

    fn enregistrer_parole(&mut self) {
        match self.ecoute.module.regler(&self.ecoute.reglages()) {
            Ok(()) => {
                self.ecoute.erreur = None;
                self.fenetre = None;
                self.annoncer("C'est réglé. « Sous-titres automatiques » est dans l'onglet Titres.");
            }
            Err(e) => self.ecoute.erreur = Some(e),
        }
    }
}

/// Bouton de l'onglet Titres.
pub fn bouton_sous_titres(s: &Etat) -> El {
    let th = &s.theme;
    let c = col().w_full().gap(6.0);
    if s.ecoute.travail == Some(Travail::Ecoute) {
        return c.child(mot("Écoute en cours… Vous pouvez continuer à travailler.", 15.0, 600.0, th.encre).wrap())
            .child(bouton("parole/arreter", None, "Arrêter l'écoute").el(th, |s: &mut Etat| s.ecoute.arreter()));
    }
    c.child(bouton("parole/lancer", Some(&ic::SON), "Sous-titres automatiques").actif(s.projet().duree() > 0).el(th, |s: &mut Etat| s.sous_titrer()).w_full())
        .child(bouton("parole/regler", None, "Régler l'écoute").el(th, |s: &mut Etat| s.fenetre = Some(Fenetre::Parole)).w_full())
}

pub fn fenetre(s: &Etat) -> El {
    let th = &s.theme;
    let e = &s.ecoute;
    let phrase = |t: &str| mot(t, 16.0, 500.0, th.encre).wrap();
    let choix = |cle: &'static str, titre: &'static str, en_ligne: bool| {
        bouton(cle, None, titre).fort_si(e.en_ligne == en_ligne).el(th, move |s: &mut Etat| {
            s.ecoute.en_ligne = en_ligne;
            s.ecoute.erreur = None;
        })
    };
    let mut c = col().gap(14.0)
        .child(phrase("Studio peut écrire ce qui est dit dans vos vidéos. Qui doit écouter ?"))
        .child(row().gap(8.0).child(choix("parole/ici", "Ce PC", false)).child(choix("parole/en-ligne", "Un service en ligne", true)));
    if let Some(m) = &e.erreur {
        c = c.child(row().w(LARGE).px(12.0).py(8.0).fill(th.choix).role("alert").child(mot(m.as_str(), 15.0, 600.0, th.sur_choix).wrap()));
    }
    let garder = || bouton("parole/garder", None, "Enregistrer").allure(Allure::Fort).el(th, |s: &mut Etat| s.enregistrer_parole());
    if e.en_ligne {
        let champ = |cle: &'static str, nom: &'static str, t: &TextEdit, f: fn(&mut Etat) -> &mut TextEdit, secret: bool| {
            let champ = TextInput::new(t).label(nom).width(Some(LARGE)).on_edit(f);
            let champ = if secret { champ.secure() } else { champ };
            bloc(th, nom, champ.build(&th.kit).key(cle))
        };
        return c.child(phrase("Le son de vos vidéos sera envoyé à ce service. C'est rapide, mais il faut un compte chez lui, parfois payant."))
            .child(row().gap(8.0).children(SERVICES.into_iter().map(|(nom, adresse, modele)| {
                bouton(nom, None, nom).fort_si(e.adresse.text == adresse).el(th, move |s: &mut Etat| {
                    (s.ecoute.adresse, s.ecoute.modele) = (TextEdit::new(adresse), TextEdit::new(modele));
                })
            })))
            .child(champ("parole/cle", "Clé API", &e.cle, |s| &mut s.ecoute.cle, true))
            .child(row().child(bouton("parole/avance", Some(if e.avance { &ic::BAS } else { &ic::DROITE }), "Avancé").el(th, |s: &mut Etat| s.ecoute.avance = !s.ecoute.avance)))
            .children(e.avance.then(|| deplie(th, col().w_full().gap(12.0)
                .child(champ("parole/adresse", "Adresse du service", &e.adresse, |s| &mut s.ecoute.adresse, false))
                .child(champ("parole/modele", "Modèle", &e.modele, |s| &mut s.ecoute.modele, false)), "parole/reglages")))
            .child(row().child(garder()).key("parole/fin"));
    }
    c = c.child(phrase("Gratuit et privé : rien ne sort de votre PC. C'est plus lent, surtout sur un petit PC."));
    if e.travail == Some(Travail::Telecharge) {
        let part = (e.module.recus() as f32 / MODELE_OCTETS as f32).min(1.0);
        return c.child(el().w(LARGE).h(14.0).fill(th.ligne).role("progressbar").label(format!("{:.0} %", part * 100.0))
                .child(el().absolute(0.0, 0.0).size(LARGE * part, 14.0).fill(th.exporter)))
            .child(phrase(&format!("Téléchargement : {:.0} %. Vous pouvez fermer cette fenêtre.", part * 100.0)))
            .child(row().child(bouton("parole/annuler", None, "Arrêter").el(th, |s: &mut Etat| s.ecoute.arreter())));
    }
    if e.module.prete(&Reglages::default()) {
        return c.child(phrase("Tout est installé.")).child(row().child(garder()));
    }
    c.child(row().child(bouton("parole/telecharger", Some(&ic::EXPORTER), "Télécharger (190 Mo)").allure(Allure::Fort).actif(!e.occupe()).el(th, |s: &mut Etat| {
        let module = s.ecoute.module.clone();
        s.lancer_parole(Travail::Telecharge, move |stop| Fait::Modele(module.installer(stop)));
    })))
}
