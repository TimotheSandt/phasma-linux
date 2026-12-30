//! Édition directe de l'accueil (LNX-92, retours de l'ISO du 2026-12-10) : un clic sélectionne
//! une app, un clic sur l'app déjà sélectionnée (donc un double clic) ou Entrée l'ouvre, Suppr la
//! retire, Échap désélectionne ; le clic droit ouvre un menu (sur une app : ouvrir, retirer,
//! changer de page ; sur le fond : ajouter des apps, modifier l'accueil, pages). Plus de bouton
//! « Modifier » sur l'accueil.
//! Glisser une app (LNX-93) la range à côté d'une autre, ou sur un autre écran ; tenue au bord
//! de l'écran, elle fait tourner la page (attente plus longue avec plusieurs écrans).

use cosmic::iced::keyboard::{self, key::Named};
use cosmic::iced::{Alignment, Length, Point};
use cosmic::prelude::*;
use cosmic::widget::{self, button, container};

use super::{HomeApp, Message, Mode, SurfaceId, TILE};
use crate::look;
use crate::model::{self, MenuItem};

/// Largeur du menu, et hauteur d'une de ses lignes (pour le garder dans l'écran).
const MENU_WIDTH: f32 = 240.0;
const MENU_ROW: f32 = 36.0;

/// Ce sur quoi porte le clic droit.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Target {
    App(String),
    Desk,
}

/// Menu ouvert par un clic droit sur un écran de l'accueil.
#[derive(Debug, Clone)]
pub(super) struct Menu {
    pub surface: SurfaceId,
    /// Page montrée sur cet écran à l'ouverture : le menu ne vaut que pour elle.
    pub page: usize,
    pub at: Point,
    pub target: Target,
}

/// Bouton tenu sur une app : devient un glisser au-delà de `model::DRAG_START` px.
#[derive(Debug, Clone)]
pub(super) struct Press {
    pub surface: SurfaceId,
    pub app: String,
    /// Point d'appui ; `None` tant que l'écran n'a pas donné la position du pointeur.
    pub at: Option<Point>,
    /// L'app était déjà sélectionnée : relâchée sans glisser, elle s'ouvre (Q-11).
    pub was_selected: bool,
}

/// App en train d'être glissée (LNX-93).
#[derive(Debug, Clone)]
pub(super) struct AppDrag {
    pub app: String,
    /// Page d'où elle vient.
    pub from: usize,
    /// App survolée : l'app glissée s'y range à côté.
    pub hover: Option<String>,
    pub edge: model::EdgeHold,
}

/// Touches de l'édition directe, quand une app est sélectionnée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum EditKey {
    Delete,
    Open,
    Escape,
}

pub(super) fn edit_key(key: &keyboard::Key) -> Option<EditKey> {
    match key {
        keyboard::Key::Named(Named::Delete | Named::Backspace) => Some(EditKey::Delete),
        keyboard::Key::Named(Named::Enter) => Some(EditKey::Open),
        keyboard::Key::Named(Named::Escape) => Some(EditKey::Escape),
        _ => None,
    }
}

