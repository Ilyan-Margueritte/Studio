//! La recette de chaque bruitage. Les durées sont en secondes, les hauteurs en hertz.

use crate::atelier::{Atelier, Son, cloche, corde, couche, doux, frappe, onde, rond, salle};
use crate::{Bruitage, Usage::*};

#[rustfmt::skip]
pub static TOUS: [Bruitage; 24] = [
    Bruitage { cle: "souffle-court", nom: "Souffle court", usage: Transitions, pour: "Un élément qui glisse, une coupe rapide.", faire: |a| souffle(a, 0.38, 0.45, (350.0, 3200.0)) },
    Bruitage { cle: "souffle-long", nom: "Souffle long", usage: Transitions, pour: "Un changement de scène tranquille.", faire: |a| souffle(a, 1.2, 0.5, (220.0, 1900.0)) },
    Bruitage { cle: "souffle-montant", nom: "Souffle montant", usage: Transitions, pour: "Juste avant une coupe : il finit d'un coup.", faire: |a| souffle(a, 0.95, 0.94, (250.0, 5200.0)) },
    Bruitage { cle: "eclair", nom: "Passage éclair", usage: Transitions, pour: "Quelque chose de petit qui file.", faire: eclair },
    Bruitage { cle: "pop", nom: "Pop", usage: Apparitions, pour: "Un élément qui apparaît ou rebondit.", faire: pop },
    Bruitage { cle: "bulle", nom: "Bulle", usage: Apparitions, pour: "Une icône ou un message qui arrive.", faire: bulle },
    Bruitage { cle: "ressort", nom: "Ressort", usage: Apparitions, pour: "Un mouvement élastique, une chute drôle.", faire: ressort },
    Bruitage { cle: "scintillement", nom: "Scintillement", usage: Apparitions, pour: "Un logo qui brille, un moment magique.", faire: scintillement },
    Bruitage { cle: "impact", nom: "Impact grave", usage: Impacts, pour: "Un grand titre qui tombe.", faire: impact },
    Bruitage { cle: "toc", nom: "Toc", usage: Impacts, pour: "Un objet qui se pose.", faire: toc },
    Bruitage { cle: "tension", nom: "Montée de tension", usage: Impacts, pour: "Avant une révélation : elle s'arrête net.", faire: tension },
    Bruitage { cle: "descente", nom: "Descente", usage: Impacts, pour: "Quelque chose qui tombe ou qui s'éteint.", faire: descente },
    Bruitage { cle: "battement", nom: "Battement de cœur", usage: Impacts, pour: "Du suspense, un moment fort.", faire: battement },
    Bruitage { cle: "clic", nom: "Clic", usage: Ecran, pour: "Un bouton appuyé.", faire: clic },
    Bruitage { cle: "bip", nom: "Bip", usage: Ecran, pour: "Un signal simple, un mot caché.", faire: bip },
    Bruitage { cle: "notification", nom: "Notification", usage: Ecran, pour: "Un message reçu.", faire: |a| notes(a, &[(880.0, 0.0), (1318.5, 0.13)], 0.32) },
    Bruitage { cle: "reussite", nom: "Réussite", usage: Ecran, pour: "Une bonne réponse, un but atteint.", faire: |a| notes(a, &[(523.3, 0.0), (659.3, 0.085), (784.0, 0.17), (1046.5, 0.255)], 0.36) },
    Bruitage { cle: "erreur", nom: "Erreur", usage: Ecran, pour: "Une mauvaise réponse.", faire: erreur },
    Bruitage { cle: "touche", nom: "Touche de machine à écrire", usage: Objets, pour: "Une lettre qui s'écrit.", faire: |a| { let mut v = vec![]; touche(a, &mut v, 0.0, 1.0); v } },
    Bruitage { cle: "machine-a-ecrire", nom: "Machine à écrire", usage: Objets, pour: "Un texte qui s'écrit lettre par lettre.", faire: machine },
    Bruitage { cle: "photo", nom: "Appareil photo", usage: Objets, pour: "Une photo prise, un arrêt sur image.", faire: photo },
    Bruitage { cle: "horloge", nom: "Tic-tac", usage: Objets, pour: "Le temps qui passe.", faire: horloge },
    Bruitage { cle: "piece", nom: "Pièce de monnaie", usage: Objets, pour: "Un prix, un gain.", faire: piece },
    Bruitage { cle: "laser", nom: "Laser doux", usage: Objets, pour: "Un trait qui file, un effet de jeu vidéo.", faire: laser },
];

