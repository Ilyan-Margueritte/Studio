//! Ce qui change entre deux films, en phrases. Calculé ici, jamais cru sur parole.

use projet::{Action, Calque, Clip, Forme, Format, Genre, Id, Images, Musique, Piste, Projet, StyleFiltre, Titre, Transition};

pub fn temps(i: Images) -> String {
    let s = f64::from(i) / f64::from(projet::IMAGES_PAR_SECONDE);
    if s >= 60.0 {
        return format!("{} min {:02} s", (s / 60.0) as u32, (s % 60.0) as u32);
    }
    let t = format!("{s:.1}").replace('.', ",");
    format!("{} s", t.strip_suffix(",0").unwrap_or(&t))
}

fn court(t: &str) -> String {
    let ligne = t.split_whitespace().collect::<Vec<_>>().join(" ");
    match ligne.char_indices().nth(40) {
        Some((i, _)) => format!("«\u{a0}{}…\u{a0}»", &ligne[..i]),
        None => format!("«\u{a0}{ligne}\u{a0}»"),
    }
}

fn nom_piste(p: Piste) -> &'static str {
    match p {
        Piste::Titres => "des titres",
        Piste::Motion => "Motion",
        Piste::Video => "vidéo",
        Piste::Sons => "des sons",
        Piste::Musique => "de la musique",
    }
}

fn nom_forme(c: &Calque) -> String {
    match c.forme {
        Forme::Texte => court(&c.texte),
        Forme::Rond => "un rond".into(),
        Forme::Carre => "un carré".into(),
        Forme::Fond => "un fond".into(),
        Forme::Triangle => "un triangle".into(),
        Forme::Etoile => "une étoile".into(),
        Forme::Fleche => "une flèche".into(),
        Forme::Image => "une photo".into(),
        Forme::Trait => "un trait".into(),
        Forme::Anneau => "un anneau".into(),
        Forme::Cadre => "un cadre".into(),
        Forme::Coeur => "un cœur".into(),
        Forme::Bulle => "une bulle".into(),
        Forme::Hexagone => "un hexagone".into(),
        Forme::Sourire => "un sourire".into(),
        Forme::Feu => "une flamme".into(),
        Forme::Eclair => "un éclair".into(),
        Forme::Soleil => "un soleil".into(),
        Forme::Couronne => "une couronne".into(),
        Forme::Cloche => "une cloche".into(),
        Forme::Coche => "une coche".into(),
        Forme::Croix => "une croix".into(),
        Forme::Etincelles => "des étincelles".into(),
        Forme::Lueur => "une lueur".into(),
        Forme::Camera => "la caméra".into(),
    }
}

fn nom_filtre(s: StyleFiltre) -> &'static str {
    match s {
        StyleFiltre::Chaud => "chaud",
        StyleFiltre::Froid => "froid",
        StyleFiltre::NoirEtBlanc => "noir et blanc",
        StyleFiltre::Ancien => "ancien",
        StyleFiltre::Vif => "vif",
        StyleFiltre::Doux => "doux",
        StyleFiltre::Contraste => "contrasté",
        StyleFiltre::Nuit => "nuit",
    }
}

fn nom_transition(t: Transition) -> &'static str {
    match t {
        Transition::Fondu => "fondu enchaîné",
        Transition::Glisse => "l'un pousse l'autre",
        Transition::Monte => "l'un pousse l'autre vers le haut",
        Transition::Volet => "volet",
        Transition::Rond => "ouverture en rond",
        Transition::Zoom => "zoom",
        Transition::Noir => "passage au noir",
        Transition::Blanc => "éclat blanc",
    }
}

/// Ajoutés, enlevés, puis changés (avant, après).
type Ecarts<'a, T> = (Vec<&'a T>, Vec<&'a T>, Vec<(&'a T, &'a T)>);

fn comparer<'a, T: PartialEq>(avant: &'a [T], apres: &'a [T], id: fn(&T) -> Id) -> Ecarts<'a, T> {
    let dans = |l: &'a [T], i: Id| l.iter().find(|x| id(x) == i);
    (
        apres.iter().filter(|x| dans(avant, id(x)).is_none()).collect(),
        avant.iter().filter(|x| dans(apres, id(x)).is_none()).collect(),
        avant.iter().filter_map(|a| dans(apres, id(a)).filter(|b| *b != a).map(|b| (a, b))).collect(),
    )
}

