//! L'application libcosmic : une surface layer-shell par écran.

use std::collections::{HashMap, HashSet};
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use cosmic::app::Core;
use cosmic::cctk::wayland_client::protocol::wl_output::WlOutput;
use cosmic::iced::core::window::Id as SurfaceId;
use cosmic::iced::event::wayland::{Event as WaylandEvent, OutputEvent};
use cosmic::iced::event::{self, PlatformSpecific};
use cosmic::iced::platform_specific::runtime::wayland::layer_surface::{
    IcedMargin, IcedOutput, SctkLayerSurfaceSettings,
};
use cosmic::iced::platform_specific::shell::wayland::commands::layer_surface::{
    Anchor, KeyboardInteractivity, Layer, destroy_layer_surface,
};
use cosmic::iced::{
    Alignment, Background, Border, Color, Length, Limits, Point, Size, Subscription, mouse, window,
};
use cosmic::prelude::*;
use cosmic::widget::{self, button, container, icon, text};
use phasma_core::pages::Home;
use phasma_core::pointer::PointerMessage;

use crate::model::{self, WheelPager};
use crate::{FetchFn, Flags, LaunchFn, ReloadFn, SaveFn, Tile, WidgetCard, WidgetValues};

const TILE: f32 = 112.0;
const SPACING: f32 = 20.0;
const ICON: u16 = 64;
/// Largeur d'une carte de widget.
const WIDGET_WIDTH: f32 = 300.0;
/// Marge du haut : le panneau de COSMIC.
const TOP: f32 = 72.0;

pub fn run(flags: Flags) -> Result<(), String> {
    let settings = cosmic::app::Settings::default()
        .no_main_window(true)
        .transparent(true)
        .exit_on_close(false);
    cosmic::app::run::<HomeApp>(settings, flags).map_err(|e| e.to_string())
}

/// Ce que montre un écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Les apps et widgets de la page.
    Normal,
    /// Même page, avec les boutons pour retirer ou déplacer les apps, ajouter ou retirer des pages.
    Edit,
    /// Toutes les apps installées : un clic ajoute l'app à la page courante.
    Drawer,
}

struct Surface {
    output: WlOutput,
    /// Nom de l'écran (`eDP-1`), pour le fond.
    name: String,
    page: usize,
    size: Size,
    pager: WheelPager,
    mode: Mode,
}

/// État d'un widget à l'écran.
#[derive(Default)]
struct WidgetState {
    values: Option<WidgetValues>,
    error: Option<String>,
    /// Instant (s depuis le démarrage) du dernier résultat.
    last: Option<f64>,
    loading: bool,
}

struct HomeApp {
    core: Core,
    widgets: HashMap<String, WidgetCard>,
    fetch: FetchFn,
    widget_states: HashMap<String, WidgetState>,
    home: Home,
    tiles: HashMap<String, Tile>,
    launch: LaunchFn,
    reload: ReloadFn,
    save: SaveFn,
    socket: Option<(UnixDatagram, PathBuf)>,
    surfaces: HashMap<SurfaceId, Surface>,
    start: Instant,
    error: Option<String>,
}

#[derive(Debug, Clone)]
enum Message {
    Output(Box<(OutputEvent, WlOutput)>),
    Launch(String),
    GoTo(SurfaceId, usize),
    Wheel(SurfaceId, f32),
    Cursor(SurfaceId, Point),
    CursorLeft(SurfaceId),
    Resized(SurfaceId, Size),
    Tick,
    WidgetData(String, Result<WidgetValues, String>),
    SetMode(SurfaceId, Mode),
    AddApp(SurfaceId, String),
    RemoveApp(SurfaceId, String),
    /// Déplace l'app vers la page suivante (`true`) ou précédente.
    MoveApp(SurfaceId, String, bool),
    AddPage(SurfaceId),
    RemovePage(SurfaceId),
}

impl HomeApp {
    fn send(&self, msg: &PointerMessage) {
        if let Some((sock, path)) = &self.socket {
            // Fond absent ou occupé : on perd le message, sans gêner l'accueil.
            let _ = sock.send_to(msg.encode().as_bytes(), path);
        }
    }

    fn installed(&self) -> HashSet<&str> {
        self.tiles.keys().map(String::as_str).collect()
    }

    /// Après une modification des pages : enregistre, ou affiche pourquoi c'est refusé.
    fn saved(&mut self, change: Result<(), String>) {
        self.error = change.and_then(|()| (self.save)(&self.home)).err();
    }

