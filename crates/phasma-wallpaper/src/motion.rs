//! Suivi du pointeur et animation, sans Wayland ni GPU (testable partout).

use phasma_depth::parallax::{ParallaxConfig, Smoother, normalize_pointer};

/// Pas de temps maximal pris en compte, en secondes : après une pause (aucune image dessinée),
/// on repart d'un pas normal au lieu de sauter directement à la cible.
const MAX_DT: f32 = 1.0 / 30.0;

/// État d'animation d'un écran.
#[derive(Debug, Clone, PartialEq)]
pub struct Motion {
    pub config: ParallaxConfig,
    smoother: Smoother,
    target: (f32, f32),
    /// Place de la page montrée (LNX-77), vers laquelle les couches glissent plus lentement.
    view: Smoother,
    view_target: (f32, f32),
    last_frame: Option<f64>,
}

impl Motion {
    pub fn new(config: ParallaxConfig) -> Self {
        Self {
            config,
            smoother: Smoother::default(),
            target: (0.0, 0.0),
            view: Smoother::default(),
            view_target: (0.0, 0.0),
            last_frame: None,
        }
    }

    /// Le pointeur est sur le bureau, en `(x, y)` (coordonnées logiques de la surface `size`).
    pub fn pointer_at(&mut self, x: f64, y: f64, size: (u32, u32)) {
        self.target = normalize_pointer(x, y, size);
    }

    /// Le pointeur a quitté le bureau (une fenêtre le recouvre) : retour doux au centre.
    pub fn pointer_left(&mut self) {
        self.target = (0.0, 0.0);
    }

    /// L'accueil montre une autre page : place dans `[-1, 1]²` (voir `PointerMessage::View`).
    pub fn view_to(&mut self, x: f64, y: f64) {
        self.view_target = (x.clamp(-1.0, 1.0) as f32, y.clamp(-1.0, 1.0) as f32);
    }

    /// Faut-il dessiner une nouvelle image ?
    pub fn animating(&self) -> bool {
        !self
            .smoother
            .settled(self.target, self.config.max_offset_px)
            || !self
                .view
                .settled(self.view_target, self.config.page_travel_px)
    }

    /// Avance l'animation à l'instant `now` (secondes) et renvoie les décalages des `n` couches,
    /// en pixels logiques.
    pub fn tick(&mut self, now: f64, n: usize) -> Vec<(f32, f32)> {
        let dt = self
            .last_frame
            .map_or(1.0 / 60.0, |t| (now - t) as f32)
            .clamp(0.0, MAX_DT);
        self.smoother.step(self.target, dt, self.config.smoothing_s);
        self.view
            .step(self.view_target, dt, self.config.page_smoothing_s);
        if self.animating() {
            self.last_frame = Some(now);
        } else {
            // Au repos : on se cale exactement sur la cible et on oublie l'horloge.
            self.smoother.pos = self.target;
            self.view.pos = self.view_target;
            self.last_frame = None;
        }
        let page = self.config.page_offsets(self.view.pos, n);
        self.config
            .offsets(self.smoother.pos, n)
            .into_iter()
            .zip(page)
            .map(|(a, b)| (a.0 + b.0, a.1 + b.1))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_until_the_pointer_moves() {
        let mut m = Motion::new(ParallaxConfig::default());
        assert!(!m.animating());
        m.pointer_at(1920.0, 540.0, (1920, 1080));
        assert!(m.animating());
    }

    #[test]
    fn reaches_the_target_then_stops() {
        let mut m = Motion::new(ParallaxConfig::default());
        m.pointer_at(0.0, 0.0, (1000, 1000));
        let mut t = 0.0;
        let mut frames = 0;
        while m.animating() && frames < 1000 {
            t += 1.0 / 60.0;
            m.tick(t, 2);
            frames += 1;
        }
        assert!(
            frames < 200,
            "doit s'arrêter en quelques secondes : {frames} images"
        );
        // Pointeur en haut à gauche : le premier plan part en bas à droite, au maximum.
        let o = m.tick(t + 1.0, 2);
        assert!(
            (o[1].0 - 24.0).abs() < 1e-3 && (o[1].1 - 24.0).abs() < 1e-3,
            "{o:?}"
        );
    }

    #[test]
    fn page_change_glides_layers_then_rests() {
        let cfg = ParallaxConfig::default();
        let mut m = Motion::new(cfg);
        m.view_to(1.0, 0.0);
        assert!(m.animating());
        let first = m.tick(0.0, 3);
        // Un premier pas, pas un saut.
        assert!(first[2].0.abs() < cfg.page_travel_px * 0.2, "{first:?}");
        let mut t = 0.0;
        let mut frames = 0;
        while m.animating() && frames < 1000 {
            t += 1.0 / 60.0;
            m.tick(t, 3);
            frames += 1;
        }
        assert!(frames < 240, "{frames} images");
        let o = m.tick(t + 1.0, 3);
        assert!((o[2].0 + cfg.page_travel_px).abs() < 1e-3, "{o:?}");
        assert!(o[0].0.abs() < o[2].0.abs(), "le fond glisse moins : {o:?}");
        // Le pointeur s'ajoute au glissement de page.
        m.pointer_at(0.0, 500.0, (1000, 1000));
        for _ in 0..300 {
            t += 1.0 / 60.0;
            m.tick(t, 3);
        }
        let o = m.tick(t, 3);
        assert!(
            (o[2].0 - (cfg.max_offset_px - cfg.page_travel_px)).abs() < 1e-2,
            "{o:?}"
        );
    }

    #[test]
    fn long_pause_does_not_jump() {
        let mut m = Motion::new(ParallaxConfig::default());
        m.pointer_at(1000.0, 500.0, (1000, 1000));
        m.tick(0.0, 2);
        // 10 s sans image (aucun rafraîchissement) : le pas suivant reste petit.
        let o = m.tick(10.0, 2);
        assert!(o[1].0.abs() < 24.0 * 0.3, "{o:?}");
    }

    #[test]
    fn leaving_returns_to_center() {
        let mut m = Motion::new(ParallaxConfig::default());
        m.pointer_at(1000.0, 1000.0, (1000, 1000));
        let mut t = 0.0;
        for _ in 0..300 {
            t += 1.0 / 60.0;
            m.tick(t, 2);
        }
        m.pointer_left();
        assert!(m.animating());
        for _ in 0..300 {
            t += 1.0 / 60.0;
            m.tick(t, 2);
        }
        assert!(!m.animating());
        assert!(
            m.tick(t, 2)
                .iter()
                .all(|(x, y)| x.abs() < 1e-6 && y.abs() < 1e-6)
        );
    }
}