fn souffle(a: &mut Atelier, duree: f32, pic: f32, (f0, f1): (f32, f32)) -> Son {
    let mut v = vec![];
    let (d, f1) = (duree * a.d, f1 * a.entre(0.9, 1.1));
    a.vent(&mut v, 0.0, d, pic, (f0 * a.h, f1 * a.h), 1.0);
    v
}

fn eclair(a: &mut Atelier) -> Son {
    let (d, h) = (0.26 * a.d, a.h);
    let mut v = vec![];
    a.vent(&mut v, 0.0, d, 0.6, (900.0 * h, 6500.0 * h), 1.0);
    onde(&mut v, 0.0, d, rond, |t| {
        let u = t / d;
        (500.0 * h * 5.0_f32.powf(u), 0.12 * (u * std::f32::consts::PI).sin().powi(2))
    });
    v
}

/// Un son bref dont la hauteur file vers le haut, comme une bulle qui éclate.
fn goutte(v: &mut Son, debut: f32, (f0, f1): (f32, f32), monte: f32, chute: f32, force: f32) {
    onde(v, debut, chute * 7.0, rond, |t| (f1 + (f0 - f1) * (-t / monte).exp(), force * (t / 0.002).min(1.0) * (-t / chute).exp()));
}

fn pop(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h * a.entre(0.95, 1.05), a.d, vec![]);
    goutte(&mut v, 0.0, (260.0 * h, 880.0 * h), 0.022 * d, 0.028 * d, 1.0);
    a.eclat(&mut v, 0.0, 2600.0 * h, 1.0, 0.0025, 0.35);
    v
}

fn bulle(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, a.d, vec![]);
    for (debut, f, force) in [(0.0, 420.0, 0.7), (0.075, 560.0, 1.0), (0.17, 760.0, 0.55)] {
        let f = f * h * a.entre(0.9, 1.12);
        goutte(&mut v, debut * d, (f, f * 2.3), 0.05 * d, 0.03 * d, force);
    }
    salle(&mut v, 0.25, 0.25);
    v
}

fn ressort(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, a.d, vec![]);
    let vitesse = a.entre(12.0, 15.0);
    onde(&mut v, 0.0, 0.95 * d, corde, |t| {
        let u = t / (0.95 * d);
        // Il vibre de moins en moins, et de plus en plus vite.
        let vibre = (std::f32::consts::TAU * vitesse * t * (1.0 + 0.5 * u) / d).sin() * (1.0 - u);
        (190.0 * h * (1.0 + 0.45 * vibre), 0.6 * (t / 0.003).min(1.0) * (-4.5 * u).exp())
    });
    a.eclat(&mut v, 0.0, 1800.0 * h, 1.5, 0.004, 0.4);
    v
}

fn scintillement(a: &mut Atelier) -> Son {
    const GAMME: [f32; 5] = [1.0, 1.125, 1.25, 1.5, 1.6667];
    let (h, d, mut v) = (a.h, a.d, vec![]);
    for i in 0..18 {
        let u = i as f32 / 18.0;
        let note = GAMME[a.entre(0.0, 4.99) as usize] * if a.entre(0.0, 1.0) < 0.3 + 0.5 * u { 2.0 } else { 1.0 };
        let debut = (u * 0.75 + a.entre(0.0, 0.03)) * d;
        cloche(&mut v, debut, 1568.0 * h * note, 0.12 * d, a.entre(0.35, 1.0) * (1.0 - 0.5 * u));
    }
    salle(&mut v, 0.5, 0.7);
    v
}

