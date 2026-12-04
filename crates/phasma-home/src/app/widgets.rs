//! Place des widgets sur le bureau (LNX-75) :
//! - WD1 libres : une surface transparente par écran, couche « bottom » comme l'accueil, sans
//!   entrée. Les cartes sont à la place choisie (`Page::spots`) ; en mode « Modifier », l'accueil
//!   montre une poignée par widget pour les déplacer. Le premier plan du fond devant les widgets
//!   (WS5) n'est pas fait : voir GAPS G-22 ;
//! - WD2 colonne : une surface sur le bord droit, couche « top », qui réserve sa place (les
//!   fenêtres s'arrangent à côté) ;
//! - WD3 grille : les cartes à côté des apps, sur la page (comme en L4) ;
//! - WD4 tableau de bord : Super + W (`phasma-shell dashboard`) montre tous les widgets en
//!   grand, sur un voile qui assombrit les fenêtres ; Échap ou un clic à côté le ferme.

use cosmic::iced::keyboard::{self, key::Named};
use cosmic::iced::{Background, Color, Padding};
use phasma_core::pages::clamp_spot;
use phasma_core::style::WidgetPlacement;

use super::*;

/// Largeur de la colonne WD2 (cartes et marges).
pub(super) const COLUMN_WIDTH: f32 = WIDGET_WIDTH + 2.0 * SPACING;
/// Largeur d'une carte du tableau de bord (WD4, « en grand »).
const DASHBOARD_CARD: f32 = 380.0;
/// Hauteur de la poignée d'un widget libre (mode « Modifier »).
const HANDLE_HEIGHT: f32 = 32.0;

/// Surfaces de widgets d'un écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Extra {
    /// WD1 : cartes libres, sous l'accueil.
    Free,
    /// WD2 : colonne de droite.
    Column,
}

/// Widget libre en cours de déplacement (WD1, mode « Modifier »).
#[derive(Debug, Clone)]
pub(super) struct Drag {
    pub surface: SurfaceId,
    pub page: usize,
    pub widget: String,
    /// Écart entre le pointeur et le coin de la carte, en pixels.
    pub grab: Vector,
}

pub(super) use cosmic::iced::Vector;

impl HomeApp {
    fn extra_wanted(&self) -> Option<Extra> {
        match self.look.widgets {
            WidgetPlacement::BetweenLayers => Some(Extra::Free),
            WidgetPlacement::Column => Some(Extra::Column),
            WidgetPlacement::Grid => None,
        }
    }

    /// Crée ou retire les surfaces de widgets selon la place choisie (après chaque message).
    pub(super) fn sync_widget_surfaces(&mut self) -> cosmic::app::Task<Message> {
        let wanted = self.extra_wanted();
        let mut tasks = Vec::new();
        // Surfaces en trop : place changée, ou écran parti.
        let stale: Vec<SurfaceId> = self
            .extras
            .iter()
            .filter(|(_, (kind, main))| Some(*kind) != wanted || !self.surfaces.contains_key(main))
            .map(|(id, _)| *id)
            .collect();
        for id in stale {
            self.extras.remove(&id);
            tasks.push(destroy_layer_surface(id));
        }
        if let Some(kind) = wanted {
            let mains: Vec<(SurfaceId, WlOutput)> = self
                .surfaces
                .iter()
                .filter(|(main, _)| !self.extras.values().any(|(_, m)| m == *main))
                .map(|(id, s)| (*id, s.output.clone()))
                .collect();
            for (main, output) in mains {
                tasks.push(self.open_extra(kind, main, output));
            }
        }
        cosmic::app::Task::batch(tasks)
    }