    /// Lance l'appel des widgets posés sur une page et arrivés à échéance (hors de l'interface).
    fn refresh_widgets(&mut self) -> cosmic::app::Task<Message> {
        let now = self.start.elapsed().as_secs_f64();
        let mut tasks = Vec::new();
        for id in self.home.all_widgets() {
            let Some(card) = self.widgets.get(id) else {
                continue;
            };
            let st = self.widget_states.entry(id.to_string()).or_default();
            if !model::widget_due(
                st.last,
                st.error.is_some(),
                st.loading,
                card.interval.as_secs_f64(),
                now,
            ) {
                continue;
            }
            st.loading = true;
            let (fetch, id) = (self.fetch.clone(), id.to_string());
            tasks.push(cosmic::task::future(async move {
                let (tx, rx) = cosmic::iced::futures::channel::oneshot::channel();
                let wid = id.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(fetch(&wid));
                });
                let result = rx.await.unwrap_or_else(|_| Err("appel interrompu".into()));
                Message::WidgetData(id, result)
            }));
        }
        cosmic::app::Task::batch(tasks)
    }

    fn card(&self, id: &str) -> Option<Element<'_, Message>> {
        let card = self.widgets.get(id)?;
        let st = self.widget_states.get(id);
        let mut col = widget::column::with_capacity(6)
            .spacing(4)
            .push(text(card.label.clone()).size(15).font(cosmic::font::bold()));
        match st.and_then(|s| s.values.as_ref()) {
            Some(values) => {
                for (label, value) in values {
                    col = col.push(
                        widget::row::with_children(vec![
                            text(label.clone()).size(13).width(Length::Fill).into(),
                            text(value.clone())
                                .size(15)
                                .font(cosmic::font::bold())
                                .into(),
                        ])
                        .spacing(12),
                    );
                }
            }
            None => col = col.push(text("Chargement…").size(13)),
        }
        if let Some(e) = st.and_then(|s| s.error.as_ref()) {
            col = col.push(text(e.clone()).size(11));
        }
        Some(
            container(col)
                .padding(12)
                .width(Length::Fixed(WIDGET_WIDTH))
                .class(cosmic::theme::Container::custom(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.5))),
                    text_color: Some(Color::WHITE),
                    border: Border {
                        radius: 16.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }))
                .into(),
        )
    }

    /// Icône d'app. `on_press` : ce que fait un clic (aucun en mode édition : ce sont les
    /// petits boutons dessous qui agissent).
    fn tile(
        &self,
        id: &str,
        on_press: Option<Message>,
        edit: Option<SurfaceId>,
    ) -> Element<'_, Message> {
        let t = &self.tiles[id];
        let picture = match t.icon.as_deref() {
            Some(p) if p.starts_with('/') => icon(icon::from_path(PathBuf::from(p))).size(ICON),
            Some(name) => icon::from_name(name).size(ICON).icon(),
            None => icon::from_name("application-x-executable")
                .size(ICON)
                .icon(),
        };
        let label = container(
            text(t.name.clone())
                .size(13)
                .width(Length::Fill)
                .align_x(Alignment::Center),
        )
        .padding([2, 6])
        .class(cosmic::theme::Container::custom(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.45))),
            text_color: Some(Color::WHITE),
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }));
        let mut parts: Vec<Element<'_, Message>> = vec![picture.into(), label.into()];
        if let Some(sid) = edit {
            let small = |mark: &'static str, msg: Message| -> Element<'_, Message> {
                button::custom(text(mark).size(14))
                    .class(cosmic::theme::Button::Standard)
                    .padding([2, 8])
                    .on_press(msg)
                    .into()
            };
            parts.push(
                widget::row::with_children(vec![
                    small("‹", Message::MoveApp(sid, id.to_string(), false)),
                    small("✕", Message::RemoveApp(sid, id.to_string())),
                    small("›", Message::MoveApp(sid, id.to_string(), true)),
                ])
                .spacing(4)
                .into(),
            );
        }
        button::custom(
            widget::column::with_children(parts)
                .spacing(6)
                .align_x(Alignment::Center)
                .width(Length::Fixed(TILE)),
        )
        .class(cosmic::theme::Button::Icon)
        .padding(6)
        .on_press_maybe(on_press)
        .into()
    }

    /// Grille d'icônes sur `width` pixels.
    fn grid<'a>(&'a self, tiles: Vec<Element<'a, Message>>, width: f32) -> Element<'a, Message> {
        let cols = model::columns((width - 2.0 * SPACING).max(TILE), TILE, SPACING);
        let mut rows: Vec<Element<'a, Message>> = Vec::new();
        let mut tiles = tiles.into_iter().peekable();
        while tiles.peek().is_some() {
            let row: Vec<Element<'a, Message>> = tiles.by_ref().take(cols).collect();
            rows.push(widget::row::with_children(row).spacing(SPACING).into());
        }
        widget::column::with_children(rows).spacing(SPACING).into()
    }

    /// Toutes les apps : un clic ajoute l'app à la page courante (déjà présente : grisée).
    fn drawer(&self, id: SurfaceId, s: &Surface) -> Element<'_, Message> {
        let mut all: Vec<&Tile> = self.tiles.values().collect();
        all.sort_by_key(|t| (t.name.to_lowercase(), t.id.clone()));
        let on_page: HashSet<&str> = self
            .home
            .pages
            .get(s.page)
            .map(|p| p.apps.iter().map(String::as_str).collect())
            .unwrap_or_default();
        let tiles = all
            .into_iter()
            .map(|t| {
                let press =
                    (!on_page.contains(t.id.as_str())).then(|| Message::AddApp(id, t.id.clone()));
                self.tile(&t.id, press, None)
            })
            .collect();
        let header = widget::row::with_children(vec![
            text(format!("Ajouter à la page {}", s.page + 1))
                .size(20)
                .width(Length::Fill)
                .into(),
            button::suggested("Terminé")
                .on_press(Message::SetMode(id, Mode::Normal))
                .into(),
        ])
        .align_y(Alignment::Center);
        let list = widget::scrollable(
            container(self.grid(tiles, s.size.width - 2.0 * SPACING)).width(Length::Fill),
        )
        .height(Length::Fill);
        container(widget::column::with_children(vec![header.into(), list.into()]).spacing(SPACING))
            .padding([TOP, SPACING, 96.0, SPACING])
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::custom(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.6))),
                text_color: Some(Color::WHITE),
                ..Default::default()
            }))
            .into()
    }
}