/// L'élément qu'une action change exprès.
fn vise(a: &Action) -> Option<Id> {
    let a = serde_json::to_value(a).ok()?;
    let id = a.get("id").or_else(|| a.get("titre")?.get("id"))?;
    serde_json::from_value(id.clone()).ok()
}

/// `actions` mène d'`avant` à `apres` : ce qu'elles visent elles-mêmes n'a pas « suivi » son clip.
pub fn resume(avant: &Projet, apres: &Projet, actions: &[Action]) -> Vec<String> {
    let vises: Vec<Id> = actions.iter().filter_map(vise).collect();
    let mut l = vec![];
    if avant.format != apres.format {
        l.push(format!("Passe le film en {}.", if apres.format == Format::Portrait { "vertical" } else { "horizontal" }));
    }
    clips(avant, apres, &mut l);
    // Ce qui n'a fait que suivre les clips se dit en une phrase, pas en cent.
    let suivi = avant.tout_suit && apres.tout_suit && avant.clips != apres.clips;
    let mut suivent = 0;
    let (plus, mut moins, mut autres) = comparer(&avant.titres, &apres.titres, |t| t.id);
    if suivi {
        autres.retain(|(a, b)| {
            let suit = !vises.contains(&a.id) && (**b == Titre { debut: b.debut, ..(*a).clone() } || a.sous_titre && **b == Titre { debut: b.debut, duree: b.duree, ..(*a).clone() });
            suivent += usize::from(suit);
            !suit
        });
        let tous = moins.len();
        moins.retain(|t| !t.sous_titre || vises.contains(&t.id));
        match tous - moins.len() {
            0 => {}
            1 => l.push("Enlève un sous-titre avec ses paroles.".into()),
            n => l.push(format!("Enlève {n} sous-titres avec leurs paroles.")),
        }
    }
    l.extend(plus.iter().map(|t| format!("Ajoute le titre {} à {}.", court(&t.texte), temps(t.debut))));
    l.extend(moins.iter().map(|t| format!("Enlève le titre {}.", court(&t.texte))));
    l.extend(autres.iter().map(|(a, b)| {
        let nom = court(&a.texte);
        if a.texte != b.texte {
            format!("Remplace le titre {nom} par {}.", court(&b.texte))
        } else if a.debut != b.debut {
            format!("Déplace le titre {nom} à {}.", temps(b.debut))
        } else if a.duree != b.duree {
            format!("Fait durer le titre {nom} {}.", temps(b.duree))
        } else {
            format!("Change l'aspect du titre {nom}.")
        }
    }));
    let (plus, moins, mut autres) = comparer(&avant.musiques, &apres.musiques, |m| m.id);
    if suivi {
        autres.retain(|(a, b)| {
            let suit = !vises.contains(&a.id) && a.piste == Piste::Sons && **b == Musique { debut: b.debut, ..(*a).clone() };
            suivent += usize::from(suit);
            !suit
        });
    }
    let son = |p: Piste| if p == Piste::Musique { "la musique" } else { "un son" };
    l.extend(plus.iter().map(|m| format!("Pose {} à {}.", son(m.piste), temps(m.debut))));
    l.extend(moins.iter().map(|m| format!("Enlève {} qui commence à {}.", son(m.piste), temps(m.debut))));
    l.extend(autres.iter().map(|(a, b)| {
        let quoi = son(a.piste);
        if a.debut != b.debut {
            format!("Déplace {quoi} à {}.", temps(b.debut))
        } else if a.duree != b.duree || a.depuis != b.depuis {
            format!("Change la partie jouée de {quoi} ({}).", temps(b.duree))
        } else if a.volume != b.volume {
            format!("Règle le volume de {quoi} à {:.0} %.", b.volume * 100.0)
        } else {
            format!("Change le fondu de {quoi}.")
        }
    }));
    suivent += scenes(avant, apres, |id| suivi && !vises.contains(&id), &mut l);
    if suivent > 0 {
        l.push("Les titres, les sons et les scènes suivent leurs clips.".into());
    }
    for p in [Piste::Titres, Piste::Motion, Piste::Video, Piste::Sons, Piste::Musique] {
        if avant.active(p) != apres.active(p) {
            l.push(format!("{} la piste {}.", if apres.active(p) { "Remet" } else { "Coupe" }, nom_piste(p)));
        }
    }
    if avant.duree() != apres.duree() {
        l.push(format!("Le film dure {} au lieu de {}.", temps(apres.duree()), temps(avant.duree())));
    }
    if l.is_empty() {
        l.push("Change des réglages du film.".into());
    }
    l
}

