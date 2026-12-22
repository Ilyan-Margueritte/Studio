//! Mouvement : des fonctions pures du temps, sans dessin ni interface.

/// Réponse d'un ressort qui va de 0 à 1, `t` secondes après le départ.
/// `frequence` en oscillations par seconde, `amorti` entre 0 (rebondit sans fin) et 1 (aucun rebond).
pub fn ressort(t: f64, frequence: f64, amorti: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    let z = amorti.clamp(0.01, 0.999);
    let w0 = frequence * std::f64::consts::TAU;
    let w = w0 * (1.0 - z * z).sqrt();
    1.0 - (-z * w0 * t).exp() * ((w * t).cos() + z * w0 / w * (w * t).sin())
}

#[cfg(test)]
mod tests {
    use super::ressort;

    #[test]
    fn part_de_zero_depasse_puis_se_pose() {
        assert_eq!(ressort(-1.0, 2.0, 0.4), 0.0);
        assert!(ressort(0.001, 2.0, 0.4) < 0.01);
        let sommet = (0..200).map(|i| ressort(f64::from(i) / 100.0, 2.0, 0.4)).fold(0.0, f64::max);
        assert!(sommet > 1.1, "le rebond se voit : {sommet}");
        assert!((ressort(5.0, 2.0, 0.4) - 1.0).abs() < 1e-3);
    }
}
