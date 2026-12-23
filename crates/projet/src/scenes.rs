//! Les scènes dans Médias : les poser autant de fois qu'on veut. Des copies liées restent pareilles.
//!
//! Chaque copie est une vraie scène, avec ses propres calques : le dessin, l'export et la timeline
//! n'ont rien à savoir des liens. [`Projet::accorder`] recopie ce qui change de l'une aux autres.

use super::*;
use crate::action::{INTROUVABLE, TEMPS_MAX, TROP_LOIN, verifier_nom};
use serde_json::{Map, Value};

/// Écrit par-dessus `actuel` ce que dit `voulu`, et rien d'autre. Un nombre suffit pour un réglage sans image clé.
pub fn completer(actuel: &mut Value, voulu: Map<String, Value>) -> Result<(), String> {
    for (nom, mut v) in voulu {
        let place = actuel.get_mut(&nom).ok_or(format!("« {nom} » n'existe pas"))?;
        if v.is_number() && place.get("base").is_some() {
            v = serde_json::json!({ "base": v });
        }
        *place = v;
    }
    Ok(())
}

impl Calque {
    /// Un calque écrit en court : sa forme, puis seulement ce qui change d'un calque neuf.
    pub fn lire_court(court: Value) -> Result<Self, String> {
        let Value::Object(court) = court else { return Err("un calque est un objet JSON".into()) };
        let forme = serde_json::from_value(court.get("forme").cloned().unwrap_or_default()).map_err(|e| format!("forme : {e}"))?;
        let mut complet = serde_json::to_value(Self::nouveau(0, 0, 0, forme, None)).map_err(|e| e.to_string())?;
        if forme == Forme::Texte {
            complet["colonne"] = 0.9.into();
        }
        completer(&mut complet, court)?;
        let c: Self = serde_json::from_value(complet).map_err(|e| e.to_string())?;
        c.verifier().map_err(|e| e.to_string())?;
        Ok(c)
    }
}

pub(crate) fn lire_calque<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Calque, D::Error> {
    Calque::lire_court(Value::deserialize(d)?).map_err(serde::de::Error::custom)
}

pub(crate) fn lire_calques<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Calque>, D::Error> {
    let courts = Vec::<Value>::deserialize(d)?;
    if courts.len() > CALQUES_MAX {
        return Err(serde::de::Error::custom("trop de calques"));
    }
    courts.into_iter().map(Calque::lire_court).collect::<Result<_, _>>().map_err(serde::de::Error::custom)
}

/// Au-delà, une scène reçue d'ailleurs serait trop lourde à dessiner.
pub const CALQUES_MAX: usize = 60;

impl Scene {
    pub(crate) fn neuve(id: Id, debut: Images) -> Self {
        Self { id, nom: String::new(), debut, lien: None, rangee: false, element: false }
    }

    /// Les scènes qui ont la même clé sont des copies liées.
    pub fn cle(&self) -> Id {
        self.lien.unwrap_or(self.id)
    }
}

impl Projet {
    /// Les scènes qui sont dans le montage.
    pub fn scenes_posees(&self) -> impl Iterator<Item = &Scene> {
        self.scenes.iter().filter(|s| !s.rangee)
    }

    /// Cette scène est seulement dans Médias.
    pub fn est_rangee(&self, scene: Id) -> bool {
        self.scenes.iter().any(|s| s.id == scene && s.rangee)
    }

    pub fn calques_poses(&self) -> impl Iterator<Item = &Calque> {
        self.calques.iter().filter(|c| !self.est_rangee(c.scene))
    }

    /// Cette scène et ses copies liées.
    pub fn copies(&self, scene: Id) -> impl Iterator<Item = &Scene> {
        let cle = self.scenes.iter().find(|s| s.id == scene).map(Scene::cle);
        self.scenes.iter().filter(move |s| Some(s.cle()) == cle)
    }

    /// Ce que montre Médias : une scène par groupe de copies, dans l'ordre d'arrivée.
    pub fn scenes_de_medias(&self) -> Vec<&Scene> {
        let mut v: Vec<&Scene> = vec![];
        for s in self.scenes.iter().filter(|s| self.element(s.id).is_none()) {
            if v.iter().all(|x| x.cle() != s.cle()) {
                v.push(s);
            }
        }
        v
    }

    /// Les calques d'une scène, sans leurs numéros et comptés depuis son début : deux copies liées ont les mêmes.
    pub fn contenu(&self, scene: Id) -> Vec<Calque> {
        let debut = self.bornes(scene).0;
        let siens = self.calques.iter().filter(|c| c.scene == scene);
        siens.map(|c| Calque { id: 0, scene: 0, debut: c.debut - debut, ..c.clone() }).collect()
    }

