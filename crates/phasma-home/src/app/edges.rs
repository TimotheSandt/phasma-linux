//! Bords teintés (SS3, LNX-76) : tant qu'un Screen State est actif, un liseré de sa couleur
//! fait le tour de chaque écran. Une surface transparente par écran, couche « overlay » (au-dessus
//! des fenêtres), sans entrée ni zone réservée : elle ne prend ni clic ni place.

use super::*;

/// Épaisseur du liseré, en pixels logiques.
pub(super) const EDGE_WIDTH: f32 = 4.0;

impl HomeApp {
    /// Couleur des bords voulue : celle de l'état actif, si SS3 est choisi.
    fn edge_color(&self) -> Option<phasma_core::style::Rgba> {
        self.look
            .signals
            .contains(&StateSignal::Edges)
            .then_some(self.look.state_color)
            .flatten()
    }

    /// Crée ou retire les bords selon l'état actif et les signaux choisis (après chaque message).
    pub(super) fn sync_edges(&mut self) -> cosmic::app::Task<Message> {
        let wanted = self.edge_color().is_some();
        let mut tasks = Vec::new();
        let stale: Vec<SurfaceId> = self
            .edges
            .iter()
            .filter(|(_, main)| !wanted || !self.surfaces.contains_key(main))
            .map(|(id, _)| *id)
            .collect();
        for id in stale {
            self.edges.remove(&id);
            tasks.push(destroy_layer_surface(id));
        }
        if wanted {
            let mains: Vec<(SurfaceId, WlOutput)> = self
                .surfaces
                .iter()
                .filter(|(main, _)| !self.edges.values().any(|m| m == *main))
                .map(|(id, s)| (*id, s.output.clone()))
                .collect();
            for (main, output) in mains {
                let id = SurfaceId::unique();
                self.edges.insert(id, main);
                tasks.push(cosmic::task::message(cosmic::Action::Surface(
                    cosmic::surface::action::app_layer_shell(
                        |_| Default::default(),
                        move |_: &mut HomeApp| SctkLayerSurfaceSettings {
                            id,
                            layer: Layer::Overlay,
                            keyboard_interactivity: KeyboardInteractivity::None,
                            // Aucune entrée : les clics passent aux fenêtres dessous.
                            input_zone: Some(Vec::new()),
                            anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                            output: IcedOutput::Output(output.clone()),
                            namespace: "phasma-bords".into(),
                            size: Some((None, None)),
                            margin: IcedMargin::default(),
                            exclusive_zone: -1,
                            size_limits: Limits::NONE.min_width(1.0).min_height(1.0),
                        },
                        None,
                    ),
                )));
            }
        }
        cosmic::app::Task::batch(tasks)
    }

    /// Le liseré : un cadre vide, bordé de la couleur de l'état.
    pub(super) fn edges_view(&self) -> Element<'_, Message> {
        let Some(c) = self.edge_color() else {
            return widget::Space::new().into();
        };
        container(widget::Space::new())
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::custom(move |_| {
                container::Style {
                    border: Border {
                        color: look::color(c),
                        width: EDGE_WIDTH,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                }
            }))
            .into()
    }
}
