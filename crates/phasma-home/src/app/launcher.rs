//! Lanceur PHASMA (LNX-74), ouvert par la touche Super (`phasma-shell launcher`) : une surface
//! au-dessus de tout, avec le clavier, sur l'écran actif. Quatre dispositions (LA1 à LA4) ; un
//! clic hors du lanceur ou Échap le ferme.

use chrono::{Datelike, Timelike};
use cosmic::iced::keyboard::{self, key::Named};
use phasma_core::launcher::{self as search, Category, Entry, RecentFile};
use phasma_core::states::ActivationSource;
use phasma_core::style::{BarLayout, LauncherLayout};

use super::*;

/// Champ de recherche du lanceur, pour lui donner le clavier à l'ouverture.
fn input_id() -> cosmic::widget::Id {
    cosmic::widget::Id::new("phasma-lanceur")
}

/// Donne le clavier au champ de recherche (à l'ouverture de la surface).
pub(super) fn focus() -> cosmic::app::Task<Message> {
    cosmic::widget::text_input::focus(input_id())
}

pub(super) struct Launcher {
    pub surface: SurfaceId,
    pub layout: LauncherLayout,
    pub query: String,
    pub selected: usize,
    pub category: Option<Category>,
    pub recent: Vec<RecentFile>,
    /// Écran d'accueil sous la souris à l'ouverture : celui de l'écran du lanceur, où va une
    /// app ajoutée d'un clic droit (le pointeur est ensuite sur la surface du lanceur).
    pub home: Option<SurfaceId>,
    /// Réponse au dernier clic droit (« ajoutée à l'accueil », ou pourquoi non).
    pub notice: Option<String>,
}

/// Ce qu'un résultat ouvre.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Pick {
    App(String),
    State(String),
    Page(usize),
    File(String),
}

/// Touches du lanceur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Key {
    Up,
    Down,
    Enter,
    Escape,
}

pub(super) fn key_of(key: &keyboard::Key) -> Option<Key> {
    match key {
        keyboard::Key::Named(Named::ArrowUp) => Some(Key::Up),
        keyboard::Key::Named(Named::ArrowDown | Named::Tab) => Some(Key::Down),
        keyboard::Key::Named(Named::Escape) => Some(Key::Escape),
        keyboard::Key::Named(Named::Enter) => Some(Key::Enter),
        _ => None,
    }
}

/// Flux des demandes reçues sur la socket du lanceur (touche Super, et Super + W pour le
/// tableau de bord). `&PathBuf` : imposé par
/// `Subscription::run_with`.
#[allow(clippy::ptr_arg)]
pub(super) fn requests(
    path: &PathBuf,
) -> impl cosmic::iced::futures::Stream<Item = Message> + use<> {
    use cosmic::iced::futures::{SinkExt, StreamExt};
    let path = path.clone();
    cosmic::iced::stream::channel(4, async move |mut out| {
        let (tx, mut rx) = cosmic::iced::futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            // Socket laissée par un accueil arrêté : remplacée ; accueil vivant : gardée.
            // Un ancien fil du même accueil peut mettre jusqu'à 1 s à rendre le socket.
            let claimed =
                match phasma_core::launcher::claim_socket_within(&path, Duration::from_secs(3)) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("lanceur : socket {} : {e}", path.display());
                        return;
                    }
                };
            let sock = &claimed.socket;
            // Réveil chaque seconde : le fil s'arrête avec l'abonnement et rend le socket.
            let _ = sock.set_read_timeout(Some(Duration::from_secs(1)));
            let mut buf = [0u8; 64];
            loop {
                let n = match sock.recv(&mut buf) {
                    Ok(n) => n,
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                    {
                        if tx.is_closed() {
                            break;
                        }
                        continue;
                    }
                    Err(_) => break,
                };
                let msg = match &buf[..n] {
                    m if m == phasma_core::launcher::TOGGLE => Message::ToggleLauncher,
                    // Super + W, même socket (LNX-75).
                    m if m == phasma_core::launcher::DASHBOARD => Message::ToggleDashboard,
                    // `phasma-shell sleep` (VR2, LNX-78).
                    m if m == phasma_core::sleep::SHOW => Message::ShowSleep,
                    _ => continue,
                };
                if tx.unbounded_send(msg).is_err() {
                    break;
                }
            }
            // `claimed` lâché ici : le socket est rendu s'il est encore le nôtre.
        });
        while let Some(msg) = rx.next().await {
            let _ = out.send(msg).await;
        }
    })
}