    /// Un film qui n'a que cette scène, au même moment.
    pub fn scene_seule(&self, scene: Id) -> Self {
        Self {
            medias: self.medias.clone(),
            scenes: self.scenes.iter().filter(|s| s.id == scene).map(|s| Scene { rangee: false, ..s.clone() }).collect(),
            calques: self.calques.iter().filter(|c| c.scene == scene).cloned().collect(),
            prochain_id: self.prochain_id,
            ..Self::nouveau(self.format)
        }
    }

    pub(crate) fn creer_scene(&mut self, nom: &str, calques: Vec<Calque>, debut: Option<Images>) -> Result<Id, Refus> {
        verifier_nom(nom)?;
        if calques.len() > CALQUES_MAX {
            return Err(Refus("Cette scène a trop de calques."));
        }
        let depart = debut.unwrap_or(0);
        if depart > TEMPS_MAX || calques.iter().any(|c| c.debut > TEMPS_MAX) {
            return Err(TROP_LOIN);
        }
        let id = self.prochain_id;
        let siens: Vec<_> = calques.into_iter().zip(id + 1..).map(|(c, numero)| Calque { id: numero, scene: id, debut: depart + c.debut, ..c }).collect();
        for c in &siens {
            // Un numéro de fichier n'a de sens que dans son film.
            if c.forme == Forme::Image || c.media.is_some() {
                return Err(Refus("Une scène toute prête ne peut pas contenir de photo."));
            }
            c.verifier()?;
        }
        self.prochain_id += 1 + siens.len() as Id;
        self.scenes.push(Scene { nom: nom.trim().to_owned(), rangee: debut.is_none(), ..Scene::neuve(id, depart) });
        self.calques.extend(siens);
        Ok(id)
    }

    /// Met une scène de Médias dans le montage. Rend le numéro de la copie posée.
    pub(crate) fn poser_scene(&mut self, id: Id, debut: Images) -> Result<Id, Refus> {
        let source = self.scenes.iter().find(|s| s.id == id).cloned().ok_or(INTROUVABLE)?;
        let duree = self.bornes(id).1;
        if debut > TEMPS_MAX || debut + duree > TEMPS_MAX {
            return Err(TROP_LOIN);
        }
        // Celle qui attendait dans Médias entre dans le film : inutile d'en faire une de plus.
        if let Some(i) = self.scenes.iter().position(|s| s.cle() == source.cle() && s.rangee) {
            let id = self.scenes[i].id;
            self.scenes[i].rangee = false;
            self.deplacer_scene(id, debut)?;
            return Ok(id);
        }
        let calques = self.contenu(id);
        let neuve = self.id();
        // Une scène commence parfois avant son premier calque.
        self.scenes.push(Scene { id: neuve, debut, lien: Some(source.cle()), ..source });
        for c in calques {
            let id = self.id();
            self.calques.push(Calque { id, scene: neuve, debut: debut + c.debut, ..c });
        }
        Ok(neuve)
    }

    /// Enlève une scène du montage. Elle reste dans Médias.
    pub(crate) fn ranger_scene(&mut self, id: Id) -> Result<(), Refus> {
        let i = self.scenes.iter().position(|s| s.id == id).ok_or(INTROUVABLE)?;
        if self.scenes[i].rangee {
            return Err(Refus("Cette scène est déjà seulement dans Médias."));
        }
        // Un élément n'est pas dans Médias : l'enlever du montage le supprime.
        if self.copies(id).count() > 1 || self.element(id).is_some() {
            self.scenes.remove(i);
            self.calques.retain(|c| c.scene != id);
            return Ok(());
        }
        self.deplacer_scene(id, 0)?;
        self.scenes[i].rangee = true;
        Ok(())
    }

    /// Ses changements ne suivent plus ceux de ses copies.
    pub(crate) fn detacher_scene(&mut self, id: Id) -> Result<(), Refus> {
        let i = self.scenes.iter().position(|s| s.id == id).ok_or(INTROUVABLE)?;
        if self.copies(id).count() < 2 {
            return Err(Refus("Cette scène n'a pas de copie."));
        }
        // Une clé neuve : ses copies portent peut-être son numéro.
        self.scenes[i].lien = Some(self.id());
        Ok(())
    }

