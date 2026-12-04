//! Calcul du parallax (LNX-20) : position du pointeur → décalage de chaque couche.
//!
//! Sous Wayland, un fond d'écran ne reçoit la position du pointeur que lorsque celui-ci est
//! au-dessus du bureau (aucune fenêtre dessus) ; ailleurs, la cible revient doucement au centre.
//! Les sources possibles (pointeur, accéléromètre d'un portable) donnent toutes une cible
//! normalisée dans `[-1, 1]²`.

/// Réglages du parallax.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallaxConfig {
    /// Décalage maximal du premier plan, en pixels.
    pub max_offset_px: f32,
    /// Part du mouvement gardée par le fond (0 = fond immobile, 1 = bouge comme le premier plan).
    pub background_share: f32,
    /// Constante de temps du lissage, en secondes (plus grand = plus doux).
    pub smoothing_s: f32,
    /// Glissement du premier plan d'une extrémité à l'autre des pages, en pixels, de part et
    /// d'autre du centre (LNX-77) : le fond est agrandi d'autant.
    pub page_travel_px: f32,
    /// Constante de temps du glissement de page, en secondes.
    pub page_smoothing_s: f32,
}

impl Default for ParallaxConfig {
    fn default() -> Self {
        Self {
            max_offset_px: 24.0,
            background_share: 0.15,
            smoothing_s: 0.25,
            page_travel_px: 48.0,
            page_smoothing_s: 0.4,
        }
    }
}

impl ParallaxConfig {
    /// Facteur de mouvement de la couche `i` sur `n` (0 = fond).
    pub fn layer_factor(&self, i: usize, n: usize) -> f32 {
        if n <= 1 {
            return 1.0;
        }
        let t = i as f32 / (n - 1) as f32;
        self.background_share + (1.0 - self.background_share) * t
    }

    /// Décalage en pixels de chaque couche pour une position lissée `pos` dans `[-1, 1]²`.
    /// Les couches bougent à l'opposé du pointeur, comme une scène vue sous un autre angle.
    pub fn offsets(&self, pos: (f32, f32), n: usize) -> Vec<(f32, f32)> {
        (0..n)
            .map(|i| {
                let k = -self.max_offset_px * self.layer_factor(i, n);
                (pos.0 * k, pos.1 * k)
            })
            .collect()
    }

    /// Décalages des couches pour la place de la page `view` (`[-1, 1]²`, centre = (0, 0)) : le
    /// premier plan glisse le plus, à l'opposé du sens de la navigation, le fond le moins.
    pub fn page_offsets(&self, view: (f32, f32), n: usize) -> Vec<(f32, f32)> {
        (0..n)
            .map(|i| {
                let k = -self.page_travel_px * self.layer_factor(i, n);
                (view.0 * k, view.1 * k)
            })
            .collect()
    }

    /// Marge à ajouter autour de l'image pour qu'aucun bord ne soit visible au décalage maximal
    /// (pointeur et page ensemble).
    pub fn overscan_px(&self) -> u32 {
        (self.max_offset_px + self.page_travel_px).ceil() as u32
    }
}

/// Position du pointeur sur un écran `size` → cible normalisée dans `[-1, 1]²`, centre = (0, 0).
pub fn normalize_pointer(x: f64, y: f64, size: (u32, u32)) -> (f32, f32) {
    let n = |v: f64, s: u32| {
        if s == 0 {
            0.0
        } else {
            ((v / s as f64) * 2.0 - 1.0).clamp(-1.0, 1.0) as f32
        }
    };
    (n(x, size.0), n(y, size.1))
}

/// Lissage exponentiel indépendant de la fréquence d'images.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Smoother {
    pub pos: (f32, f32),
}

impl Smoother {
    /// Avance de `dt` secondes vers `target`. Renvoie la nouvelle position.
    pub fn step(&mut self, target: (f32, f32), dt: f32, tau: f32) -> (f32, f32) {
        let a = if tau <= 0.0 {
            1.0
        } else {
            1.0 - (-dt.max(0.0) / tau).exp()
        };
        self.pos.0 += (target.0 - self.pos.0) * a;
        self.pos.1 += (target.1 - self.pos.1) * a;
        self.pos
    }

    /// Vrai quand la position est assez proche de la cible pour arrêter de redessiner.
    pub fn settled(&self, target: (f32, f32), max_offset_px: f32) -> bool {
        let d = ((self.pos.0 - target.0).abs()).max((self.pos.1 - target.1).abs());
        d * max_offset_px < 0.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_slide_layers_at_different_speeds() {
        let cfg = ParallaxConfig::default();
        let o = cfg.page_offsets((1.0, -1.0), 3);
        // Dernière page : le premier plan glisse à gauche de toute sa course, le fond moins.
        assert_eq!(o[2], (-cfg.page_travel_px, cfg.page_travel_px));
        assert!(o[0].0.abs() < o[1].0.abs() && o[1].0.abs() < o[2].0.abs());
        assert_eq!(cfg.page_offsets((0.0, 0.0), 3), vec![(0.0, 0.0); 3]);
        // La marge couvre le pointeur et la page au maximum en même temps.
        assert!(cfg.overscan_px() as f32 >= cfg.max_offset_px + cfg.page_travel_px);
    }

    #[test]
    fn foreground_moves_most_and_opposite_to_pointer() {
        let cfg = ParallaxConfig::default();
        let o = cfg.offsets((1.0, -0.5), 4);
        assert_eq!(o.len(), 4);
        assert!((o[3].0 + 24.0).abs() < 1e-4, "premier plan : -max");
        assert!((o[3].1 - 12.0).abs() < 1e-4);
        assert!((o[0].0 + 24.0 * 0.15).abs() < 1e-4, "fond : 15 %");
        assert!(o.windows(2).all(|w| w[1].0.abs() > w[0].0.abs()));
        assert!(
            cfg.offsets((0.0, 0.0), 3)
                .iter()
                .all(|(x, y)| *x == 0.0 && *y == 0.0)
        );
        // Marge : pointeur (24 px) et glissement des pages (48 px, LNX-77).
        assert_eq!(cfg.overscan_px(), 72);
    }

    #[test]
    fn pointer_normalization() {
        assert_eq!(normalize_pointer(960.0, 540.0, (1920, 1080)), (0.0, 0.0));
        assert_eq!(normalize_pointer(0.0, 1080.0, (1920, 1080)), (-1.0, 1.0));
        assert_eq!(normalize_pointer(5000.0, -3.0, (1920, 1080)), (1.0, -1.0));
        assert_eq!(normalize_pointer(10.0, 10.0, (0, 0)), (0.0, 0.0));
    }

    #[test]
    fn smoothing_converges_whatever_the_frame_rate() {
        let run = |fps: f32| {
            let mut s = Smoother::default();
            let frames = fps as usize; // une seconde
            for _ in 0..frames {
                s.step((1.0, 0.0), 1.0 / fps, 0.25);
            }
            s.pos.0
        };
        let (a, b) = (run(30.0), run(144.0));
        assert!((a - b).abs() < 1e-3, "{a} vs {b}");
        assert!(a > 0.98);
        let mut s = Smoother::default();
        s.step((0.5, 0.5), 0.016, 0.0);
        assert!(s.settled((0.5, 0.5), 24.0));
    }
}