/// « mercredi 3 décembre ».
pub(super) fn short_date(now: &chrono::DateTime<chrono::Local>) -> String {
    format!(
        "{} {} {}",
        FR_DAYS[now.weekday().num_days_from_monday() as usize],
        now.day(),
        FR_MONTHS[now.month0() as usize]
    )
}

const FR_DAYS: [&str; 7] = [
    "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
];
const FR_MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

impl HomeApp {
    pub(super) fn toggle_launcher(&mut self) -> cosmic::app::Task<Message> {
        // Rouvert pendant sa fermeture : l'ancien s'en va tout de suite, un nouveau s'ouvre.
        let mut gone = cosmic::app::Task::none();
        if self.launcher_leaving()
            && let Some(old) = self.launcher.take()
        {
            self.appear.remove(&old.surface);
            gone = destroy_layer_surface(old.surface);
        }
        if self.launcher.is_some() {
            return self.close_launcher();
        }
        let surface = SurfaceId::unique();
        let layout = self.look.launcher;
        let recent = if layout == LauncherLayout::BarMenu {
            (self.recent)()
        } else {
            Vec::new()
        };
        self.launcher = Some(Launcher {
            surface,
            layout,
            query: String::new(),
            selected: 0,
            category: None,
            recent,
            home: self
                .cursor
                .map(|(id, _)| id)
                .filter(|id| self.surfaces.contains_key(id)),
            notice: None,
        });
        self.appear(surface, self.look.motion, self.dock_distance());
        let open = cosmic::task::message(cosmic::Action::Surface(
            cosmic::surface::action::app_layer_shell(
                |_| Default::default(),
                move |_: &mut HomeApp| SctkLayerSurfaceSettings {
                    id: surface,
                    layer: Layer::Overlay,
                    keyboard_interactivity: KeyboardInteractivity::Exclusive,
                    input_zone: None,
                    anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                    output: IcedOutput::Active,
                    namespace: "phasma-lanceur".into(),
                    size: Some((None, None)),
                    margin: IcedMargin::default(),
                    exclusive_zone: -1,
                    size_limits: Limits::NONE.min_width(1.0).min_height(1.0),
                },
                None,
            ),
        ));
        cosmic::app::Task::batch([gone, open, focus()])
    }

    /// Ferme le lanceur en l'animant ; il s'en va à la fin de l'animation.
    pub(super) fn close_launcher(&mut self) -> cosmic::app::Task<Message> {
        if let Some(id) = self.launcher.as_ref().map(|l| l.surface) {
            self.leave(id, self.look.motion);
        }
        cosmic::app::Task::none()
    }

    /// Lanceur en train de se fermer : il n'écoute plus.
    pub(super) fn launcher_leaving(&self) -> bool {
        self.launcher
            .as_ref()
            .is_some_and(|l| self.leaving(l.surface))
    }

    /// Distance entre le haut des surfaces et le dock, pour MB2 : la hauteur de l'écran.
    pub(super) fn dock_distance(&self) -> f32 {
        self.surfaces
            .values()
            .map(|s| s.size.height)
            .fold(0.0, f32::max)
            .max(600.0)
    }

    /// Page d'accueil montrée sur le premier écran (pour « les apps de la page »).
    fn current_page(&self) -> usize {
        self.surfaces
            .values()
            .map(|s| s.page)
            .next()
            .unwrap_or(self.home.home)
    }

    /// Apps de l'état actif, sinon celles de la page d'accueil montrée.
    fn context_apps(&self) -> Vec<String> {
        let installed = self.installed();
        if let Some(d) = self
            .engine
            .active
            .as_ref()
            .and_then(|a| self.state(&a.state_id))
            .filter(|d| !d.apps.is_empty())
        {
            return d
                .apps
                .iter()
                .filter(|a| installed.contains(a.as_str()))
                .cloned()
                .collect();
        }
        self.home
            .visible_apps(self.current_page(), &installed)
            .into_iter()
            .map(String::from)
            .collect()
    }