fn impact(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, a.d, vec![]);
    onde(&mut v, 0.0, 1.5 * d, rond, |t| (h * (44.0 + 95.0 * (-t / 0.05).exp()), 1.6 * (t / 0.002).min(1.0) * (-t / (0.26 * d)).exp()));
    // Un peu écrasé : ses harmoniques s'entendent même sur un petit haut-parleur.
    v.iter_mut().for_each(|s| *s = (2.5 * *s).tanh());
    a.eclat(&mut v, 0.0, 420.0 * h, 0.6, 0.055 * d, 1.4);
    a.eclat(&mut v, 0.0, 2400.0 * h, 0.7, 0.008, 0.6);
    salle(&mut v, 0.3, 0.9 * d);
    v
}

fn toc(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h * a.entre(0.95, 1.05), a.d, vec![]);
    for (f, chute, force) in [(410.0, 0.035, 1.0), (1130.0, 0.016, 0.5), (1890.0, 0.009, 0.3)] {
        frappe(&mut v, 0.0, f * h, chute * d, force);
    }
    a.eclat(&mut v, 0.0, 1600.0 * h, 0.8, 0.004, 0.5);
    v
}

fn tension(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, 2.5 * a.d, vec![]);
    a.vent(&mut v, 0.0, d, 0.98, (220.0 * h, 6000.0 * h), 0.9);
    for ecart in [0.994, 1.007] {
        onde(&mut v, 0.0, d, corde, |t| {
            let u = t / d;
            // Le tremblement s'accélère : c'est lui qui fait monter l'attente.
            let tremble = 0.75 + 0.25 * (std::f32::consts::TAU * (3.0 * t + 4.5 * t * u)).sin();
            (110.0 * h * ecart * 4.0_f32.powf(u), 0.22 * u * u * tremble)
        });
    }
    couper(&mut v, d);
    salle(&mut v, 0.18, 0.35);
    v
}

/// Un arrêt net, mais sans claquement : 12 ms.
fn couper(v: &mut Son, fin: f32) {
    let mut t = vec![];
    couche(&mut t, 0.0, fin, |t| ((fin - t) / 0.012).min(1.0));
    v.iter_mut().zip(t).for_each(|(s, e)| *s *= e);
}

fn descente(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, 1.0 * a.d, vec![]);
    onde(&mut v, 0.0, d, doux, |t| {
        let u = t / d;
        (900.0 * h * 0.13_f32.powf(u), 0.5 * (t / 0.01).min(1.0) * (1.0 - u).powf(0.8))
    });
    a.vent(&mut v, 0.0, d, 0.15, (180.0 * h, 2200.0 * h), 0.5);
    salle(&mut v, 0.2, 0.3);
    v
}

fn battement(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, a.d, vec![]);
    for (debut, f, force) in [(0.0, 62.0, 1.0), (0.27, 52.0, 0.75)] {
        onde(&mut v, debut * d, 0.5, rond, |t| (h * (f + 55.0 * (-t / 0.02).exp()), 1.5 * force * (t / 0.004).min(1.0) * (-t / 0.065).exp()));
        a.eclat(&mut v, debut * d, 170.0 * h, 0.8, 0.03, 1.2 * force);
    }
    v.iter_mut().for_each(|s| *s = (2.5 * *s).tanh());
    v
}

fn clic(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h * a.entre(0.95, 1.05), a.d, vec![]);
    a.eclat(&mut v, 0.0, 3800.0 * h, 0.8, 0.003 * d, 1.0);
    frappe(&mut v, 0.0, 2300.0 * h, 0.006 * d, 0.5);
    frappe(&mut v, 0.0, 780.0 * h, 0.01 * d, 0.45);
    v
}