    pub(crate) fn deplacer_scene(&mut self, id: Id, debut: Images) -> Result<(), Refus> {
        let (ancien, duree) = self.bornes(id);
        if debut.saturating_add(duree) > TEMPS_MAX {
            return Err(TROP_LOIN);
        }
        self.scenes.iter_mut().filter(|s| s.id == id).for_each(|s| s.debut = debut);
        self.calques.iter_mut().filter(|c| c.scene == id).for_each(|c| c.debut = c.debut - ancien + debut);
        Ok(())
    }

    /// Recopie dans ses copies liées la scène que l'action vient de changer.
    pub(crate) fn accorder(&mut self, avant: &Self) -> Result<(), Refus> {
        let mut faites = vec![];
        for s in avant.scenes.iter().filter(|s| avant.copies(s.id).count() > 1) {
            let Some(ici) = self.scenes.iter().find(|x| x.id == s.id && x.cle() == s.cle()).cloned() else { continue };
            if faites.contains(&s.cle()) || ici.nom == s.nom && self.contenu(s.id) == avant.contenu(s.id) {
                continue;
            }
            faites.push(s.cle());
            let copies: Vec<_> = self.copies(s.id).map(|x| x.id).filter(|x| *x != s.id).collect();
            for copie in copies {
                self.recopier(avant, &ici, copie)?;
            }
        }
        Ok(())
    }