impl HomeApp {
    fn output_event(&mut self, ev: OutputEvent, output: WlOutput) -> cosmic::app::Task<Message> {
        match ev {
            OutputEvent::Created(info) => {
                let name = info.and_then(|i| i.name).unwrap_or_else(|| "?".to_string());
                let id = SurfaceId::unique();
                self.surfaces.insert(
                    id,
                    Surface {
                        output: output.clone(),
                        name,
                        page: self.home.home,
                        size: Size::ZERO,
                        pager: WheelPager::default(),
                        mode: Mode::Normal,
                    },
                );
                cosmic::task::message(cosmic::Action::Surface(
                    cosmic::surface::action::app_layer_shell(
                        |_| Default::default(),
                        move |_: &mut HomeApp| SctkLayerSurfaceSettings {
                            id,
                            layer: Layer::Bottom,
                            keyboard_interactivity: KeyboardInteractivity::None,
                            input_zone: None,
                            anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                            output: IcedOutput::Output(output.clone()),
                            namespace: "phasma-home".into(),
                            size: Some((None, None)),
                            margin: IcedMargin::default(),
                            // -1 : toute la hauteur, sous le panneau (posé au-dessus, couche « top »),
                            // pour avoir les mêmes coordonnées que le fond.
                            exclusive_zone: -1,
                            size_limits: Limits::NONE.min_width(1.0).min_height(1.0),
                        },
                        None,
                    ),
                ))
            }
            OutputEvent::Removed => {
                let gone: Vec<SurfaceId> = self
                    .surfaces
                    .iter()
                    .filter(|(_, s)| s.output == output)
                    .map(|(id, _)| *id)
                    .collect();
                let tasks = gone.into_iter().map(|id| {
                    self.surfaces.remove(&id);
                    destroy_layer_surface(id)
                });
                cosmic::app::Task::batch(tasks)
            }
            // Le nom de l'écran peut arriver après sa création : le fond en a besoin pour savoir
            // quel écran fait bouger le pointeur.
            OutputEvent::InfoUpdate(info) => {
                if let Some(name) = info.name {
                    for s in self.surfaces.values_mut().filter(|s| s.output == output) {
                        s.name.clone_from(&name);
                    }
                }
                cosmic::app::Task::none()
            }
        }
    }
}

impl cosmic::Application for HomeApp {
    type Executor = cosmic::executor::Default;
    type Flags = Flags;
    type Message = Message;

