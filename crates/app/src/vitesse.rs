//! La vitesse d'un clip, dans ses réglages.

use crate::etat::Etat;
use crate::theme::{bouton, mot};
use crate::vue::bloc;
use projet::{Action, Clip};
use rune::{El, col, row};

const VITESSES: [(f32, &str); 8] = [
    (0.25, "Quatre fois plus lent"), (0.5, "Deux fois plus lent"), (0.75, "Un peu plus lent"), (1.0, "Vitesse normale"),
    (1.25, "Un peu plus vite"), (1.5, "Une fois et demie plus vite"), (2.0, "Deux fois plus vite"), (4.0, "Quatre fois plus vite"),
];

pub fn ecrire(v: f32) -> String {
    format!("{v}×").replace('.', ",")
}

pub fn reglage(s: &Etat, c: &Clip) -> El {
    let (th, id) = (&s.theme, c.id);
    let large = (s.dedans() - 18.0) / 4.0;
    let choix = row().w_full().flex_wrap().gap(6.0).children(VITESSES.into_iter().map(|(v, aide)| {
        bouton(&format!("vitesse/{v}"), None, &ecrire(v)).aide(aide).fort_si(c.vitesse == v)
            .el(th, move |s: &mut Etat| _ = s.agir(Action::Vitesse { id, vitesse: v })).w(large).px(0.0).checked(c.vitesse == v)
    }));
    let dit = (c.vitesse != 1.0).then(|| mot(if c.vitesse > 1.0 { "Le clip dure moins longtemps." } else { "Le clip dure plus longtemps." }, 14.0, 500.0, th.attenue));
    bloc(th, "Vitesse", col().w_full().gap(6.0).child(choix).children(dit))
}