fn clips(avant: &Projet, apres: &Projet, l: &mut Vec<String>) {
    let debut = l.len();
    for m in &avant.medias {
        let total = |p: &Projet| p.clips.iter().filter(|c| c.media == m.id).map(|c| c.du_fichier(c.duree.into()) as Images).sum::<Images>();
        // Changer la vitesse montre la même partie, à quelques images près.
        let vitesses = |p: &Projet| p.clips.iter().filter(|c| c.media == m.id).map(|c| c.vitesse.to_bits()).collect::<Vec<_>>();
        let (a, b) = (total(avant), total(apres));
        let quoi = if m.genre == Genre::Image { "photo" } else { "vidéo" };
        // La même numérotation que dans le panneau Médias : l'ordre d'arrivée.
        let rang = avant.medias.iter().filter(|x| x.genre == m.genre).take_while(|x| x.id != m.id).count() + 1;
        match (a, b) {
            _ if a == b || a.abs_diff(b) <= 4 && vitesses(avant) != vitesses(apres) => {}
            (0, _) => l.push(format!("Pose la {quoi} {rang} ({}).", temps(b))),
            (_, 0) => l.push(format!("Enlève toute la {quoi} {rang}.")),
            _ if b < a => l.push(format!("Enlève {} de la {quoi} {rang}.", temps(a - b))),
            _ => l.push(format!("Montre {} de plus de la {quoi} {rang}.", temps(b - a))),
        }
    }
    // Les réglages d'un clip : comparés seulement s'il existe encore.
    let (_, _, changes) = comparer(&avant.clips, &apres.clips, |c| c.id);
    let a = |c: &Clip| apres.clips_places().find(|(_, x)| x.id == c.id).map_or(0, |(d, _)| d);
    for (x, y) in changes {
        let ou = temps(a(y));
        if x.volume != y.volume {
            l.push(format!("Règle le volume du clip à {ou} sur {:.0} %.", y.volume * 100.0));
        }
        if x.zoom != y.zoom || x.lumiere != y.lumiere {
            l.push(format!("Règle le zoom ou la lumière du clip à {ou}."));
        }
        if x.cadre != y.cadre {
            l.push(format!("Déplace l'image dans le cadre du clip à {ou}."));
        }
        if x.zoom_lent != y.zoom_lent {
            l.push(if y.zoom_lent == (1.0, 1.0) { format!("Enlève le zoom lent du clip à {ou}.") } else { format!("Met un zoom lent sur le clip à {ou}.") });
        }
        if x.vitesse != y.vitesse {
            l.push(format!("Met le clip à {ou} à la vitesse {}\u{a0}×.", y.vitesse.to_string().replace('.', ",")));
        }
        if x.enchaine != y.enchaine {
            l.push(if y.enchaine == 0 {
                format!("Enlève la transition à {ou}.")
            } else {
                format!("Mélange deux clips à {ou} ({} de {}).", nom_transition(y.transition), temps(y.enchaine))
            });
        } else if y.enchaine > 0 && x.transition != y.transition {
            l.push(format!("Change la transition à {ou} ({}).", nom_transition(y.transition)));
        }
        if x.filtre != y.filtre {
            l.push(match y.filtre {
                None => format!("Enlève le filtre du clip à {ou}."),
                Some(f) => format!("Met le filtre {} sur le clip à {ou}, à {:.0} %.", nom_filtre(f.style), f.force * 100.0),
            });
        }
        if x.fondu != y.fondu && y.fondu != (0, 0) {
            l.push(format!("Ajoute un fondu au clip à {ou}."));
        }
    }
    if l.len() == debut && avant.clips != apres.clips {
        let meme_ordre = |p: &Projet| p.clips.iter().map(|c| (c.media, c.depuis)).collect::<Vec<_>>();
        let (mut x, mut y) = (meme_ordre(avant), meme_ordre(apres));
        (x.sort_unstable(), y.sort_unstable());
        l.push(if x == y {
            "Change l'ordre des clips.".into()
        } else if apres.clips.len() > avant.clips.len() {
            format!("Coupe la vidéo en {} clips.", apres.clips.len())
        } else {
            "Change la partie montrée des vidéos.".into()
        });
    }
}