    const APP_ID: &'static str = "fr.phasma.Home";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, flags: Flags) -> (Self, cosmic::app::Task<Message>) {
        let socket = flags.pointer_socket.and_then(|path| {
            let s = UnixDatagram::unbound().ok()?;
            s.set_nonblocking(true).ok()?;
            Some((s, path))
        });
        let app = Self {
            core,
            widgets: flags.widgets,
            fetch: flags.fetch,
            widget_states: HashMap::new(),
            home: flags.home,
            tiles: flags.tiles,
            launch: flags.launch,
            reload: flags.reload,
            save: flags.save,
            socket,
            surfaces: HashMap::new(),
            start: Instant::now(),
            error: None,
        };
        (app, cosmic::app::Task::none())
    }

    fn subscription(&self) -> Subscription<Message> {
        let events = event::listen_with(|event, status, id| match event {
            cosmic::iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                Some(Message::Cursor(id, position))
            }
            cosmic::iced::Event::Mouse(mouse::Event::CursorLeft) => Some(Message::CursorLeft(id)),
            cosmic::iced::Event::Mouse(mouse::Event::WheelScrolled { delta })
                if status == event::Status::Ignored =>
            {
                let lines = match delta {
                    mouse::ScrollDelta::Lines { x, y } => -(if y.abs() >= x.abs() { y } else { x }),
                    mouse::ScrollDelta::Pixels { x, y } => {
                        -(if y.abs() >= x.abs() { y } else { x }) / 40.0
                    }
                };
                Some(Message::Wheel(id, lines))
            }
            cosmic::iced::Event::Window(window::Event::Resized(size)) => {
                Some(Message::Resized(id, size))
            }
            cosmic::iced::Event::Window(window::Event::Opened { size, .. }) => {
                Some(Message::Resized(id, size))
            }
            cosmic::iced::Event::PlatformSpecific(PlatformSpecific::Wayland(
                WaylandEvent::Output(ev, output),
            )) => Some(Message::Output(Box::new((ev, output)))),
            _ => None,
        });
        let tick = cosmic::iced::time::every(Duration::from_secs(2)).map(|_| Message::Tick);
        Subscription::batch([events, tick])
    }

    fn update(&mut self, message: Message) -> cosmic::app::Task<Message> {
        match message {
            Message::Output(out) => return self.output_event(out.0, out.1),

            Message::Launch(id) => {
                self.error = (self.launch)(&id)
                    .err()
                    .map(|e| format!("Lancement impossible : {e}"));
            }
            Message::SetMode(id, mode) => {
                if let Some(s) = self.surfaces.get_mut(&id) {
                    s.mode = mode;
                }
            }
            Message::AddApp(id, app) => {
                if let Some(page) = self.surfaces.get(&id).map(|s| s.page) {
                    let r = self.home.add_app(page, &app, None);
                    self.saved(r.map_err(|e| e.to_string()));
                }
            }
            Message::RemoveApp(id, app) => {
                if let Some(page) = self.surfaces.get(&id).map(|s| s.page) {
                    let r = self.home.remove_app(page, &app);
                    self.saved(r.map_err(|e| e.to_string()));
                }
            }
            Message::MoveApp(id, app, forward) => {
                if let Some(page) = self.surfaces.get(&id).map(|s| s.page) {
                    let to = self.home.neighbour(page, forward);
                    if to != page {
                        let r = self.home.move_app(page, &app, to, None);
                        self.saved(r.map_err(|e| e.to_string()));
                    }
                }
            }
            Message::AddPage(id) => {
                if let Some(page) = self.surfaces.get(&id).map(|s| s.page) {
                    match self.home.add_page(Some(page)) {
                        Ok(new) => {
                            // Les autres écrans gardent la même page (les index ont glissé).
                            for (sid, s) in &mut self.surfaces {
                                if *sid == id {
                                    s.page = new;
                                } else if s.page >= new {
                                    s.page += 1;
                                }
                            }
                            self.saved(Ok(()));
                        }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
            Message::RemovePage(id) => {
                if let Some(page) = self.surfaces.get(&id).map(|s| s.page) {
                    match self.home.remove_page(page) {
                        Ok(()) => {
                            let last = self.home.pages.len().saturating_sub(1);
                            for s in self.surfaces.values_mut() {
                                if s.page > page {
                                    s.page -= 1;
                                }
                                s.page = s.page.min(last);
                            }
                            self.saved(Ok(()));
                        }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
            Message::GoTo(id, page) => {
                if let Some(s) = self.surfaces.get_mut(&id)
                    && page < self.home.pages.len()
                {
                    s.page = page;
                    self.error = None;
                }
            }
            Message::Wheel(id, lines) => {
                let now = self.start.elapsed().as_secs_f64();
                let pages = &self.home;
                if let Some(s) = self.surfaces.get_mut(&id)
                    && let Some(forward) = s.pager.scroll(lines, now)
                {
                    s.page = pages.neighbour(s.page, forward);
                    self.error = None;
                }
            }
            Message::Cursor(id, p) => {
                if let Some(s) = self.surfaces.get(&id)
                    && s.size.width > 0.0
                {
                    self.send(&PointerMessage::At {
                        output: s.name.clone(),
                        x: f64::from(p.x),
                        y: f64::from(p.y),
                        width: f64::from(s.size.width),
                        height: f64::from(s.size.height),
                    });
                }
            }
            Message::CursorLeft(id) => {
                if let Some(s) = self.surfaces.get(&id) {
                    self.send(&PointerMessage::Left {
                        output: s.name.clone(),
                    });
                }
            }
            Message::Resized(id, size) => {
                if let Some(s) = self.surfaces.get_mut(&id) {
                    s.size = size;
                }
            }
            Message::Tick => {
                if let Some(home) = (self.reload)() {
                    self.home = home;
                    let last = self.home.pages.len().saturating_sub(1);
                    for s in self.surfaces.values_mut() {
                        s.page = s.page.min(last);
                    }
                }
                return self.refresh_widgets();
            }
            Message::WidgetData(id, result) => {
                let now = self.start.elapsed().as_secs_f64();
                let st = self.widget_states.entry(id).or_default();
                st.loading = false;
                st.last = Some(now);
                match result {
                    Ok(v) => {
                        st.values = Some(v);
                        st.error = None;
                    }
                    // Les dernières valeurs restent affichées, avec l'erreur en dessous.
                    Err(e) => st.error = Some(e),
                }
            }
        }
        cosmic::app::Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        // Pas de fenêtre principale : tout passe par `view_window`.
        widget::Space::new().into()
    }

    fn view_window(&self, id: SurfaceId) -> Element<'_, Message> {
        let Some(s) = self.surfaces.get(&id) else {
            return widget::Space::new().into();
        };
        if s.mode == Mode::Drawer {
            return self.drawer(id, s);
        }
        let edit = s.mode == Mode::Edit;
        let installed = self.installed();
        let apps = self.home.visible_apps(s.page, &installed);
        let cards: Vec<Element<'_, Message>> = self
            .home
            .pages
            .get(s.page)
            .map(|p| p.widgets.iter().filter_map(|w| self.card(w)).collect())
            .unwrap_or_default();
        let widgets_width = if cards.is_empty() {
            0.0
        } else {
            WIDGET_WIDTH + SPACING
        };
        let tiles = apps
            .iter()
            .map(|a| {
                if edit {
                    self.tile(a, None, Some(id))
                } else {
                    self.tile(a, Some(Message::Launch(a.to_string())), None)
                }
            })
            .collect();
        let grid = self.grid(tiles, s.size.width - widgets_width);
        let mut bar: Vec<Element<'_, Message>> = vec![
            button::standard("Apps")
                .on_press(Message::SetMode(id, Mode::Drawer))
                .into(),
        ];
        let dots = widget::row::with_children(
            (0..self.home.pages.len())
                .map(|i| {
                    let mark = if i == s.page { "●" } else { "○" };
                    button::custom(text(mark).size(18))
                        .class(cosmic::theme::Button::Icon)
                        .padding([4, 8])
                        .on_press(Message::GoTo(id, i))
                        .into()
                })
                .collect::<Vec<_>>(),
        )
        .spacing(4);
        bar.push(dots.into());
        if edit {
            bar.push(
                button::standard("+ Page")
                    .on_press(Message::AddPage(id))
                    .into(),
            );
            bar.push(
                button::destructive("Retirer la page")
                    .on_press(Message::RemovePage(id))
                    .into(),
            );
            bar.push(
                button::suggested("Terminé")
                    .on_press(Message::SetMode(id, Mode::Normal))
                    .into(),
            );
        } else {
            bar.push(
                button::standard("Modifier")
                    .on_press(Message::SetMode(id, Mode::Edit))
                    .into(),
            );
        }
        let bar = widget::row::with_children(bar)
            .spacing(12)
            .align_y(Alignment::Center);
        let mut top = widget::row::with_capacity(2)
            .push(container(grid).width(Length::Fill))
            .spacing(SPACING);
        if !cards.is_empty() {
            top = top.push(widget::column::with_children(cards).spacing(SPACING));
        }
        let mut body = widget::column::with_capacity(3)
            .push(
                container(top)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding([TOP, SPACING, SPACING, SPACING]),
            )
            .push(container(bar).center_x(Length::Fill).padding([0, 0, 96, 0]));
        if let Some(e) = &self.error {
            body = body.push(container(text(e.clone())).center_x(Length::Fill).padding(8));
        }
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