fn bip(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, 0.18 * a.d, vec![]);
    onde(&mut v, 0.0, d, doux, |t| (1000.0 * h, (t / 0.006).min((d - t) / 0.012).clamp(0.0, 1.0)));
    v
}

fn notes(a: &mut Atelier, notes: &[(f32, f32)], chute: f32) -> Son {
    let mut v = vec![];
    for (f, debut) in notes {
        cloche(&mut v, debut * a.d, f * a.h, chute * a.d, 1.0);
    }
    salle(&mut v, 0.25, 0.4);
    v
}

fn erreur(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, a.d, vec![]);
    for (debut, f) in [(0.0, 311.0), (0.17, 220.0)] {
        let long = 0.15 * d;
        onde(&mut v, debut * d, long, corde, |t| (f * h, (t / 0.005).min((long - t) / 0.03).clamp(0.0, 1.0)));
    }
    salle(&mut v, 0.12, 0.2);
    v
}

fn touche(a: &mut Atelier, v: &mut Son, debut: f32, force: f32) {
    let h = a.h * a.entre(0.92, 1.08);
    a.eclat(v, debut, 2300.0 * h, 0.9, 0.006, force);
    frappe(v, debut, 1650.0 * h, 0.009, 0.5 * force);
    frappe(v, debut, 330.0 * h, 0.018, 0.6 * force);
    // La touche qui remonte.
    a.eclat(v, debut + 0.055 * a.d, 3400.0 * h, 1.2, 0.003, 0.3 * force);
}

fn machine(a: &mut Atelier) -> Son {
    let (fin, mut t, mut v) = (1.5 * a.d, 0.0, vec![]);
    while t < fin {
        let force = a.entre(0.65, 1.0);
        touche(a, &mut v, t, force);
        t += a.entre(0.085, 0.165);
    }
    v
}

fn photo(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, a.d, vec![]);
    for (debut, f, chute, force) in [(0.0, 3000.0, 0.008, 1.0), (0.018, 1500.0, 0.006, 0.6), (0.095, 2100.0, 0.011, 0.9), (0.115, 900.0, 0.012, 0.5)] {
        a.eclat(&mut v, debut * d, f * h, 0.9, chute, force);
        frappe(&mut v, debut * d, f * 0.62 * h, chute, 0.35 * force);
    }
    a.vent(&mut v, 0.01 * d, 0.1 * d, 0.5, (1800.0 * h, 3200.0 * h), 0.12);
    v
}

fn horloge(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, a.d, vec![]);
    for (debut, f, force) in [(0.0, 2500.0, 1.0), (0.5, 1900.0, 0.85)] {
        a.eclat(&mut v, debut * d, f * h, 1.5, 0.004, force);
        frappe(&mut v, debut * d, f * h, 0.012, 0.6 * force);
        frappe(&mut v, debut * d, f * 0.41 * h, 0.02, 0.35 * force);
    }
    salle(&mut v, 0.15, 0.15);
    v
}

fn piece(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h * a.entre(0.97, 1.03), a.d, vec![]);
    for (debut, force) in [(0.0, 1.0), (0.11, 0.55), (0.175, 0.3)] {
        for (f, chute, part) in [(3150.0, 0.16, 1.0), (4730.0, 0.12, 0.7), (7310.0, 0.07, 0.45)] {
            frappe(&mut v, debut * d, f * h * (1.0 + 0.004 * debut), chute * d, force * part);
        }
        a.eclat(&mut v, debut * d, 6000.0 * h, 0.8, 0.002, 0.5 * force);
    }
    v
}

fn laser(a: &mut Atelier) -> Son {
    let (h, d, mut v) = (a.h, 0.36 * a.d, vec![]);
    onde(&mut v, 0.0, d, doux, |t| {
        let u = t / d;
        (h * (260.0 + 2000.0 * (-4.0 * u).exp()), (t / 0.004).min(1.0) * (1.0 - u).powi(2))
    });
    salle(&mut v, 0.3, 0.35);
    v
}