/// Un élément se dit par son dessin, une scène par `sinon`.
fn nom_scene(p: &Projet, id: Id, sinon: &str) -> String {
    p.element(id).map_or_else(|| sinon.into(), nom_forme)
}

/// Rend le nombre de scènes qui n'ont fait que suivre leur clip.
fn scenes(avant: &Projet, apres: &Projet, suit: impl Fn(Id) -> bool, l: &mut Vec<String>) -> usize {
    let mut suivent = 0;
    let siens = |p: &Projet, s: Id| p.calques.iter().filter(|c| c.scene == s).map(|c| Calque { debut: c.debut - p.bornes(s).0, ..c.clone() }).collect::<Vec<_>>();
    for s in apres.scenes_posees() {
        let contenu = siens(apres, s.id);
        let (debut, duree) = apres.bornes(s.id);
        if !avant.scenes_posees().any(|x| x.id == s.id) {
            if apres.element(s.id).is_some() {
                l.extend(contenu.iter().map(|c| format!("Pose {} à {}, pendant {}.", nom_forme(c), temps(debut), temps(duree))));
                continue;
            }
            let mut noms: Vec<_> = contenu.iter().map(nom_forme).take(4).collect();
            if contenu.len() > 4 {
                noms.push("d'autres éléments".into());
            }
            let avec = if noms.is_empty() { "vide".into() } else { format!("de {} avec {}", temps(duree), noms.join(", ")) };
            l.push(format!("Ajoute une scène animée à {}, {avec}.", temps(debut)));
            continue;
        }
        if avant.bornes(s.id).0 != debut {
            if suit(s.id) {
                suivent += 1;
            } else {
                l.push(format!("Déplace {} à {}.", nom_scene(apres, s.id, "une scène animée"), temps(debut)));
            }
        }
        if siens(avant, s.id) != contenu {
            l.push(format!("Modifie {} à {}.", nom_scene(apres, s.id, "la scène animée"), temps(debut)));
        }
    }
    for s in avant.scenes_posees().filter(|s| !apres.scenes_posees().any(|x| x.id == s.id)) {
        l.push(format!("Enlève {} à {}.", nom_scene(avant, s.id, "la scène animée"), temps(avant.bornes(s.id).0)));
    }
    suivent
}