    fn recopier(&mut self, avant: &Self, source: &Scene, copie: Id) -> Result<(), Refus> {
        let numeros = |scene: Id| avant.calques.iter().filter(|c| c.scene == scene).map(|c| c.id).collect::<Vec<_>>();
        let (anciens, siens) = (numeros(source.id), numeros(copie));
        let depart = self.bornes(source.id).0;
        // Un calque ajouté avant le début allonge aussi les copies par la gauche, s'il y a la place.
        let base = (self.bornes(copie).0 + depart).saturating_sub(avant.bornes(source.id).0);
        let calques: Vec<_> = self.calques.iter().filter(|c| c.scene == source.id).cloned().collect();
        let mut neufs = vec![];
        for c in calques {
            // Le même calque garde son numéro : s'il est choisi, il le reste.
            let connu = anciens.iter().position(|x| *x == c.id).and_then(|i| siens.get(i)).copied();
            let c = Calque { id: connu.unwrap_or_else(|| self.id()), scene: copie, debut: base + (c.debut - depart), ..c };
            c.verifier()?;
            neufs.push(c);
        }
        let place = self.calques.iter().position(|c| c.scene == copie).unwrap_or(self.calques.len());
        self.calques.retain(|c| c.scene != copie);
        self.calques.splice(place..place, neufs);
        if let Some(s) = self.scenes.iter_mut().find(|s| s.id == copie) {
            s.nom.clone_from(&source.nom);
            s.debut = base + (source.debut - depart);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rond(debut: Images) -> Calque {
        Calque { duree: 60, ..Calque::nouveau(0, 0, debut, Forme::Rond, None) }
    }

    /// Un film dont la scène « Intro » attend dans Médias, avec deux ronds.
    fn film() -> (Projet, Id) {
        let mut p = Projet::nouveau(Format::Paysage);
        let s = p.appliquer(Action::CreerScene { nom: "Intro".into(), calques: vec![rond(0), rond(30)], debut: None }).unwrap().unwrap();
        (p, s)
    }

    fn debuts(p: &Projet, scene: Id) -> Vec<Images> {
        p.calques.iter().filter(|c| c.scene == scene).map(|c| c.debut).collect()
    }

    /// Le fichier se relit pareil, avec les mêmes contrôles qu'à l'ouverture.
    fn sain(p: &Projet) {
        assert_eq!(&Projet::lire(&p.ecrire()).unwrap(), p);
    }

    #[test]
    fn une_scene_rangee_ne_compte_pas_dans_le_film() {
        let (mut p, s) = film();
        assert_eq!((p.duree(), p.calques_a(10).count(), p.scene_a(10), p.scenes_posees().count()), (0, 0, None, 0));
        assert_eq!((p.bornes(s), p.scene_seule(s).duree(), p.scene_seule(s).calques_a(40).count()), ((0, 90), 90, 2));
        // Un calque ajouté dans le montage ne tombe pas dedans.
        p.appliquer(Action::AjouterCalque { debut: 10, forme: Forme::Fond, scene: None, media: None }).unwrap();
        assert_eq!((p.scenes.len(), debuts(&p, s)), (2, vec![0, 30]));
        sain(&p);
    }

    #[test]
    fn posee_deux_fois_elle_change_partout() {
        let (mut p, s) = film();
        let poser = |p: &mut Projet, debut| p.appliquer(Action::PoserScene { id: s, debut }).unwrap().unwrap();
        assert_eq!(poser(&mut p, 100), s, "celle de Médias entre dans le film");
        let b = poser(&mut p, 500);
        assert_eq!((debuts(&p, s), debuts(&p, b), p.scenes_de_medias().len()), (vec![100, 130], vec![500, 530], 1));

        let mut c = p.calques.iter().find(|c| c.scene == b).unwrap().clone();
        let numeros: Vec<_> = p.calques.iter().map(|c| c.id).collect();
        (c.couleur, c.duree) = ([1, 2, 3], 45);
        p.appliquer(Action::ModifierCalque { calque: c }).unwrap();
        assert!(p.calques.iter().filter(|c| c.couleur == [1, 2, 3] && c.duree == 45).map(|c| c.debut).eq([100, 500]));
        assert_eq!(p.calques.iter().map(|c| c.id).collect::<Vec<_>>(), numeros, "les calques gardent leurs numéros");

        // Ajouter, enlever, étirer, renommer : tout suit.
        p.appliquer(Action::AjouterCalque { debut: 520, forme: Forme::Coeur, scene: Some(b), media: None }).unwrap();
        assert_eq!(debuts(&p, s), [100, 130, 120]);
        p.appliquer(Action::EtirerScene { id: s, duree: 60 }).unwrap();
        assert_eq!((p.bornes(s).1, p.bornes(b)), (60, (500, 60)));
        p.appliquer(Action::Renommer { id: b, nom: "Début".into() }).unwrap();
        assert!(p.scenes.iter().all(|s| s.nom == "Début"));
        let premier = p.calques.iter().find(|c| c.scene == s).unwrap().id;
        p.appliquer(Action::Supprimer { id: premier }).unwrap();
        assert_eq!((debuts(&p, s), debuts(&p, b)), (vec![130, 120], vec![530, 520]));
        // Déplacer l'une ne déplace pas l'autre.
        p.appliquer(Action::Deplacer { id: b, debut: 700 }).unwrap();
        assert_eq!((p.bornes(s).0, p.bornes(b).0), (100, 700));
        sain(&p);
    }

    #[test]
    fn un_calque_avant_le_debut_suit_aussi() {
        let (mut p, s) = film();
        for debut in [100, 5] {
            p.appliquer(Action::PoserScene { id: s, debut }).unwrap();
        }
        let b = p.scenes[1].id;
        let c = p.calques.iter().find(|c| c.scene == s).unwrap().id;
        p.appliquer(Action::Deplacer { id: c, debut: 90 }).unwrap();
        assert_eq!((debuts(&p, s), debuts(&p, b)), (vec![90, 130], vec![0, 40]), "pas de place avant 0 : la copie s'allonge à droite");
        sain(&p);
    }

    #[test]
    fn rendre_independante_enlever_du_montage_et_dupliquer() {
        let (mut p, s) = film();
        assert!(p.appliquer(Action::DetacherScene { id: s }).is_err());
        for debut in [0, 200, 400] {
            p.appliquer(Action::PoserScene { id: s, debut }).unwrap();
        }
        let (b, c) = (p.scenes[1].id, p.scenes[2].id);
        // La première : les autres portent son numéro comme clé.
        p.appliquer(Action::DetacherScene { id: s }).unwrap();
        p.appliquer(Action::Renommer { id: s, nom: "Seule".into() }).unwrap();
        assert_eq!(p.scenes.iter().map(|s| s.nom.as_str()).collect::<Vec<_>>(), ["Seule", "Intro", "Intro"]);
        assert_eq!((p.copies(s).count(), p.copies(b).count(), p.scenes_de_medias().len()), (1, 2, 2));

        p.appliquer(Action::RangerScene { id: b }).unwrap();
        assert_eq!((p.scenes.len(), p.calques.len()), (2, 4), "il reste une copie : celle-ci s'en va");
        p.appliquer(Action::RangerScene { id: c }).unwrap();
        assert_eq!((p.est_rangee(c), p.bornes(c), p.duree()), (true, (0, 90), 90), "la dernière retourne dans Médias");
        assert!(p.appliquer(Action::RangerScene { id: c }).is_err());

        let d = p.appliquer(Action::Dupliquer { id: c }).unwrap().unwrap();
        assert_eq!((p.est_rangee(d), p.bornes(d).0, p.copies(d).count()), (true, 0, 1), "une copie libre");
        sain(&p);
    }

    #[test]
    fn coller_garde_le_lien_seulement_si_rien_n_a_change() {
        let (mut p, s) = film();
        p.appliquer(Action::PoserScene { id: s, debut: 0 }).unwrap();
        let m = p.copier(&[s]);
        let coller = |p: &mut Projet, image| p.appliquer(Action::Coller { morceaux: m.clone(), image, scene: None }).unwrap().unwrap();
        let b = coller(&mut p, 300);
        assert_eq!(p.copies(b).count(), 2);
        let c = p.calques[0].id;
        p.appliquer(Action::ReglerCalque { id: c, propriete: Propriete::X, valeur: 0.1, image: None }).unwrap();
        let ancienne = coller(&mut p, 600);
        assert_eq!((p.copies(ancienne).count(), p.copies(s).count()), (1, 2), "ce qui a été copié avant le changement reste tel quel");
        sain(&p);
    }

    #[test]
    fn un_refus_ne_change_rien_meme_avec_des_copies() {
        let (mut p, s) = film();
        for debut in [0, TEMPS_MAX - 90] {
            p.appliquer(Action::PoserScene { id: s, debut }).unwrap();
        }
        let avant = p.clone();
        let photo = Calque { forme: Forme::Image, ..rond(0) };
        for a in [
            Action::PoserScene { id: s, debut: TEMPS_MAX },
            Action::PoserScene { id: 99, debut: 0 },
            Action::RangerScene { id: 99 },
            // La copie de la fin du film n'a pas la place.
            Action::AjouterCalque { debut: 300, forme: Forme::Rond, scene: Some(s), media: None },
            Action::CreerScene { nom: "a\nb".into(), calques: vec![], debut: None },
            Action::CreerScene { nom: String::new(), calques: vec![rond(0); CALQUES_MAX + 1], debut: None },
            Action::CreerScene { nom: String::new(), calques: vec![photo], debut: None },
            Action::CreerScene { nom: String::new(), calques: vec![Calque { media: Some(1), ..rond(0) }], debut: None },
            Action::CreerScene { nom: String::new(), calques: vec![rond(u32::MAX)], debut: Some(5) },
        ] {
            assert!(p.appliquer(a.clone()).is_err(), "{a:?}");
            assert_eq!(p, avant, "{a:?}");
        }
    }

    #[test]
    fn un_film_d_avant_les_copies_s_ouvre_a_l_identique() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::AjouterCalque { debut: 30, forme: Forme::Rond, scene: None, media: None }).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&p.ecrire()).unwrap();
        for cle in ["lien", "rangee"] {
            v["scenes"][0].as_object_mut().unwrap().remove(cle).unwrap();
        }
        assert_eq!(Projet::lire(&v.to_string()).unwrap(), p);
        assert_eq!((p.duree(), p.scenes_de_medias().len()), (180, 1));
        v["scenes"][0]["lien"] = 4_000_000_000_u32.into();
        assert!(Projet::lire(&v.to_string()).is_err(), "une clé folle est refusée");
    }

    #[test]
    fn un_calque_s_ecrit_en_court() {
        let c = Calque::lire_court(serde_json::json!({"forme": "texte", "texte": "Salut", "taille": 0.3, "x": {"base": 0.5, "cles": [{"t": 3.0, "valeur": 0.2, "courbe": [0.0, 0.0, 1.0, 1.0]}]}})).unwrap();
        assert_eq!((c.texte.as_str(), c.taille.base, c.x.cles.len(), c.y.base), ("Salut", 0.3, 1, 0.5));
        for faux in [r#"{"forme":"texte","couleure":1}"#, r#"{"forme":"dragon"}"#, r#"{"texte":"a"}"#, r#"{"forme":"rond","taille":99}"#, "3"] {
            assert!(Calque::lire_court(serde_json::from_str(faux).unwrap()).is_err(), "{faux}");
        }
    }

    #[test]
    fn la_photo_d_une_scene_rangee_ne_se_retire_pas() {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::Importer { chemin: "p.png".into(), genre: Genre::Image, duree: 0, a_du_son: false, bruitage: None, proportion: 1.0, calque: Some(0) }).unwrap();
        let (media, scene) = (p.medias[0].id, p.scenes[0].id);
        p.appliquer(Action::RangerScene { id: scene }).unwrap();
        assert_eq!((p.medias_utiles().count(), p.sert(media)), (0, true), "l'export n'en a pas besoin, la scène si");
        assert!(p.appliquer(Action::RetirerMedia { id: media }).is_err());
        sain(&p);
    }
}