    fn entries(&self, l: &Launcher) -> Vec<Entry<Pick>> {
        let mut out: Vec<Entry<Pick>> = self
            .tiles
            .values()
            .filter(|t| l.category.is_none() || Category::of(&t.categories) == l.category)
            .map(|t| Entry {
                key: Pick::App(t.id.clone()),
                name: t.name.clone(),
                extra: t.generic_name.iter().chain(&t.keywords).cloned().collect(),
                boost: 0,
            })
            .collect();
        if matches!(l.layout, LauncherLayout::Palette | LauncherLayout::BarMenu) {
            out.extend(self.states.iter().map(|d| Entry {
                key: Pick::State(d.id.clone()),
                name: d.name.clone(),
                extra: vec!["screen state".into(), "état".into()],
                boost: 50,
            }));
            // Pages coupées : rien à chercher parmi elles.
            let pages = if self.home.paged {
                self.home.pages.len()
            } else {
                0
            };
            out.extend((0..pages).map(|i| Entry {
                key: Pick::Page(i),
                name: format!("Page {}", i + 1),
                extra: Vec::new(),
                boost: 0,
            }));
        }
        out.extend(l.recent.iter().map(|f| Entry {
            key: Pick::File(f.uri.clone()),
            name: f.name.clone(),
            extra: Vec::new(),
            boost: 0,
        }));
        out
    }

    /// Résultats montrés, dans l'ordre du clavier.
    pub(super) fn launcher_results(&self, l: &Launcher) -> Vec<Pick> {
        let q = l.query.trim();
        if !q.is_empty() {
            let limit = match l.layout {
                LauncherLayout::Palette | LauncherLayout::BarMenu => 12,
                LauncherLayout::Grid | LauncherLayout::Index => usize::MAX,
            };
            return search::search(q, &self.entries(l), limit);
        }
        match l.layout {
            LauncherLayout::Grid => search::search("", &self.entries(l), usize::MAX),
            LauncherLayout::Index => self.context_apps().into_iter().map(Pick::App).collect(),
            LauncherLayout::Palette | LauncherLayout::BarMenu => {
                let mut out: Vec<Pick> = Vec::new();
                if let Some(a) = &self.engine.active {
                    out.push(Pick::State(a.state_id.clone()));
                }
                out.extend(self.context_apps().into_iter().map(Pick::App));
                if l.layout == LauncherLayout::BarMenu {
                    out.extend(l.recent.iter().map(|f| Pick::File(f.uri.clone())));
                } else {
                    out.truncate(9);
                }
                out
            }
        }
    }

    pub(super) fn launcher_key(&mut self, key: Key) -> cosmic::app::Task<Message> {
        if self.launcher_leaving() {
            return cosmic::app::Task::none();
        }
        let Some(l) = &self.launcher else {
            return cosmic::app::Task::none();
        };
        let count = self.launcher_results(l).len();
        let Some(l) = &mut self.launcher else {
            return cosmic::app::Task::none();
        };
        match key {
            Key::Escape => return self.close_launcher(),
            Key::Enter => return self.launcher_submit(),
            Key::Down if count > 0 => l.selected = (l.selected + 1) % count,
            Key::Up if count > 0 => l.selected = (l.selected + count - 1) % count,
            Key::Up | Key::Down => {}
        }
        cosmic::app::Task::none()
    }

    pub(super) fn launcher_query(&mut self, q: String) {
        if let Some(l) = &mut self.launcher {
            l.query = q;
            l.selected = 0;
            // La réponse au dernier clic droit ne vaut plus pour la nouvelle liste.
            l.notice = None;
        }
    }

    pub(super) fn launcher_category(&mut self, c: Option<Category>) {
        if let Some(l) = &mut self.launcher {
            l.category = c;
            l.selected = 0;
            l.notice = None;
        }
    }

    /// Entrée : le résultat choisi au clavier.
    pub(super) fn launcher_submit(&mut self) -> cosmic::app::Task<Message> {
        if self.launcher_leaving() {
            return cosmic::app::Task::none();
        }
        let pick = self
            .launcher
            .as_ref()
            .and_then(|l| self.launcher_results(l).into_iter().nth(l.selected));
        match pick {
            Some(p) => self.pick(p),
            None => cosmic::app::Task::none(),
        }
    }

