//! Animations des surfaces de PHASMA (MB1 à MB5, LNX-79) : ouverture et fermeture du lanceur,
//! du tableau de bord, de l'annonce d'un état et de la veille, apparition des widgets posés
//! sur le fond. Les courbes sont dans `phasma_core::motion` ; ici, leur dessin :
//! - l'opacité passe par un style « fondu » (`Look::faded`) que les vues lisent par `vlook` ;
//! - le décalage vertical par un `pin` qui déplace la surface entière ;
//! - les carrés de MB4 par un canvas posé sur le panneau.
//!
//! `PHASMA_MOTION_SCALE` (1 par défaut, jusqu'à 20) ralentit toutes les animations, pour les
//! voir ou les capturer.

use std::time::{Duration, Instant};

use cosmic::Element;
use cosmic::iced::platform_specific::shell::wayland::commands::layer_surface::destroy_layer_surface;
use cosmic::iced::widget::canvas;
use cosmic::iced::{Color, Length, Point, Rectangle, Size, mouse};
use cosmic::widget;
use phasma_core::motion::{self, Frame, Squares};
use phasma_core::style::{Look, Motion};

use super::{HomeApp, Message, SurfaceId};
use crate::look;

/// Une surface qui s'ouvre ou se ferme.
#[derive(Debug, Clone, Copy)]
pub(super) struct Appear {
    since: Instant,
    /// Ouverture demandée, surface pas encore montrée : l'animation attend qu'elle le soit.
    waiting: bool,
    closing: bool,
    motion: Motion,
    /// Distance entre la surface et le dock (MB2), px logiques.
    rise_from: f32,
}

/// Facteur de ralentissement lu dans l'environnement.
pub(super) fn time_scale() -> f32 {
    motion::time_scale(std::env::var("PHASMA_MOTION_SCALE").ok().as_deref())
}

/// Au plus ce délai d'attente de la surface ; l'animation part ensuite sans elle.
const WAIT_LIMIT: Duration = Duration::from_secs(1);

/// Intervalle des images pendant une animation.
pub(super) const FRAME: Duration = Duration::from_millis(16);

impl HomeApp {
    fn elapsed_ms(&self, a: &Appear) -> f32 {
        let elapsed = a.since.elapsed();
        let elapsed = if a.waiting {
            elapsed.saturating_sub(WAIT_LIMIT)
        } else {
            elapsed
        };
        elapsed.as_secs_f32() * 1000.0 / self.motion_scale
    }

    /// La surface `id` est à l'écran : son ouverture part de maintenant.
    pub(super) fn surface_opened(&mut self, id: SurfaceId) {
        if let Some(a) = self.appear.get_mut(&id)
            && a.waiting
        {
            a.waiting = false;
            a.since = Instant::now();
        }
    }

    /// Commence l'ouverture de `id` (rien à animer : la surface est là tout de suite).
    pub(super) fn appear(&mut self, id: SurfaceId, motion: Motion, rise_from: f32) {
        self.appear.insert(
            id,
            Appear {
                since: Instant::now(),
                waiting: true,
                closing: false,
                motion,
                rise_from,
            },
        );
        self.refresh_faded();
    }

    /// Commence la fermeture de `id`. `false` : rien à animer, à fermer tout de suite.
    /// Fermée en pleine ouverture, elle repart de là où elle en était.
    pub(super) fn leave(&mut self, id: SurfaceId, motion: Motion) -> bool {
        let now = Instant::now();
        let scale = self.motion_scale;
        let since = match self.appear.get(&id) {
            Some(a) if a.closing => return true,
            Some(a) => {
                // Même image à l'envers : temps de fermeture déjà « écoulé » à proportion.
                let open = motion::duration_ms(a.motion, false) as f32;
                let close = motion::duration_ms(a.motion, true) as f32;
                let done = (self.elapsed_ms(a) / open).clamp(0.0, 1.0);
                let ahead = (1.0 - done) * close * scale;
                now.checked_sub(Duration::from_secs_f32(ahead / 1000.0))
                    .unwrap_or(now)
            }
            None => now,
        };
        let rise_from = self.appear.get(&id).map_or(0.0, |a| a.rise_from);
        let motion = self.appear.get(&id).map_or(motion, |a| a.motion);
        self.appear.insert(
            id,
            Appear {
                since,
                waiting: false,
                closing: true,
                motion,
                rise_from,
            },
        );
        self.refresh_faded();
        true
    }

    /// Image de `id` en ce moment.
    pub(super) fn frame_of(&self, id: SurfaceId) -> Frame {
        match self.appear.get(&id) {
            Some(a) => motion::frame(a.motion, self.elapsed_ms(a), a.closing, a.rise_from),
            None => Frame::REST,
        }
    }