impl HomeApp {
    /// Une app de la page d'accueil : clic pour sélectionner, clic sur l'app sélectionnée pour
    /// l'ouvrir, clic droit pour son menu.
    pub(super) fn home_tile(&self, surface: SurfaceId, app: &str) -> Element<'_, Message> {
        let dragging = self.app_drag.as_ref();
        let selected = self
            .selection
            .as_ref()
            .is_some_and(|(s, a)| *s == surface && a == app)
            || dragging.is_some_and(|d| d.hover.as_deref() == Some(app));
        let style = if selected {
            look::selected_style(self.vlook())
        } else {
            container::Style::default()
        };
        let body = container(self.tile_body(app, None))
            .padding(6)
            .width(Length::Fixed(TILE + 12.0))
            .class(cosmic::theme::Container::custom(move |_| style));
        widget::mouse_area(body)
            .on_press(Message::Select(surface, app.to_string()))
            .on_right_press(Message::OpenMenu(surface, Target::App(app.to_string())))
            .on_enter(Message::AppHover(Some(app.to_string())))
            .on_exit(Message::AppHoverEnd(app.to_string()))
            .into()
    }

    /// Le fond d'un écran de l'accueil : un clic désélectionne et ferme le menu, le clic droit
    /// ouvre le menu du fond ; le menu ouvert sur cet écran se pose par-dessus.
    pub(super) fn desk<'a>(
        &'a self,
        surface: SurfaceId,
        size: (f32, f32),
        page: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let mut page: Element<'a, Message> = widget::mouse_area(page)
            .on_press(Message::Deselect)
            .on_right_press(Message::OpenMenu(surface, Target::Desk))
            .into();
        // L'icône de l'app glissée suit le pointeur.
        if let (Some(d), Some((cid, p))) = (self.app_drag.as_ref(), self.cursor)
            && cid == surface
        {
            let half = f32::from(super::ICON) / 2.0;
            let ghost = container(self.app_icon(&d.app, super::ICON))
                .padding([(p.y - half).max(0.0), 0.0, 0.0, (p.x - half).max(0.0)])
                .width(Length::Fill)
                .height(Length::Fill);
            page = cosmic::iced::widget::stack([page, ghost.into()]).into();
        }
        let Some(menu) = self.menu.as_ref().filter(|m| m.surface == surface) else {
            return page;
        };
        let items = self.menu_items(menu);
        let (x, y) = model::menu_origin(
            (menu.at.x, menu.at.y),
            (MENU_WIDTH, MENU_ROW * items.len() as f32 + 16.0),
            size,
        );
        let rows: Vec<Element<'_, Message>> = items
            .into_iter()
            .map(|item| {
                button::custom(widget::text(item.label()).size(14))
                    .class(cosmic::theme::Button::MenuItem)
                    .padding([8, 12])
                    .width(Length::Fill)
                    .on_press(Message::MenuPick(item))
                    .into()
            })
            .collect();
        let panel = look::panel_style(self.vlook(), 0.97);
        let boxed = container(widget::column::with_children(rows).spacing(0))
            .padding(8)
            .width(Length::Fixed(MENU_WIDTH))
            .class(cosmic::theme::Container::custom(move |_| panel));
        // Un clic dans le menu ne doit pas atteindre le fond (qui le fermerait), ni un clic
        // droit (qui rouvrirait un menu du fond à sa place ; revue de Revuo sur #59).
        let boxed = widget::mouse_area(boxed)
            .on_press(Message::Ignore)
            .on_right_press(Message::Ignore);
        let placed = container(boxed)
            .padding([y, 0.0, 0.0, x])
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::Start);
        cosmic::iced::widget::stack([page, placed.into()]).into()
    }

    fn menu_items(&self, menu: &Menu) -> Vec<MenuItem> {
        let page = self.page_of(menu.surface).unwrap_or(self.home.home);
        match &menu.target {
            Target::App(_) => model::app_menu(self.home.paged, page, self.home.pages.len()),
            Target::Desk => model::desk_menu(self.home.paged, self.home.pages.len()),
        }
    }

    pub(super) fn open_menu(&mut self, surface: SurfaceId, target: Target) {
        let at = self
            .cursor
            .filter(|(s, _)| *s == surface)
            .map_or(Point::ORIGIN, |(_, p)| p);
        // Le clic droit n'est pas retenu par l'app : le fond le reçoit juste après. Le menu de
        // l'app ouvert au même endroit reste.
        if target == Target::Desk
            && self.menu.as_ref().is_some_and(|m| {
                m.surface == surface && m.at == at && matches!(m.target, Target::App(_))
            })
        {
            return;
        }
        let page = self.page_of(surface).unwrap_or(self.home.home);
        if let Target::App(app) = &target {
            self.selection = Some((surface, app.clone()));
            self.selection_page = Some(page);
        }
        self.menu = Some(Menu {
            surface,
            page,
            at,
            target,
        });
    }

    /// Page d'accueil que montre cet écran, ou rien s'il montre autre chose : une page d'état,
    /// un état qui remplace l'accueil, la veille, le tableau de bord ou le lanceur.
    fn shown_home_page(&self, surface: SurfaceId) -> Option<usize> {
        let blocked = self.sleep.is_some()
            || self.dashboard.is_some()
            || self.launcher.is_some()
            || self.replacing_state().is_some();
        let s = self.surfaces.get(&surface)?;
        (!blocked && s.left == 0).then_some(s.page)
    }

    /// La sélection et le menu ne valent que pour ce qui était montré quand ils ont été faits
    /// (revue de Revuo sur #59) : une autre page sur leur écran (molette, points, bord, pages
    /// coupées), une page d'état, la veille, le tableau de bord ou le lanceur ouverts, ou une app qui n'est plus
    /// sur la page, les effacent. Sans ça, Suppr retirerait l'app de la page montrée, pas de celle
    /// sélectionnée. Chacun est jugé sur son propre écran : avec plusieurs écrans, un menu ouvert
    /// sur l'un ne touche pas la sélection faite sur l'autre.
    pub(super) fn drop_stale_edit(&mut self) {
        // Appui ou glisser en cours sur un écran qui ne montre plus l'accueil (lanceur, veille,
        // tableau de bord ouverts pendant l'appui, écran débranché) : son relâchement peut ne
        // jamais arriver. L'appui est oublié, l'app glissée reste où elle était (revue de Revuo
        // sur #69).
        if self
            .press
            .as_ref()
            .is_some_and(|p| self.shown_home_page(p.surface).is_none())
        {
            self.press = None;
            self.app_drag = None;
        }
        if self.selection.is_none() && self.menu.is_none() {
            return;
        }
        let installed = self.installed();
        let holds = |surface: SurfaceId, page: usize, app: Option<&str>| {
            self.shown_home_page(surface) == Some(page)
                && app.is_none_or(|a| self.home.visible_apps(page, &installed).contains(&a))
        };
        let selection_ok = self.selection.as_ref().is_none_or(|(surface, app)| {
            self.selection_page
                .is_some_and(|page| holds(*surface, page, Some(app)))
        });
        let menu_ok = self.menu.as_ref().is_none_or(|m| {
            let app = match &m.target {
                Target::App(a) => Some(a.as_str()),
                Target::Desk => None,
            };
            holds(m.surface, m.page, app)
        });
        if !selection_ok {
            self.selection = None;
            self.selection_page = None;
        }
        if !menu_ok {
            self.menu = None;
        }
    }

    pub(super) fn menu_pick(&mut self, item: MenuItem) -> cosmic::app::Task<Message> {
        let Some(menu) = self.menu.take() else {
            return cosmic::app::Task::none();
        };
        let id = menu.surface;
        let app = match menu.target {
            Target::App(a) => a,
            Target::Desk => String::new(),
        };
        let message = match item {
            MenuItem::Open => Message::Launch(app),
            MenuItem::Remove => Message::RemoveApp(id, app),
            MenuItem::MovePrevious => Message::MoveApp(id, app, false),
            MenuItem::MoveNext => Message::MoveApp(id, app, true),
            MenuItem::EditHome => Message::SetMode(id, Mode::Edit),
            MenuItem::NewPage => Message::AddPage(id),
            MenuItem::RemovePage => Message::RemovePage(id),
            MenuItem::Paged(on) => {
                self.change(|h| {
                    h.paged = on;
                    Ok(())
                });
                return cosmic::app::Task::none();
            }
            MenuItem::AddApps => {
                self.selection = None;
                if self.launcher.is_some() {
                    return cosmic::app::Task::none();
                }
                let task = self.toggle_launcher();
                if let Some(l) = self.launcher.as_mut() {
                    l.notice = Some("Clic droit sur une app : l'ajouter à l'accueil".into());
                }
                return task;
            }
        };
        if matches!(item, MenuItem::Open | MenuItem::Remove) {
            self.selection = None;
        }
        self.handle(message)
    }

    pub(super) fn edit_key_pressed(&mut self, key: EditKey) -> cosmic::app::Task<Message> {
        if key == EditKey::Escape {
            self.menu = None;
            self.selection = None;
            return cosmic::app::Task::none();
        }
        let Some((surface, app)) = self.selection.take() else {
            return cosmic::app::Task::none();
        };
        self.menu = None;
        match key {
            EditKey::Delete => self.handle(Message::RemoveApp(surface, app)),
            EditKey::Open => self.handle(Message::Launch(app)),
            EditKey::Escape => cosmic::app::Task::none(),
        }
    }

    /// Bouton tenu sur une app, puis le pointeur bouge : au-delà de quelques pixels, l'app est
    /// glissée.
    pub(super) fn app_drag_move(&mut self, surface: SurfaceId, p: Point) {
        if self.app_drag.is_none() {
            let Some(press) = self.press.as_mut() else {
                return;
            };
            if press.surface != surface {
                return;
            }
            let Some(at) = press.at else {
                press.at = Some(p);
                return;
            };
            if at.distance(p) < model::DRAG_START {
                return;
            }
            let app = press.app.clone();
            let from = self.page_of(surface).unwrap_or(self.home.home);
            self.menu = None;
            self.app_drag = Some(AppDrag {
                app,
                from,
                hover: None,
                edge: model::EdgeHold::default(),
            });
        }
    }

    /// Tenue au bord de l'écran pendant un glisser : la page tourne (pages activées).
    pub(super) fn app_drag_tick(&mut self) {
        let (Some(d), Some((id, p))) = (self.app_drag.as_mut(), self.cursor) else {
            return;
        };
        let Some(s) = self.surfaces.get(&id).filter(|s| s.size.width > 0.0) else {
            return;
        };
        let now = self.start.elapsed().as_secs_f64();
        let hold = model::edge_hold_secs(self.surfaces.len());
        if let Some(forward) = d.edge.update(p.x, s.size.width, now, hold) {
            let page = s.page;
            let to = self.home.neighbour(page, forward);
            if to != page
                && let Some(s) = self.surfaces.get_mut(&id)
            {
                s.page = to;
                s.left = 0;
                // Les tuiles de l'ancienne page sont parties sans forcément émettre leur sortie
                // (revue de Revuo sur #64).
                d.hover = None;
            }
        }
    }

    /// Bouton relâché : fin du clic, ou l'app glissée se pose sur la page de l'écran où est le
    /// pointeur, à côté de l'app survolée.
    pub(super) fn app_drop(&mut self) -> cosmic::app::Task<Message> {
        let press = self.press.take();
        let Some(d) = self.app_drag.take() else {
            // Simple clic, sans glisser, sur l'app déjà sélectionnée : elle s'ouvre (Q-11).
            return match press {
                Some(p) if p.was_selected => self.handle(Message::Launch(p.app)),
                _ => cosmic::app::Task::none(),
            };
        };
        let surface = self
            .cursor
            .map(|(id, _)| id)
            .filter(|id| self.surfaces.contains_key(id))
            .or(press.map(|p| p.surface));
        // Un écran qui ne montre pas l'accueil ne reçoit rien : l'app serait rangée sur une page
        // invisible (revue de Revuo sur #64). Elle reste où elle était.
        let Some(to) = surface.and_then(|id| self.shown_home_page(id)) else {
            return cosmic::app::Task::none();
        };
        let Some(apps) = self.home.pages.get(to).map(|p| p.apps.clone()) else {
            return cosmic::app::Task::none();
        };
        let hover = d.hover.as_deref();
        if to == d.from {
            let now = apps.iter().position(|a| *a == d.app);
            let place = model::drop_index(&apps, &d.app, hover);
            if place != now {
                self.change(|h| h.move_app(to, &d.app, to, place));
            }
        } else if !apps.contains(&d.app) {
            let place = model::drop_index(&apps, &d.app, hover);
            self.change(|h| h.move_app(d.from, &d.app, to, place));
        }
        if let Some(id) = surface {
            self.selection = Some((id, d.app));
            self.selection_page = Some(to);
        }
        cosmic::app::Task::none()
    }
}
