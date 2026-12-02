//! Logique de la page d'accueil sans interface (testable sans Wayland).

/// Changement de page à la molette : on cumule les crans jusqu'à un seuil, puis on tourne une
/// page et on ignore la suite du même geste (un pavé tactile envoie des dizaines d'évènements).
#[derive(Debug, Default)]
pub struct WheelPager {
    accumulated: f32,
    /// Temps (s) du dernier changement de page, pour ignorer la fin du geste.
    last_turn: Option<f64>,
}

impl WheelPager {
    /// Seuil en « lignes » (un cran de molette vaut 1 ; un pavé tactile envoie des pixels,
    /// convertis par l'appelant à raison de 40 px par ligne).
    pub const THRESHOLD: f32 = 1.0;
    /// Pause minimale entre deux pages, en secondes.
    pub const COOLDOWN: f64 = 0.35;

    /// Ajoute un mouvement (positif = vers le bas ou la droite) au temps `now` ; renvoie
    /// `Some(true)` pour la page suivante, `Some(false)` pour la précédente.
    pub fn scroll(&mut self, delta: f32, now: f64) -> Option<bool> {
        if self.last_turn.is_some_and(|t| now - t < Self::COOLDOWN) {
            self.accumulated = 0.0;
            return None;
        }
        // Un changement de sens repart de zéro.
        if self.accumulated * delta < 0.0 {
            self.accumulated = 0.0;
        }
        self.accumulated += delta;
        if self.accumulated.abs() < Self::THRESHOLD {
            return None;
        }
        let forward = self.accumulated > 0.0;
        self.accumulated = 0.0;
        self.last_turn = Some(now);
        Some(forward)
    }
}

/// Faut-il rafraîchir un widget ? Jamais pendant un appel ; tout de suite s'il n'a jamais été
/// lu ; sinon après son intervalle, ou après une minute s'il a échoué (sans dépasser son
/// intervalle).
pub fn widget_due(
    last: Option<f64>,
    failed: bool,
    loading: bool,
    interval_s: f64,
    now: f64,
) -> bool {
    if loading {
        return false;
    }
    let Some(last) = last else { return true };
    let wait = if failed {
        interval_s.min(60.0)
    } else {
        interval_s
    };
    now - last >= wait
}

/// Nombre de colonnes de la grille pour une largeur disponible (pixels logiques).
pub fn columns(width: f32, tile: f32, spacing: f32) -> usize {
    (((width + spacing) / (tile + spacing)).floor() as usize).clamp(1, 12)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_notch_turns_one_page() {
        let mut w = WheelPager::default();
        assert_eq!(w.scroll(1.0, 0.0), Some(true));
        // La suite du même geste est ignorée.
        assert_eq!(w.scroll(1.0, 0.1), None);
        assert_eq!(w.scroll(-1.0, 1.0), Some(false));
    }

    #[test]
    fn touchpad_needs_a_full_line() {
        let mut w = WheelPager::default();
        assert_eq!(w.scroll(0.4, 0.0), None);
        assert_eq!(w.scroll(0.4, 0.01), None);
        // Changement de sens : on repart de zéro.
        assert_eq!(w.scroll(-0.4, 0.02), None);
        assert_eq!(w.scroll(-0.7, 0.03), Some(false));
    }

    #[test]
    fn widget_refresh() {
        assert!(widget_due(None, false, false, 900.0, 0.0));
        assert!(!widget_due(None, false, true, 900.0, 0.0), "appel en cours");
        assert!(!widget_due(Some(0.0), false, false, 900.0, 899.0));
        assert!(widget_due(Some(0.0), false, false, 900.0, 900.0));
        // Après un échec, nouvel essai au bout d'une minute.
        assert!(widget_due(Some(0.0), true, false, 900.0, 60.0));
        assert!(!widget_due(Some(0.0), true, false, 900.0, 59.0));
    }

    #[test]
    fn grid_columns() {
        // 13 colonnes tiendraient : bornées à 12.
        assert_eq!(columns(1920.0, 120.0, 24.0), 12);
        assert_eq!(columns(600.0, 120.0, 24.0), 4);
        assert_eq!(columns(10.0, 120.0, 24.0), 1);
    }
}