    pub(super) fn pick(&mut self, p: Pick) -> cosmic::app::Task<Message> {
        match p {
            Pick::App(id) => {
                self.error = (self.launch)(&id)
                    .err()
                    .map(|e| format!("Lancement impossible : {e}"));
            }
            Pick::State(id) => {
                if self.engine.active.as_ref().is_none_or(|a| a.state_id != id) {
                    let auto = self.state(&id).is_some_and(|d| d.trigger().is_automatic());
                    let cmd = if self.engine.is_suspended(&id) {
                        EngineCommand::Resume {
                            state_id: id,
                            ends_with_event: auto,
                        }
                    } else {
                        EngineCommand::Activate {
                            state_id: id,
                            source: ActivationSource::User,
                            ends_with_event: false,
                        }
                    };
                    self.user_command(&cmd);
                    self.clamp_left();
                }
            }
            Pick::Page(i) => {
                for s in self.surfaces.values_mut() {
                    s.page = i.min(self.home.pages.len().saturating_sub(1));
                    s.left = 0;
                    s.mode = Mode::Normal;
                }
            }
            Pick::File(uri) => {
                self.error = (self.open)(&uri)
                    .err()
                    .map(|e| format!("Ouverture impossible : {e}"));
            }
        }
        self.close_launcher()
    }