/// Le premier endroit à regarder dans le film proposé : l'élément changé, une fois arrivé.
pub fn moment(avant: &Projet, apres: &Projet) -> Images {
    let titres = apres.titres.iter().filter(|t| !avant.titres.contains(t)).map(|t| (t.debut, t.duree));
    let calques = apres.calques_poses().filter(|c| !avant.calques.contains(c)).map(|c| (c.debut, c.duree));
    let clips = apres.clips_places().filter(|(_, c)| !avant.clips.contains(c)).map(|(d, c)| (d, c.duree));
    let (debut, duree) = titres.chain(calques).chain(clips).min_by_key(|(d, _)| *d).unwrap_or((0, 0));
    (debut + (duree / 2).min(45)).min(apres.duree().saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use projet::{Action, StyleTitre};

    fn resume(a: &Projet, b: &Projet) -> Vec<String> {
        super::resume(a, b, &[])
    }

    fn film() -> Projet {
        let mut p = Projet::nouveau(Format::Paysage);
        p.appliquer(Action::Importer { chemin: "a.mp4".into(), genre: Genre::Video, duree: 300, a_du_son: true, bruitage: None, proportion: 0.0, calque: None }).unwrap();
        p
    }

    fn apres(p: &Projet, actions: Vec<Action>) -> Projet {
        let mut n = p.clone();
        actions.into_iter().for_each(|a| { n.appliquer(a).unwrap(); });
        n
    }

    #[test]
    fn dit_ce_qui_change_en_clair() {
        let p = film();
        let clip = p.clips[0].id;
        let coupe = apres(&p, vec![Action::Couper { image: 90, id: None }, Action::Supprimer { id: clip }]);
        assert_eq!(resume(&p, &coupe), ["Enlève 3 s de la vidéo 1.", "Le film dure 7 s au lieu de 10 s."]);
        let titre = apres(&p, vec![Action::AjouterTitre { debut: 45, texte: "Bonjour".into(), style: StyleTitre::Grand }]);
        assert_eq!(resume(&p, &titre), ["Ajoute le titre «\u{a0}Bonjour\u{a0}» à 1,5 s."]);
        assert_eq!(moment(&p, &titre), 90);
        assert_eq!(resume(&titre, &p), ["Enlève le titre «\u{a0}Bonjour\u{a0}»."]);
        let scene = apres(&p, vec![Action::AjouterCalque { debut: 0, forme: Forme::Rond, scene: None, media: None }]);
        assert_eq!(resume(&p, &scene), ["Ajoute une scène animée à 0 s, de 5 s avec un rond."]);
        let deux = apres(&p, vec![Action::Couper { image: 90, id: None }]);
        assert_eq!(resume(&p, &deux), ["Coupe la vidéo en 2 clips."]);
        let suivi = apres(&titre, vec![Action::Rogner { id: clip, depuis: 30, duree: 270 }]);
        assert_eq!(resume(&titre, &suivi), ["Enlève 1 s de la vidéo 1.", "Les titres, les sons et les scènes suivent leurs clips.", "Le film dure 9 s au lieu de 10 s."]);
        // Un titre déplacé exprès se dit, même quand un clip change en même temps.
        let expres = vec![Action::Rogner { id: clip, depuis: 30, duree: 270 }, Action::Deplacer { id: titre.titres[0].id, debut: 120 }];
        let deplace = apres(&titre, expres.clone());
        assert_eq!(super::resume(&titre, &deplace, &expres), ["Enlève 1 s de la vidéo 1.", "Déplace le titre «\u{a0}Bonjour\u{a0}» à 4 s.", "Le film dure 9 s au lieu de 10 s."]);
        // De même pour le contenu d'une scène qui suit.
        let decor = apres(&p, vec![Action::AjouterCalque { debut: 120, forme: Forme::Rond, scene: None, media: None }]);
        let mut calque = decor.calques[0].clone();
        calque.couleur = [1, 2, 3];
        let change = apres(&decor, vec![Action::ModifierCalque { calque }, Action::Rogner { id: clip, depuis: 30, duree: 270 }]);
        assert_eq!(resume(&decor, &change)[1..3], ["Modifie la scène animée à 3 s.", "Les titres, les sons et les scènes suivent leurs clips."]);
        let vite = apres(&p, vec![Action::Vitesse { id: clip, vitesse: 1.5 }]);
        assert_eq!(resume(&p, &vite), ["Met le clip à 0 s à la vitesse 1,5\u{a0}×.", "Le film dure 6,7 s au lieu de 10 s."]);
        let (deux, droite) = (deux.clone(), deux.clips[1].id);
        let mele = apres(&deux, vec![Action::Enchainer { id: droite, duree: 30 }]);
        assert_eq!(resume(&deux, &mele), ["Mélange deux clips à 2 s (fondu enchaîné de 1 s).", "Le film dure 9 s au lieu de 10 s."]);
        let volet = apres(&mele, vec![Action::ChangerTransition { id: droite, transition: Transition::Volet }, Action::Filtrer { id: droite, style: Some(StyleFiltre::Chaud), force: 0.5 }]);
        assert_eq!(resume(&mele, &volet), ["Change la transition à 2 s (volet).", "Met le filtre chaud sur le clip à 2 s, à 50 %."]);
        let pose: Action = serde_json::from_str(r#"{"action":"ajouter_element","debut":30,"calque":{"forme":"feu","duree":60}}"#).unwrap();
        assert_eq!(resume(&p, &apres(&p, vec![pose])), ["Pose une flamme à 1 s, pendant 2 s."]);
        let muet = apres(&p, vec![Action::Volume { id: clip, volume: 0.0 }, Action::CouperPiste { piste: Piste::Sons, coupee: true }]);
        assert_eq!(resume(&p, &muet), ["Règle le volume du clip à 0 s sur 0 %.", "Coupe la piste des sons."]);
    }

    #[test]
    fn les_temps_se_lisent() {
        assert_eq!([temps(0), temps(105), temps(90), temps(1890)], ["0 s", "3,5 s", "3 s", "1 min 03 s"]);
    }
}