    fn open_extra(
        &mut self,
        kind: Extra,
        main: SurfaceId,
        output: WlOutput,
    ) -> cosmic::app::Task<Message> {
        let id = SurfaceId::unique();
        self.extras.insert(id, (kind, main));
        self.appear(id, self.look.motion, self.dock_distance());
        let settings = move |_: &mut HomeApp| match kind {
            Extra::Free => SctkLayerSurfaceSettings {
                id,
                // Même couche que l'accueil, toujours au-dessus du fond ; l'ordre entre les deux
                // n'importe pas (transparentes, et celle-ci sans entrée).
                layer: Layer::Bottom,
                keyboard_interactivity: KeyboardInteractivity::None,
                // Aucune entrée : l'accueil reçoit tout.
                input_zone: Some(Vec::new()),
                anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                output: IcedOutput::Output(output.clone()),
                namespace: "phasma-widgets-libres".into(),
                size: Some((None, None)),
                margin: IcedMargin::default(),
                exclusive_zone: -1,
                size_limits: Limits::NONE.min_width(1.0).min_height(1.0),
            },
            Extra::Column => SctkLayerSurfaceSettings {
                id,
                layer: Layer::Top,
                keyboard_interactivity: KeyboardInteractivity::None,
                input_zone: None,
                anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::RIGHT,
                output: IcedOutput::Output(output.clone()),
                namespace: "phasma-widgets-colonne".into(),
                size: Some((Some(COLUMN_WIDTH as u32), None)),
                margin: IcedMargin::default(),
                // Les fenêtres s'arrangent à côté de la colonne.
                exclusive_zone: COLUMN_WIDTH as i32,
                size_limits: Limits::NONE.min_width(1.0).min_height(1.0),
            },
        };
        cosmic::task::message(cosmic::Action::Surface(
            cosmic::surface::action::app_layer_shell(|_| Default::default(), settings, None),
        ))
    }

    /// Widgets montrés par la surface de widgets d'un écran : ceux de sa page.
    fn page_widgets(&self, main: SurfaceId) -> (usize, Vec<String>) {
        let page = self.page_of(main).unwrap_or(self.home.home);
        let widgets = self
            .home
            .pages
            .get(page)
            .map(|p| p.widgets.clone())
            .unwrap_or_default();
        (page, widgets)
    }

