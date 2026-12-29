//! Édition directe de l'accueil (LNX-92, retours de l'ISO du 2026-12-10) : un clic sélectionne
//! une app, un clic sur l'app déjà sélectionnée (donc un double clic) ou Entrée l'ouvre, Suppr la
//! retire, Échap désélectionne ; le clic droit ouvre un menu (sur une app : ouvrir, retirer,
//! changer de page ; sur le fond : ajouter des apps, modifier l'accueil, pages). Plus de bouton
//! « Modifier » sur l'accueil.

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
        let selected = self
            .selection
            .as_ref()
            .is_some_and(|(s, a)| *s == surface && a == app);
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
        let page: Element<'a, Message> = widget::mouse_area(page)
            .on_press(Message::Deselect)
            .on_right_press(Message::OpenMenu(surface, Target::Desk))
            .into();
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

    /// La sélection et le menu ne valent que pour ce qui était montré quand ils ont été faits
    /// (revue de Revuo sur #59) : une autre page sur leur écran (molette, points, bord, pages
    /// coupées), une page d'état, la veille ou le tableau de bord ouverts, ou une app qui n'est plus
    /// sur la page, les effacent. Sans ça, Suppr retirerait l'app de la page montrée, pas de celle
    /// sélectionnée. Chacun est jugé sur son propre écran : avec plusieurs écrans, un menu ouvert
    /// sur l'un ne touche pas la sélection faite sur l'autre.
    pub(super) fn drop_stale_edit(&mut self) {
        if self.selection.is_none() && self.menu.is_none() {
            return;
        }
        let blocked =
            self.sleep.is_some() || self.dashboard.is_some() || self.replacing_state().is_some();
        let installed = self.installed();
        let holds = |surface: SurfaceId, page: usize, app: Option<&str>| {
            !blocked
                && self
                    .surfaces
                    .get(&surface)
                    .is_some_and(|s| s.page == page && s.left == 0)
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
}