    pub(super) fn animating(&self) -> bool {
        !self.appear.is_empty()
    }

    /// Style vu par la surface en train d'être dessinée (fondu pendant son animation).
    pub(super) fn vlook(&self) -> &Look {
        self.viewing
            .get()
            .and_then(|id| self.faded.get(&id))
            .unwrap_or(&self.look)
    }

    /// Recalcule les styles fondus des surfaces animées.
    pub(super) fn refresh_faded(&mut self) {
        let mut faded = std::collections::HashMap::new();
        for &id in self.appear.keys() {
            let o = self.frame_of(id).opacity;
            if o < 1.0 {
                faded.insert(id, self.look.faded(o));
            }
        }
        self.faded = faded;
    }

    /// Une image de plus : animations finies retirées, surfaces fermées détruites.
    pub(super) fn motion_frame(&mut self) -> cosmic::app::Task<Message> {
        let mut done = Vec::new();
        for (&id, a) in &self.appear {
            if motion::finished(a.motion, self.elapsed_ms(a), a.closing) {
                done.push((id, a.closing));
            }
        }
        let mut tasks = Vec::new();
        for (id, closing) in done {
            self.appear.remove(&id);
            if closing {
                tasks.push(self.finish_leave(id));
            }
        }
        self.refresh_faded();
        cosmic::app::Task::batch(tasks)
    }

    /// Fin d'une fermeture : la surface s'en va pour de bon.
    fn finish_leave(&mut self, id: SurfaceId) -> cosmic::app::Task<Message> {
        if self.launcher.as_ref().is_some_and(|l| l.surface == id) {
            self.launcher = None;
        }
        if self.dashboard == Some(id) {
            self.dashboard = None;
        }
        if self.announce.as_ref().is_some_and(|a| a.surface == id) {
            self.announce = None;
        }
        if let Some(s) = &mut self.sleep {
            s.surfaces.retain(|s| *s != id);
            if s.surfaces.is_empty() {
                self.sleep = None;
            }
        }
        destroy_layer_surface(id)
    }

    /// Surface en train de se fermer (ses clics et touches ne comptent plus).
    pub(super) fn leaving(&self, id: SurfaceId) -> bool {
        self.appear.get(&id).is_some_and(|a| a.closing)
    }

    /// Décale toute la surface `id` selon son image (MB1 à MB3). Le `pin` reste à l'arrêt :
    /// l'arbre des widgets garde sa forme, et le champ de recherche son focus.
    pub(super) fn shift<'a>(
        &self,
        id: SurfaceId,
        content: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let f = self.frame_of(id);
        cosmic::iced::widget::pin(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .overflow(true)
            .y(f.dy)
            .into()
    }

    /// Carrés de MB4 posés sur `panel` (le panneau d'une surface), le temps de l'animation.
    /// Le canvas reste, vide, hors animation : même forme d'arbre (voir `shift`).
    pub(super) fn squares_over<'a>(
        &self,
        id: SurfaceId,
        panel: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let squares = self.frame_of(id).squares;
        let t = &self.look.tokens;
        let program = SquaresCanvas {
            squares,
            fill: look::color(t.background.with_alpha(245)),
            front: look::color(self.look.state_color.unwrap_or(self.look.accent)),
        };
        cosmic::iced::widget::stack([
            panel,
            widget::canvas(program)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        ])
        .into()
    }
}

/// Les carrés de MB4 sur une surface : couleur du fond du style, l'accent sur le front de la
/// vague. Aucun hors animation.
struct SquaresCanvas {
    squares: Option<Squares>,
    fill: Color,
    front: Color,
}

impl canvas::Program<Message, cosmic::Theme> for SquaresCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &cosmic::Renderer,
        _theme: &cosmic::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let Some(squares) = self.squares else {
            return vec![frame.into_geometry()];
        };
        let side = motion::SQUARE;
        let cols = (bounds.width / side).ceil().max(1.0) as u32;
        let rows = (bounds.height / side).ceil().max(1.0) as u32;
        let wave = match squares {
            Squares::Building(w) | Squares::Clearing(w) => w,
        };
        for col in 0..cols {
            for row in 0..rows {
                let threshold = motion::square_threshold(col, row, cols, rows);
                if !motion::square_shown(squares, threshold) {
                    continue;
                }
                let color = if (threshold - wave).abs() < 0.05 {
                    self.front
                } else {
                    self.fill
                };
                frame.fill_rectangle(
                    Point::new(col as f32 * side, row as f32 * side),
                    Size::new(side - 2.0, side - 2.0),
                    color,
                );
            }
        }
        vec![frame.into_geometry()]
    }
}