    pub(super) fn extra_view(&self, kind: Extra, main: SurfaceId) -> Element<'_, Message> {
        match kind {
            Extra::Free => self.free_view(main),
            Extra::Column => self.column_view(),
        }
    }

    /// WD1 : chaque carte à sa place, sur fond transparent.
    fn free_view(&self, main: SurfaceId) -> Element<'_, Message> {
        let Some(s) = self.surfaces.get(&main) else {
            return widget::Space::new().into();
        };
        // Une page d'état montrée à la place des apps cache aussi les widgets de la page.
        if s.left > 0 || self.replacing_state().is_some() || s.mode == Mode::Drawer {
            return widget::Space::new().into();
        }
        let (page, widgets) = self.page_widgets(main);
        let layers: Vec<Element<'_, Message>> = widgets
            .iter()
            .filter_map(|w| {
                let [x, y] = self.spot_of(page, w);
                let card = self.card(w)?;
                Some(
                    container(card)
                        .padding(Padding {
                            top: y * s.size.height,
                            left: x * s.size.width,
                            ..Padding::ZERO
                        })
                        .into(),
                )
            })
            .collect();
        cosmic::iced::widget::stack(layers)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// Place d'un widget libre, celle du déplacement en cours d'abord.
    fn spot_of(&self, page: usize, widget: &str) -> [f32; 2] {
        self.home
            .pages
            .get(page)
            .map_or([0.0, 0.0], |p| p.spot(widget))
    }

    /// WD2 : tous les widgets posés, en colonne.
    fn column_view(&self) -> Element<'_, Message> {
        let cards: Vec<Element<'_, Message>> = self
            .home
            .all_widgets()
            .into_iter()
            .filter_map(|w| self.card(w))
            .collect();
        let empty = cards.is_empty();
        let mut col = widget::column::with_children(cards).spacing(SPACING);
        if empty {
            col = col.push(text("Aucun widget posé (phasma-shell widget-add)").size(13));
        }
        container(widget::scrollable(col).height(Length::Fill))
            .padding([SPACING, SPACING])
            .width(Length::Fill)
            .height(Length::Fill)
            .class({
                let style = look::panel_style(self.vlook(), 0.35);
                cosmic::theme::Container::custom(move |_| container::Style {
                    border: Border::default(),
                    ..style
                })
            })
            .into()
    }

    /// Poignées des widgets libres (WD1), en mode « Modifier » : à glisser pour déplacer.
    pub(super) fn free_handles(&self, id: SurfaceId, s: &Surface) -> Option<Element<'_, Message>> {
        if self.look.widgets != WidgetPlacement::BetweenLayers || s.mode != Mode::Edit {
            return None;
        }
        let (page, widgets) = self.page_widgets(id);
        let handles: Vec<Element<'_, Message>> = widgets
            .iter()
            .map(|w| {
                let [x, y] = self.spot_of(page, w);
                let label = self.widgets.get(w).map_or(w.as_str(), |c| c.label.as_str());
                let style = look::selected_style(self.vlook());
                let handle = widget::mouse_area(
                    container(text(format!("✥ {label}")).size(13))
                        .padding([6, 10])
                        .width(Length::Fixed(WIDGET_WIDTH))
                        .class(cosmic::theme::Container::custom(move |_| style)),
                )
                .on_press(Message::DragStart(id, w.clone()));
                container(handle)
                    .padding(Padding {
                        // Juste au-dessus de la carte, pour ne pas cacher son titre.
                        top: (y * s.size.height - HANDLE_HEIGHT).max(0.0),
                        left: x * s.size.width,
                        ..Padding::ZERO
                    })
                    .into()
            })
            .collect();
        Some(cosmic::iced::widget::stack(handles).into())
    }

    pub(super) fn drag_start(&mut self, id: SurfaceId, widget: String) {
        let (Some(s), Some((cid, p))) = (self.surfaces.get(&id), self.cursor) else {
            return;
        };
        if cid != id {
            return;
        }
        let page = s.page;
        let [x, y] = self.spot_of(page, &widget);
        let grab = Vector::new(p.x - x * s.size.width, p.y - y * s.size.height);
        self.drag = Some(Drag {
            surface: id,
            page,
            widget,
            grab,
        });
    }

    /// Le pointeur bouge pendant un déplacement : la carte suit (enregistrée au lâcher).
    pub(super) fn drag_move(&mut self, id: SurfaceId, p: Point) {
        let Some(d) = self.drag.as_ref().filter(|d| d.surface == id) else {
            return;
        };
        let Some(s) = self.surfaces.get(&id).filter(|s| s.size.width > 0.0) else {
            return;
        };
        let spot = clamp_spot(
            (p.x - d.grab.x) / s.size.width,
            (p.y - d.grab.y) / s.size.height,
        );
        if let Some(page) = self.home.pages.get_mut(d.page) {
            page.spots.insert(d.widget.clone(), spot);
        }
    }

    pub(super) fn drag_end(&mut self) {
        let Some(d) = self.drag.take() else { return };
        let [x, y] = self.spot_of(d.page, &d.widget);
        self.change(|h| h.set_spot(d.page, &d.widget, x, y));
    }

    /// Super + W : montre ou cache le tableau de bord (WD4) sur l'écran actif.
    pub(super) fn toggle_dashboard(&mut self) -> cosmic::app::Task<Message> {
        let mut gone = cosmic::app::Task::none();
        if let Some(id) = self.dashboard {
            if !self.leaving(id) {
                // Fermé en l'animant ; il s'en va à la fin de l'animation.
                self.leave(id, self.look.motion);
                return cosmic::app::Task::none();
            }
            // Rouvert pendant sa fermeture : l'ancien s'en va tout de suite.
            self.dashboard = None;
            self.appear.remove(&id);
            gone = destroy_layer_surface(id);
        }
        if !self.look.dashboard {
            eprintln!("tableau de bord désactivé (phasma-shell style set dashboard on)");
            return gone;
        }
        let id = SurfaceId::unique();
        self.dashboard = Some(id);
        self.appear(id, self.look.motion, self.dock_distance());
        let open = cosmic::task::message(cosmic::Action::Surface(
            cosmic::surface::action::app_layer_shell(
                |_| Default::default(),
                move |_: &mut HomeApp| SctkLayerSurfaceSettings {
                    id,
                    layer: Layer::Overlay,
                    keyboard_interactivity: KeyboardInteractivity::Exclusive,
                    input_zone: None,
                    anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                    output: IcedOutput::Active,
                    namespace: "phasma-tableau".into(),
                    size: Some((None, None)),
                    margin: IcedMargin::default(),
                    exclusive_zone: -1,
                    size_limits: Limits::NONE.min_width(1.0).min_height(1.0),
                },
                None,
            ),
        ));
        // Tous les widgets installés sont appelés, pas seulement ceux posés.
        cosmic::app::Task::batch([gone, open, self.refresh_widgets()])
    }

    /// Une carte en grand, toujours sur un fond (lisible par-dessus les fenêtres).
    fn big_card(&self, id: &str) -> Option<Element<'_, Message>> {
        let card = self.widgets.get(id)?;
        let st = self.widget_states.get(id);
        let mut col = widget::column::with_capacity(6).spacing(8).push(
            text(card.label.clone())
                .size(20)
                .font(look::display_font(self.vlook().typeface, true)),
        );
        match st.and_then(|s| s.values.as_ref()) {
            Some(reading) => {
                for (label, value) in &reading.display {
                    col = col.push(
                        widget::row::with_children(vec![
                            text(label.clone()).size(15).width(Length::Fill).into(),
                            text(value.clone())
                                .size(22)
                                .font(cosmic::font::bold())
                                .into(),
                        ])
                        .spacing(12)
                        .align_y(Alignment::Center),
                    );
                }
            }
            None => col = col.push(text("Chargement…").size(15)),
        }
        if let Some(e) = st.and_then(|s| s.error.as_ref()) {
            col = col.push(text(e.clone()).size(12));
        }
        let style = look::card_style(self.vlook(), true);
        Some(
            widget::mouse_area(
                container(col)
                    .padding(20)
                    .width(Length::Fixed(DASHBOARD_CARD))
                    .class(cosmic::theme::Container::custom(move |_| style)),
            )
            .on_press(Message::Ignore)
            .into(),
        )
    }

    /// WD4 : voile sombre et tous les widgets installés, en grand.
    pub(super) fn dashboard_view(&self, id: SurfaceId) -> Element<'_, Message> {
        let width = self.surfaces_size(id).width;
        let mut ids: Vec<&String> = self.widgets.keys().collect();
        ids.sort_by_key(|w| (self.widgets[*w].label.to_lowercase(), (*w).clone()));
        let cards: Vec<Element<'_, Message>> =
            ids.iter().filter_map(|w| self.big_card(w)).collect();
        let cols = model::columns(
            (width - 4.0 * SPACING).max(DASHBOARD_CARD),
            DASHBOARD_CARD,
            SPACING,
        );
        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let row: Vec<Element<'_, Message>> = cards.by_ref().take(cols).collect();
            rows.push(widget::row::with_children(row).spacing(SPACING).into());
        }
        if rows.is_empty() {
            rows.push(
                text("Aucun widget installé (phasma-shell widget-add)")
                    .size(16)
                    .into(),
            );
        }
        let title = text("Tableau de bord")
            .size(28)
            .font(look::display_font(self.vlook().typeface, true));
        let body = widget::column::with_capacity(2)
            .push(title)
            .push(widget::scrollable(
                widget::column::with_children(rows).spacing(SPACING),
            ))
            .spacing(SPACING)
            .align_x(Alignment::Center);
        let ink = look::color(self.vlook().tokens.ink);
        let dim = 0.62 * self.vlook().opacity;
        let body = self.squares_over(id, body.into());
        widget::mouse_area(
            container(body)
                .padding([TOP + SPACING, 2.0 * SPACING])
                .center_x(Length::Fill)
                .height(Length::Fill)
                .class(cosmic::theme::Container::custom(move |_| {
                    container::Style {
                        // Les fenêtres dessous, assombries.
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, dim))),
                        text_color: Some(ink),
                        ..Default::default()
                    }
                })),
        )
        .on_press(Message::ToggleDashboard)
        .into()
    }

    /// Taille connue d'une surface (celle de l'accueil du même écran à défaut).
    fn surfaces_size(&self, id: SurfaceId) -> Size {
        self.sizes
            .get(&id)
            .copied()
            .or_else(|| self.surfaces.values().map(|s| s.size).next())
            .unwrap_or(Size::new(1280.0, 800.0))
    }
}

/// Échap ferme le tableau de bord.
pub(super) fn dashboard_key(key: &keyboard::Key) -> bool {
    matches!(key, keyboard::Key::Named(Named::Escape))
}