    pub(super) fn app_icon(&self, id: &str, size: u16) -> Element<'_, Message> {
        match self.tiles.get(id).and_then(|t| t.icon.as_deref()) {
            Some(p) if p.starts_with('/') => icon(icon::from_path(PathBuf::from(p))).size(size),
            Some(name) => icon::from_name(name).size(size).icon(),
            None => icon::from_name("application-x-executable")
                .size(size)
                .icon(),
        }
        .opacity(self.vlook().opacity)
        .into()
    }

    /// Titre, détail et icône d'un résultat.
    fn describe_pick(&self, p: &Pick) -> (String, String, Element<'_, Message>) {
        match p {
            Pick::App(id) => {
                let t = self.tiles.get(id);
                (
                    t.map_or_else(|| id.clone(), |t| t.name.clone()),
                    t.and_then(|t| t.generic_name.clone()).unwrap_or_default(),
                    self.app_icon(id, 32),
                )
            }
            Pick::State(id) => {
                let d = self.state(id);
                let active = self
                    .engine
                    .active
                    .as_ref()
                    .is_some_and(|a| &a.state_id == id);
                let color = d
                    .and_then(ScreenStateDef::accent)
                    .unwrap_or(self.vlook().accent);
                (
                    d.map_or_else(|| id.clone(), |d| d.name.clone()),
                    if active {
                        "Screen State actif".into()
                    } else {
                        "Screen State : activer".into()
                    },
                    dot(color, 14.0),
                )
            }
            Pick::Page(i) => (
                format!("Page {}", i + 1),
                "Aller à la page".into(),
                icon::from_name("view-paged-symbolic")
                    .size(24)
                    .icon()
                    .into(),
            ),
            Pick::File(uri) => (
                l_name(uri),
                "Fichier récent".into(),
                icon::from_name("text-x-generic").size(32).icon().into(),
            ),
        }
    }

    /// Ligne de liste (palette, menu) : icône, titre, détail ; surlignée si choisie.
    fn pick_row(&self, p: &Pick, selected: bool) -> Element<'_, Message> {
        let (title, detail, picture) = self.describe_pick(p);
        let mut words = widget::column::with_capacity(2).push(text(title).size(15));
        if !detail.is_empty() {
            words = words.push(text(detail).size(11));
        }
        let row = widget::row::with_children(vec![
            container(picture)
                .width(Length::Fixed(36.0))
                .center_x(Length::Fixed(36.0))
                .into(),
            words.width(Length::Fill).into(),
        ])
        .spacing(12)
        .align_y(Alignment::Center);
        let style = if selected {
            look::selected_style(self.vlook())
        } else {
            container::Style::default()
        };
        let item = button::custom(
            container(row)
                .padding([6, 10])
                .width(Length::Fill)
                .class(cosmic::theme::Container::custom(move |_| style)),
        )
        .class(cosmic::theme::Button::Icon)
        .padding(0)
        .width(Length::Fill)
        .on_press(Message::LauncherPick(p.clone()));
        self.addable(p, item.into())
    }

    fn search_field(&self, l: &Launcher, placeholder: &'static str) -> Element<'_, Message> {
        widget::search_input(placeholder, l.query.clone())
            .id(input_id())
            .on_input(Message::LauncherQuery)
            .on_submit(|_| Message::LauncherSubmit)
            .size(18)
            .width(Length::Fill)
            .into()
    }

    pub(super) fn launcher_view(&self, l: &Launcher) -> Element<'_, Message> {
        let results = self.launcher_results(l);
        let body: Element<'_, Message> = match l.layout {
            LauncherLayout::Palette => self.palette(l, &results),
            LauncherLayout::Grid => self.grid_launcher(l, &results),
            LauncherLayout::Index => self.index_launcher(l, &results),
            LauncherLayout::BarMenu => self.bar_menu(l, &results),
        };
        // Fond : un clic hors du lanceur le ferme (le lanceur lui-même arrête le clic).
        let veil = match l.layout {
            LauncherLayout::Palette => 0.35,
            LauncherLayout::Grid | LauncherLayout::Index => 0.0,
            LauncherLayout::BarMenu => 0.01,
        };
        let backdrop = container::Style {
            background: Some(cosmic::iced::Background::Color(cosmic::iced::Color {
                a: veil * self.vlook().opacity,
                ..cosmic::iced::Color::BLACK
            })),
            ..Default::default()
        };
        widget::mouse_area(
            container(body)
                .width(Length::Fill)
                .height(Length::Fill)
                .class(cosmic::theme::Container::custom(move |_| backdrop)),
        )
        .on_press(Message::ToggleLauncher)
        .into()
    }

    /// Le lanceur lui-même : arrête les clics (sinon ils fermeraient le lanceur).
    /// Il porte aussi les carrés de MB4.
    fn shield<'a>(&self, l: &Launcher, content: Element<'a, Message>) -> Element<'a, Message> {
        let content = match &l.notice {
            Some(n) => {
                let style = look::panel_style(self.vlook(), 0.96);
                let note = container(text(n.clone()).size(14))
                    .padding([8, 14])
                    .class(cosmic::theme::Container::custom(move |_| style));
                cosmic::iced::widget::stack([
                    content,
                    container(note)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(Alignment::Center)
                        .align_y(Alignment::End)
                        .padding(24)
                        .into(),
                ])
                .into()
            }
            None => content,
        };
        let content = self.squares_over(l.surface, content);
        widget::mouse_area(content).on_press(Message::Ignore).into()
    }

    /// Une app du lanceur, avec le clic droit qui l'ajoute à l'accueil (LNX-91).
    fn addable<'a>(&self, p: &Pick, item: Element<'a, Message>) -> Element<'a, Message> {
        match p {
            Pick::App(id) => widget::mouse_area(item)
                .on_right_press(Message::LauncherAddHome(id.clone()))
                .into(),
            _ => item,
        }
    }

    /// Page où va une app ajoutée : celle de l'écran où le lanceur s'est ouvert (revue de #56),
    /// sinon du dernier écran d'accueil survolé, sinon du premier écran.
    fn target_page(&self) -> usize {
        self.launcher
            .as_ref()
            .and_then(|l| l.home)
            .or(self.cursor.map(|(id, _)| id))
            .and_then(|id| self.surfaces.get(&id).map(|s| s.page))
            .unwrap_or_else(|| self.current_page())
    }

    /// Clic droit sur une app du lanceur : ajoutée à la fin de la page montrée.
    pub(super) fn add_from_launcher(&mut self, app: &str) {
        let page = self.target_page();
        let name = self
            .tiles
            .get(app)
            .map_or_else(|| app.to_string(), |t| t.name.clone());
        let notice = if self
            .home
            .pages
            .get(page)
            .is_some_and(|p| p.apps.iter().any(|a| a == app))
        {
            format!("« {name} » est déjà sur l'accueil")
        } else if self.change(|h| h.add_app(page, app, None)) {
            format!("« {name} » ajoutée à l'accueil")
        } else {
            self.error
                .clone()
                .unwrap_or_else(|| format!("« {name} » n'a pas pu être ajoutée"))
        };
        if let Some(l) = self.launcher.as_mut() {
            l.notice = Some(notice);
        }
    }

    /// LA2 : palette au centre, la recherche d'abord.
    fn palette(&self, l: &Launcher, results: &[Pick]) -> Element<'_, Message> {
        let mut list = widget::column::with_capacity(results.len()).spacing(2);
        for (i, p) in results.iter().enumerate() {
            list = list.push(self.pick_row(p, i == l.selected));
        }
        if results.is_empty() {
            list = list.push(container(text("Rien trouvé").size(13)).padding(10));
        }
        let panel = look::panel_style(self.vlook(), 0.96);
        let boxed = container(
            widget::column::with_capacity(2)
                .push(self.search_field(l, "Apps, Screen States, pages…"))
                .push(widget::scrollable(list).height(Length::Shrink))
                .spacing(12),
        )
        .padding(16)
        .width(Length::Fixed(640.0))
        .max_height(520.0)
        .class(cosmic::theme::Container::custom(move |_| panel));
        container(self.shield(l, boxed.into()))
            .center_x(Length::Fill)
            .padding([160, 0, 0, 0])
            .into()
    }

    /// LA1 : grille plein écran, par catégorie, la recherche en haut.
    fn grid_launcher(&self, l: &Launcher, results: &[Pick]) -> Element<'_, Message> {
        let mut chips: Vec<Element<'_, Message>> = vec![chip("Toutes", l.category.is_none(), None)];
        let present: HashSet<Category> = self
            .tiles
            .values()
            .filter_map(|t| Category::of(&t.categories))
            .collect();
        chips.extend(
            Category::ALL
                .into_iter()
                .filter(|c| present.contains(c))
                .map(|c| chip(c.label(), l.category == Some(c), Some(c))),
        );
        let tiles = results
            .iter()
            .enumerate()
            .filter_map(|(i, p)| match p {
                Pick::App(id) if self.tiles.contains_key(id) => {
                    let t = self.tile(id, Some(Message::LauncherPick(p.clone())), None);
                    let t = self.addable(p, t);
                    Some(if i == l.selected {
                        let style = look::selected_style(self.vlook());
                        container(t)
                            .class(cosmic::theme::Container::custom(move |_| style))
                            .into()
                    } else {
                        t
                    })
                }
                _ => None,
            })
            .collect();
        let width = self
            .surfaces
            .values()
            .map(|s| s.size.width)
            .fold(0.0, f32::max)
            .max(800.0);
        let panel = {
            let mut s = look::panel_style(self.vlook(), 0.98);
            s.border = Border::default();
            s
        };
        let content = widget::column::with_capacity(3)
            .push(
                container(self.search_field(l, "Chercher une app"))
                    .center_x(Length::Fill)
                    .max_width(720.0),
            )
            .push(widget::row::with_children(chips).spacing(8).wrap())
            .push(
                widget::scrollable(
                    container(self.grid(tiles, width - 4.0 * SPACING)).width(Length::Fill),
                )
                .height(Length::Fill),
            )
            .spacing(SPACING);
        self.shield(
            l,
            container(content)
                .padding([TOP, 2.0 * SPACING, SPACING, 2.0 * SPACING])
                .width(Length::Fill)
                .height(Length::Fill)
                .class(cosmic::theme::Container::custom(move |_| panel))
                .into(),
        )
    }

    /// LA3 : les apps de l'état en grands mots, l'heure et les infos à droite.
    fn index_launcher(&self, l: &Launcher, results: &[Pick]) -> Element<'_, Message> {
        let font = look::display_font(self.vlook().typeface, true);
        let accent = look::color(self.vlook().accent);
        let mut words = widget::column::with_capacity(results.len()).spacing(4);
        for (i, p) in results.iter().enumerate() {
            let (title, _, _) = self.describe_pick(p);
            let selected = i == l.selected;
            let label = text(title)
                .size(if selected { 60 } else { 52 })
                .font(font)
                .class(if selected {
                    cosmic::theme::Text::Color(accent)
                } else {
                    cosmic::theme::Text::Default
                });
            let word = button::custom(label)
                .class(cosmic::theme::Button::Icon)
                .padding([0, 4])
                .on_press(Message::LauncherPick(p.clone()));
            words = words.push(self.addable(p, word.into()));
        }
        let now = chrono::Local::now();
        let date = short_date(&now);
        let mut side = widget::column::with_capacity(4)
            .push(
                text(format!("{:02}:{:02}", now.hour(), now.minute()))
                    .size(96)
                    .font(font),
            )
            .push(text(date).size(20))
            .spacing(8)
            .align_x(Alignment::End);
        if let Some(d) = self
            .engine
            .active
            .as_ref()
            .and_then(|a| self.state(&a.state_id))
        {
            side = side
                .push(text(format!("État : {}", d.name)).size(16))
                .push(text(states::describe(&d.trigger())).size(12));
        }
        let panel = {
            let mut s = look::panel_style(self.vlook(), 0.98);
            s.border = Border::default();
            s
        };
        let content = widget::row::with_capacity(2)
            .push(
                widget::column::with_capacity(2)
                    .push(container(self.search_field(l, "Toutes les apps")).max_width(420.0))
                    .push(widget::scrollable(words).height(Length::Fill))
                    .spacing(SPACING)
                    .width(Length::FillPortion(3)),
            )
            .push(
                container(side)
                    .width(Length::FillPortion(2))
                    .align_x(cosmic::iced::alignment::Horizontal::Right),
            )
            .spacing(2.0 * SPACING);
        self.shield(
            l,
            container(content)
                .padding([TOP, 3.0 * SPACING, 2.0 * SPACING, 3.0 * SPACING])
                .width(Length::Fill)
                .height(Length::Fill)
                .class(cosmic::theme::Container::custom(move |_| panel))
                .into(),
        )
    }

    /// LA4 : menu attaché à la barre : épinglées (apps de la page ou de l'état), récents.
    fn bar_menu(&self, l: &Launcher, results: &[Pick]) -> Element<'_, Message> {
        let mut list = widget::column::with_capacity(results.len() + 2).spacing(2);
        let mut last_kind = None;
        for (i, p) in results.iter().enumerate() {
            let kind = match p {
                Pick::File(_) => "Récents",
                _ if l.query.trim().is_empty() => {
                    if self.engine.active.is_some() {
                        "Pour l'état en cours"
                    } else {
                        "Épinglées"
                    }
                }
                _ => "Résultats",
            };
            if last_kind != Some(kind) {
                list = list.push(container(text(kind).size(12)).padding([8, 10, 2, 10]));
                last_kind = Some(kind);
            }
            list = list.push(self.pick_row(p, i == l.selected));
        }
        let panel = look::panel_style(self.vlook(), 0.97);
        let menu = container(
            widget::column::with_capacity(2)
                .push(self.search_field(l, "Chercher"))
                .push(widget::scrollable(list).height(Length::Fill))
                .spacing(10),
        )
        .padding(12)
        .width(Length::Fixed(420.0))
        .height(Length::Fixed(560.0))
        .class(cosmic::theme::Container::custom(move |_| panel));
        // Attaché au coin de la barre : en bas avec BA2, en haut sinon.
        let bottom = self.vlook().bar == BarLayout::SingleBottom;
        container(self.shield(l, menu.into()))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(if bottom {
                [0.0, 0.0, 56.0, 8.0]
            } else {
                [56.0, 0.0, 0.0, 8.0]
            })
            .align_y(if bottom {
                cosmic::iced::alignment::Vertical::Bottom
            } else {
                cosmic::iced::alignment::Vertical::Top
            })
            .into()
    }
}

/// Nom affiché d'un fichier récent (dernier morceau, décodé).
fn l_name(uri: &str) -> String {
    search::file_name(uri).unwrap_or_else(|| uri.to_string())
}

fn chip<'a>(label: &'a str, on: bool, c: Option<Category>) -> Element<'a, Message> {
    let b = if on {
        button::suggested(label)
    } else {
        button::standard(label)
    };
    b.on_press(Message::LauncherCategory(c)).into()
}
