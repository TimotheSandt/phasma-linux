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
use cosmic::iced::{Alignment, Border, Length, Limits, Point, Size, Subscription, mouse, window};
use cosmic::prelude::*;
use cosmic::widget::{self, button, container, icon, text};
use phasma_core::pages::Home;
use phasma_core::pointer::PointerMessage;

use crate::model::{self, WheelPager};

mod edges;
mod edit;
mod launcher;
mod motion;
mod sleep;
mod widgets;
use phasma_core::states::{
    self, DeactivationReason, DisplayMode, EngineCommand, EngineState, ScreenStateDef, Transition,
    TriggerDebouncer,
};

use crate::look;
use crate::{
    FetchFn, Flags, LaunchFn, OpenFn, RecentFn, ReloadEngineFn, ReloadFn, ReloadStatesFn,
    ReloadStyleFn, SaveEngineFn, SaveFn, Tile, WidgetCard, WidgetReading,
};
use phasma_core::style::{Look, Parallax, StateSignal, StyleSettings, WidgetPlacement};

const TILE: f32 = 112.0;
const SPACING: f32 = 20.0;
const ICON: u16 = 64;
/// Largeur d'une carte de widget.
const WIDGET_WIDTH: f32 = 300.0;
/// Marge du haut : le panneau de COSMIC.
const TOP: f32 = 72.0;
/// Taille de l'annonce de bascule (SS2).
const ANNOUNCE_WIDTH: u32 = 520;
const ANNOUNCE_HEIGHT: u32 = 96;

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
}

struct Surface {
    output: WlOutput,
    /// Nom de l'écran (`eDP-1`), pour le fond.
    name: String,
    page: usize,
    /// Page de gauche montrée (1 = la plus proche de l'accueil) ; 0 : pages d'accueil.
    left: usize,
    size: Size,
    pager: WheelPager,
    mode: Mode,
    /// Place de la page envoyée au fond (LNX-77), pour ne l'envoyer qu'au changement.
    view_sent: Option<(f64, f64)>,
}

/// Une page à gauche de l'accueil : l'état actif en mode « à gauche », ou un état en pause.
#[derive(Debug, Clone, PartialEq)]
enum LeftPage {
    Active(String),
    Suspended(String),
}

/// État d'un widget à l'écran.
#[derive(Default)]
struct WidgetState {
    values: Option<WidgetReading>,
    error: Option<String>,
    /// Instant (s depuis le démarrage) du dernier résultat.
    last: Option<f64>,
    loading: bool,
}

struct HomeApp {
    core: Core,
    states: Vec<ScreenStateDef>,
    engine: EngineState,
    save_engine: SaveEngineFn,
    reload_engine: ReloadEngineFn,
    reload_states: ReloadStatesFn,
    style: StyleSettings,
    reload_style: ReloadStyleFn,
    /// Style retenu : celui de l'utilisateur, ou celui qu'impose l'état actif.
    look: Look,
    /// Dernier style envoyé à COSMIC (et s'il fallait l'appliquer), pour n'écrire qu'aux
    /// changements.
    synced: Option<(Look, bool)>,
    /// Fil unique des écritures dans COSMIC (dans l'ordre, la dernière demande gagne).
    cosmic_writer: crate::writer::LatestWriter<(Look, bool)>,
    debouncer: TriggerDebouncer,
    /// Dernière évaluation des déclencheurs (s depuis le démarrage).
    last_eval: Option<f64>,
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
    /// Annonce de bascule à l'écran (SS2).
    announce: Option<Announce>,
    /// Lanceur ouvert (LNX-74), socket de la touche Super, ouverture de fichiers, récents.
    launcher: Option<launcher::Launcher>,
    launcher_socket: Option<PathBuf>,
    open: OpenFn,
    recent: RecentFn,
    /// Surfaces de widgets (WD1 libres, WD2 colonne) : leur sorte et la surface d'accueil de
    /// leur écran (LNX-75).
    extras: HashMap<SurfaceId, (widgets::Extra, SurfaceId)>,
    /// Bords teintés (SS3) : surface de bord → surface d'accueil de son écran.
    edges: HashMap<SurfaceId, SurfaceId>,
    /// Widget libre en cours de déplacement.
    drag: Option<widgets::Drag>,
    /// Dernière position du pointeur, et sur quelle surface.
    cursor: Option<(SurfaceId, Point)>,
    /// App sélectionnée d'un clic sur un écran de l'accueil (LNX-92).
    selection: Option<(SurfaceId, String)>,
    /// Page montrée sur l'écran de la sélection quand elle a été faite : s'il en montre une
    /// autre, elle ne vaut plus (`drop_stale_edit`). Le menu garde la sienne (`Menu::page`).
    selection_page: Option<usize>,
    /// Menu du clic droit ouvert (LNX-92).
    menu: Option<edit::Menu>,
    /// Bouton tenu sur une app, et app glissée (LNX-93).
    press: Option<edit::Press>,
    app_drag: Option<edit::AppDrag>,
    /// Tableau de bord ouvert (WD4).
    dashboard: Option<SurfaceId>,
    /// Veille montrée (VR2), et ses contours déjà prêts.
    sleep: Option<sleep::SleepScreen>,
    contour_cache: Option<sleep::ContourCache>,
    contour_loading: bool,
    /// Taille des surfaces hors accueil (tableau de bord).
    sizes: HashMap<SurfaceId, Size>,
    /// Surfaces qui s'ouvrent ou se ferment (MB1 à MB5, LNX-79), et leur style fondu.
    appear: HashMap<SurfaceId, motion::Appear>,
    faded: HashMap<SurfaceId, Look>,
    /// `PHASMA_MOTION_SCALE` : animations ralenties.
    motion_scale: f32,
    /// Surface dont la vue est en train d'être construite (pour `vlook`).
    viewing: std::cell::Cell<Option<SurfaceId>>,
    start: Instant,
    error: Option<String>,
}

/// Annonce d'un état qui vient de démarrer (SS2) : une surface au-dessus de tout, en haut de
/// l'écran actif, quelques secondes.
struct Announce {
    surface: SurfaceId,
    state: String,
    /// Instant (s depuis le démarrage) où elle est apparue.
    since: f64,
}

#[derive(Debug, Clone)]
enum Message {
    Output(Box<(OutputEvent, WlOutput)>),
    Launch(String),
    GoTo(SurfaceId, usize),
    /// Molette en lignes, à l'horizontale et à la verticale (positif = vers la droite, le bas).
    Wheel(SurfaceId, f32, f32),
    Cursor(SurfaceId, Point),
    CursorLeft(SurfaceId),
    Resized(SurfaceId, Size),
    Tick,
    WidgetData(String, Result<WidgetReading, String>),
    /// Action de l'utilisateur sur les Screen States (boutons des pages d'état).
    StateCmd(SurfaceId, EngineCommand),
    /// Aller à une page de gauche (1 = la plus proche de l'accueil), 0 = pages d'accueil.
    GoLeft(SurfaceId, usize),
    SetMode(SurfaceId, Mode),
    RemoveApp(SurfaceId, String),
    /// Déplace l'app vers la page suivante (`true`) ou précédente.
    MoveApp(SurfaceId, String, bool),
    AddPage(SurfaceId),
    RemovePage(SurfaceId),
    CloseAnnounce,
    /// Touche Super : montre ou cache le lanceur.
    ToggleLauncher,
    LauncherQuery(String),
    LauncherSubmit,
    LauncherPick(launcher::Pick),
    /// Clic droit sur une app du lanceur : l'ajouter à la page montrée (LNX-91).
    LauncherAddHome(String),
    /// Édition directe (LNX-92) : sélection d'un clic, clic sur le fond, clic droit, menu,
    /// touches quand une app est sélectionnée.
    Select(SurfaceId, String),
    Deselect,
    OpenMenu(SurfaceId, edit::Target),
    MenuPick(model::MenuItem),
    EditKey(edit::EditKey),
    /// Glisser une app (LNX-93) : app survolée, quittée, bouton relâché, attente au bord.
    AppHover(Option<String>),
    AppHoverEnd(String),
    AppDrop,
    AppDragTick,
    LauncherCategory(Option<phasma_core::launcher::Category>),
    LauncherKey(SurfaceId, launcher::Key),
    /// Clic arrêté (dans le lanceur, pour ne pas le fermer).
    Ignore,
    /// Super + W : montre ou cache le tableau de bord (WD4).
    ToggleDashboard,
    /// Début et fin du déplacement d'un widget libre (WD1).
    DragStart(SurfaceId, String),
    DragEnd,
    /// Le compositeur signale l'inactivité (`true`) ou le retour de l'utilisateur (VR2).
    Idle(bool),
    /// `phasma-shell sleep` : montrer la veille tout de suite.
    ShowSleep,
    /// Clic ou touche sur la veille.
    WakeUp,
    /// La souris bouge sur la veille.
    SleepPointer(Option<SurfaceId>, Point),
    /// Contours de la veille prêts (ou illisibles).
    ContoursLoaded(Box<Option<sleep::ContourCache>>),
    /// Une image d'animation (LNX-79).
    MotionFrame,
}

impl HomeApp {
    fn send(&self, msg: &PointerMessage) {
        if let Some((sock, path)) = &self.socket {
            // Fond absent ou occupé : on perd le message, sans gêner l'accueil.
            let _ = sock.send_to(msg.encode().as_bytes(), path);
        }
    }

    /// Dit au fond quelle page chaque écran montre (LNX-77), quand elle change : il fait glisser
    /// ses couches. Avec MB5 (ou « réduire les animations »), le fond reste centré.
    fn sync_view(&mut self) {
        let left_count = self.left_pages().len();
        let pages = if self.replacing_state().is_some() {
            1
        } else {
            self.home.shown_pages()
        };
        let spaces = self.look.parallax == Parallax::Spaces;
        let still = self.look.motion == phasma_core::style::Motion::Sober;
        let mut out = Vec::new();
        for s in self.surfaces.values_mut() {
            let view = if still {
                (0.0, 0.0)
            } else {
                let shown = self.home.shown_of(s.page);
                model::view_fraction(s.left, shown, left_count, pages, spaces)
            };
            if s.view_sent != Some(view) {
                s.view_sent = Some(view);
                out.push(PointerMessage::View {
                    output: s.name.clone(),
                    x: view.0,
                    y: view.1,
                });
            }
        }
        for m in out {
            self.send(&m);
        }
    }

    /// Recalcule le style retenu (choix ou état actif changés).
    fn refresh_look(&mut self) {
        let shown = phasma_core::style::shown_state(&self.engine, &self.states);
        self.look = self.style.look_for(shown);
        // COSMIC suit le style retenu (LNX-71) : écrit hors de l'interface, seulement s'il a
        // changé.
        let wanted = (self.look.clone(), self.style.cosmic);
        // Écriture précédente en échec : on redemande.
        if self.cosmic_writer.take_failed() {
            self.synced = None;
        }
        if self.synced.as_ref() != Some(&wanted) {
            self.cosmic_writer.send(wanted.clone());
            self.synced = Some(wanted);
        }
    }

    fn installed(&self) -> HashSet<&str> {
        self.tiles.keys().map(String::as_str).collect()
    }

    fn state(&self, id: &str) -> Option<&ScreenStateDef> {
        self.states.iter().find(|d| d.id == id)
    }

    /// État actif qui remplace les pages d'accueil (mode `FULL_REPLACE`).
    fn replacing_state(&self) -> Option<&ScreenStateDef> {
        let a = self.engine.active.as_ref()?;
        self.state(&a.state_id)
            .filter(|d| d.display_mode == DisplayMode::FullReplace)
    }

    /// Pages de gauche, de la plus proche de l'accueil à la plus lointaine.
    fn left_pages(&self) -> Vec<LeftPage> {
        let mut out = Vec::new();
        if let Some(a) = &self.engine.active
            && self
                .state(&a.state_id)
                .is_some_and(|d| d.display_mode == DisplayMode::OverlayLeft)
        {
            out.push(LeftPage::Active(a.state_id.clone()));
        }
        out.extend(
            self.engine
                .suspended
                .iter()
                .rev()
                .filter(|e| self.state(&e.state_id).is_some())
                .map(|e| LeftPage::Suspended(e.state_id.clone())),
        );
        out
    }

    fn clamp_left(&mut self) {
        let max = self.left_pages().len();
        for s in self.surfaces.values_mut() {
            s.left = s.left.min(max);
        }
    }

    /// Évalue les déclencheurs et applique les décisions (comme l'évaluateur d'Android).
    fn evaluate(&mut self) {
        use chrono::{Datelike, Timelike};
        let mono = (self.start.elapsed().as_millis()).min(i64::MAX as u128) as i64;
        self.last_eval = Some(self.start.elapsed().as_secs_f64());
        let local = chrono::Local::now();
        let day = states::Weekday::from_index(local.weekday().num_days_from_monday());
        let minute = (local.hour() * 60 + local.minute()) as u16;
        let mut values: states::WidgetValues = HashMap::new();
        for (id, st) in &self.widget_states {
            if let Some(r) = &st.values {
                values.insert(id.clone(), r.fields.clone());
            }
        }
        let ids: std::collections::BTreeSet<String> =
            self.states.iter().map(|d| d.id.clone()).collect();
        self.debouncer.retain(&ids);
        let mut signals = HashMap::new();
        let rules: Vec<states::StateRule> = self.states.iter().map(ScreenStateDef::rule).collect();
        for r in &rules {
            let raw = states::signal(&r.trigger, &values, day, minute);
            if let Some(sig) = self.debouncer.update(&r.id, &r.trigger, raw, mono) {
                signals.insert(r.id.clone(), sig);
            }
        }
        let commands = states::decide(
            &rules,
            &signals,
            &self.engine,
            mono,
            TriggerDebouncer::SUSPENDED_END_GRACE_MS,
        );
        if commands.is_empty() {
            return;
        }
        let (next, _) = states::apply_all(&self.engine, &commands, epoch_ms());
        if next != self.engine {
            // Comme pour les actions de l'utilisateur : la mémoire ne change que si le fichier
            // est écrit (sinon `phasma-shell states` verrait un autre état).
            match (self.save_engine)(&next) {
                Ok(()) => {
                    self.error = None;
                    self.engine = next;
                    self.clamp_left();
                    self.refresh_look();
                }
                Err(e) => self.error = Some(format!("Screen State non enregistré : {e}")),
            }
        }
    }

    /// Commande de l'utilisateur (boutons des pages d'état).
    fn user_command(&mut self, cmd: &EngineCommand) {
        match states::reduce(&self.engine, cmd, epoch_ms()) {
            Transition::Applied(next) => match (self.save_engine)(&next) {
                Ok(()) => {
                    self.engine = next;
                    self.error = None;
                    self.refresh_look();
                }
                Err(e) => self.error = Some(format!("Screen State non enregistré : {e}")),
            },
            Transition::Unchanged => {}
            Transition::Rejected(r) => self.error = Some(format!("Refusé : {r:?}")),
        }
    }

    /// Page d'un Screen State : nom, déclencheur, boutons, apps et widgets de l'état.
    fn state_page(
        &self,
        id: SurfaceId,
        d: &ScreenStateDef,
        page: &LeftPage,
    ) -> Element<'_, Message> {
        let mut buttons: Vec<Element<'_, Message>> = Vec::new();
        let mut subtitle = states::describe(&d.trigger());
        match page {
            LeftPage::Active(_) => {
                buttons.push(
                    button::standard("Mettre en pause")
                        .on_press(Message::StateCmd(id, EngineCommand::SuspendActive))
                        .into(),
                );
                buttons.push(
                    button::destructive("Désactiver")
                        .on_press(Message::StateCmd(
                            id,
                            EngineCommand::Deactivate(DeactivationReason::Manual),
                        ))
                        .into(),
                );
            }
            LeftPage::Suspended(sid) => {
                let still = self
                    .engine
                    .suspended
                    .iter()
                    .any(|e| &e.state_id == sid && e.event_still_active)
                    && d.trigger().is_automatic();
                subtitle = format!(
                    "En pause{} · {subtitle}",
                    if still {
                        " · l'évènement continue"
                    } else {
                        ""
                    }
                );
                buttons.push(
                    button::suggested("Reprendre")
                        .on_press(Message::StateCmd(
                            id,
                            EngineCommand::Resume {
                                state_id: sid.clone(),
                                ends_with_event: d.trigger().is_automatic(),
                            },
                        ))
                        .into(),
                );
                buttons.push(
                    button::destructive("Retirer")
                        .on_press(Message::StateCmd(
                            id,
                            EngineCommand::DismissSuspended(sid.clone()),
                        ))
                        .into(),
                );
            }
        }
        let header = widget::row::with_children(
            std::iter::once(
                widget::column::with_children(vec![
                    text(d.name.clone())
                        .size(32)
                        .font(look::display_font(self.vlook().typeface, true))
                        .into(),
                    text(subtitle).size(13).into(),
                ])
                .width(Length::Fill)
                .into(),
            )
            .chain(buttons)
            .collect::<Vec<_>>(),
        )
        .spacing(12)
        .align_y(Alignment::Center);
        let installed = self.installed();
        let tiles: Vec<Element<'_, Message>> = d
            .apps
            .iter()
            .filter(|a| installed.contains(a.as_str()))
            .map(|a| self.tile(a, Some(Message::Launch(a.clone())), None))
            .collect();
        let cards: Vec<Element<'_, Message>> =
            d.widgets.iter().filter_map(|w| self.card(w)).collect();
        let width = self.surfaces.get(&id).map_or(800.0, |s| s.size.width);
        let mut row = widget::row::with_capacity(2).spacing(SPACING).push(
            container(self.grid(
                tiles,
                width
                    - if cards.is_empty() {
                        0.0
                    } else {
                        WIDGET_WIDTH + SPACING
                    },
            ))
            .width(Length::Fill),
        );
        if !cards.is_empty() {
            row = row.push(widget::column::with_children(cards).spacing(SPACING));
        }
        let style = look::panel_style(self.vlook(), 0.45);
        container(widget::column::with_children(vec![header.into(), row.into()]).spacing(SPACING))
            .padding(16)
            .class(cosmic::theme::Container::custom(move |_| style))
            .into()
    }

    fn page_of(&self, id: SurfaceId) -> Option<usize> {
        self.surfaces.get(&id).map(|s| s.page)
    }

    /// Modifie les pages puis les enregistre. Refus ou échec de l'enregistrement : rien ne
    /// change (l'écran reste identique au fichier) et la raison s'affiche. Renvoie la réussite.
    fn change(
        &mut self,
        f: impl FnOnce(&mut Home) -> Result<(), phasma_core::pages::PageError>,
    ) -> bool {
        let mut next = self.home.clone();
        let result = f(&mut next)
            .map_err(|e| e.to_string())
            .and_then(|()| (self.save)(&next));
        match result {
            Ok(()) => {
                self.home = next;
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(format!("Modification non enregistrée : {e}"));
                false
            }
        }
    }

    /// Lance l'appel des widgets posés sur une page et arrivés à échéance (hors de l'interface).
    fn refresh_widgets(&mut self) -> cosmic::app::Task<Message> {
        let now = self.start.elapsed().as_secs_f64();
        let mut tasks = Vec::new();
        let mut wanted: Vec<String> = self
            .home
            .all_widgets()
            .into_iter()
            .map(String::from)
            .collect();
        for d in &self.states {
            wanted.extend(d.widgets.iter().cloned());
            wanted.extend(d.trigger_widget());
        }
        // Tableau de bord ouvert : tous les widgets installés.
        if self.dashboard.is_some() {
            wanted.extend(self.widgets.keys().cloned());
        }
        wanted.sort();
        wanted.dedup();
        for id in &wanted {
            let id = id.as_str();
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
        let mut col = widget::column::with_capacity(6).spacing(4).push(
            text(card.label.clone())
                .size(15)
                .font(look::display_font(self.vlook().typeface, true)),
        );
        match st.and_then(|s| s.values.as_ref()) {
            Some(reading) => {
                for (label, value) in &reading.display {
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
        let style = look::card_style(self.vlook(), false);
        Some(
            container(col)
                .padding(12)
                .width(Length::Fixed(WIDGET_WIDTH))
                .class(cosmic::theme::Container::custom(move |_| style))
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
        button::custom(self.tile_body(id, edit))
            .class(cosmic::theme::Button::Icon)
            .padding(6)
            .on_press_maybe(on_press)
            .into()
    }

    /// Icône et nom d'une app ; en mode « Modifier », ses boutons dessous.
    fn tile_body(&self, id: &str, edit: Option<SurfaceId>) -> Element<'_, Message> {
        let t = &self.tiles[id];
        let picture = match t.icon.as_deref() {
            Some(p) if p.starts_with('/') => icon(icon::from_path(PathBuf::from(p))).size(ICON),
            Some(name) => icon::from_name(name).size(ICON).icon(),
            None => icon::from_name("application-x-executable")
                .size(ICON)
                .icon(),
        }
        .opacity(self.vlook().opacity);
        let label = container(
            text(t.name.clone())
                .size(13)
                .width(Length::Fill)
                .align_x(Alignment::Center),
        )
        .padding([2, 6])
        .class({
            let style = look::label_style(self.vlook());
            cosmic::theme::Container::custom(move |_| style)
        });
        let mut parts: Vec<Element<'_, Message>> = vec![picture.into(), label.into()];
        if let Some(sid) = edit {
            let small = |mark: &'static str, msg: Message| -> Element<'_, Message> {
                button::custom(text(mark).size(14))
                    .class(cosmic::theme::Button::Standard)
                    .padding([2, 8])
                    .on_press(msg)
                    .into()
            };
            // Déplacer vers la page voisine : seulement avec plusieurs pages.
            let row = if self.home.paged {
                vec![
                    small("‹", Message::MoveApp(sid, id.to_string(), false)),
                    small("✕", Message::RemoveApp(sid, id.to_string())),
                    small("›", Message::MoveApp(sid, id.to_string(), true)),
                ]
            } else {
                vec![small("✕", Message::RemoveApp(sid, id.to_string()))]
            };
            parts.push(widget::row::with_children(row).spacing(4).into());
        }
        widget::column::with_children(parts)
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::Fixed(TILE))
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
                        view_sent: None,
                        mode: Mode::Normal,
                        left: 0,
                    },
                );
                cosmic::task::message(cosmic::Action::Surface(
                    cosmic::surface::action::app_layer_shell(
                        |_| Default::default(),
                        move |_: &mut HomeApp| SctkLayerSurfaceSettings {
                            id,
                            layer: Layer::Bottom,
                            // Le clavier quand on clique l'accueil, comme un bureau : Suppr,
                            // Entrée et Échap sur l'app sélectionnée (LNX-92).
                            keyboard_interactivity: KeyboardInteractivity::OnDemand,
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
        let mut app = Self {
            core,
            states: flags.states,
            engine: flags.engine,
            save_engine: flags.save_engine,
            reload_engine: flags.reload_engine,
            reload_states: flags.reload_states,
            look: flags.style.look(),
            style: flags.style,
            reload_style: flags.reload_style,
            cosmic_writer: {
                let sync = flags.sync_cosmic;
                crate::writer::LatestWriter::new(move |(look, on): &(Look, bool)| sync(look, *on))
            },
            synced: None,
            debouncer: TriggerDebouncer::new(TriggerDebouncer::DEBOUNCE_MS),
            last_eval: None,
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
            announce: None,
            launcher: None,
            launcher_socket: flags.launcher_socket,
            open: flags.open,
            recent: flags.recent,
            extras: HashMap::new(),
            edges: HashMap::new(),
            drag: None,
            cursor: None,
            selection: None,
            selection_page: None,
            menu: None,
            press: None,
            app_drag: None,
            dashboard: None,
            sleep: None,
            contour_cache: None,
            contour_loading: false,
            sizes: HashMap::new(),
            appear: HashMap::new(),
            faded: HashMap::new(),
            motion_scale: motion::time_scale(),
            viewing: std::cell::Cell::new(None),
            start: Instant::now(),
            error: None,
        };
        app.refresh_look();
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
                let (x, y) = match delta {
                    mouse::ScrollDelta::Lines { x, y } => (-x, -y),
                    mouse::ScrollDelta::Pixels { x, y } => (-x / 40.0, -y / 40.0),
                };
                Some(Message::Wheel(id, x, y))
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
        let mut subs = vec![events, tick];
        if let Some(path) = &self.launcher_socket {
            subs.push(Subscription::run_with(path.clone(), launcher::requests));
        }
        if self.launcher.is_some() {
            // Échap ferme toujours ; les autres touches, si le champ de recherche ne les a pas
            // prises (Entrée y valide déjà).
            subs.push(event::listen_with(|event, status, window| match event {
                cosmic::iced::Event::Keyboard(cosmic::iced::keyboard::Event::KeyPressed {
                    key,
                    ..
                }) => launcher::key_of(&key)
                    .filter(|k| *k == launcher::Key::Escape || status == event::Status::Ignored)
                    .map(|k| Message::LauncherKey(window, k)),
                _ => None,
            }));
        }
        // Pas quand une autre surface PHASMA a le clavier : la touche qui réveille la veille ou
        // ferme le tableau de bord ne doit ni retirer ni lancer l'app sélectionnée (revue #64).
        if (self.selection.is_some() || self.menu.is_some())
            && self.launcher.is_none()
            && self.sleep.is_none()
            && self.dashboard.is_none()
        {
            subs.push(event::listen_with(|event, status, _| match event {
                cosmic::iced::Event::Keyboard(cosmic::iced::keyboard::Event::KeyPressed {
                    key,
                    ..
                }) if status == event::Status::Ignored => {
                    edit::edit_key(&key).map(Message::EditKey)
                }
                _ => None,
            }));
        }
        // Toujours à l'écoute : un clic arrive avec son relâchement dans la même image, avant
        // qu'un abonnement ouvert par l'appui ne soit en place.
        {
            subs.push(event::listen_with(|event, _, _| match event {
                cosmic::iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::AppDrop)
                }
                _ => None,
            }));
        }
        if self.app_drag.is_some() {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(100)).map(|_| Message::AppDragTick),
            );
        }
        if self.drag.is_some() {
            subs.push(event::listen_with(|event, _, _| match event {
                cosmic::iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::DragEnd)
                }
                _ => None,
            }));
        }
        if let Some(minutes) = self.look.sleep_after
            && !sleep::live_session()
        {
            subs.push(Subscription::run_with(minutes, sleep::idle_events));
        }
        if self.sleep.is_some() {
            subs.push(event::listen_with(|event, _, _| match event {
                cosmic::iced::Event::Keyboard(cosmic::iced::keyboard::Event::KeyPressed {
                    ..
                }) => Some(Message::WakeUp),
                _ => None,
            }));
        }
        if self.animating() {
            subs.push(cosmic::iced::time::every(motion::FRAME).map(|_| Message::MotionFrame));
        }
        if self.dashboard.is_some() {
            subs.push(event::listen_with(|event, _, _| match event {
                cosmic::iced::Event::Keyboard(cosmic::iced::keyboard::Event::KeyPressed {
                    key,
                    ..
                }) if widgets::dashboard_key(&key) => Some(Message::ToggleDashboard),
                _ => None,
            }));
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> cosmic::app::Task<Message> {
        let before = self.engine.active.clone();
        if matches!(message, Message::Tick) {
            // Le fond a pu redémarrer : on lui redit où on en est.
            for s in self.surfaces.values_mut() {
                s.view_sent = None;
            }
        }
        let task = self.handle(message);
        self.drop_stale_edit();
        self.sync_view();
        cosmic::app::Task::batch([
            task,
            self.announce_change(before.as_ref()),
            self.sync_widget_surfaces(),
            self.sync_edges(),
        ])
    }

    fn view(&self) -> Element<'_, Message> {
        // Pas de fenêtre principale : tout passe par `view_window`.
        widget::Space::new().into()
    }

    fn view_window(&self, id: SurfaceId) -> Element<'_, Message> {
        // Les vues lisent le style par `vlook` : fondu si cette surface est animée.
        self.viewing.set(Some(id));
        let view = self.surface_view(id);
        self.viewing.set(None);
        self.shift(id, view)
    }
}

impl HomeApp {
    fn surface_view(&self, id: SurfaceId) -> Element<'_, Message> {
        if let Some(a) = self.announce.as_ref().filter(|a| a.surface == id) {
            return self.announce_view(a);
        }
        if let Some(l) = self.launcher.as_ref().filter(|l| l.surface == id) {
            return self.launcher_view(l);
        }
        if self.dashboard == Some(id) {
            return self.dashboard_view(id);
        }
        if self.is_sleep_surface(id) {
            return self.sleep_view();
        }
        if let Some((kind, main)) = self.extras.get(&id) {
            return self.extra_view(*kind, *main);
        }
        if self.edges.contains_key(&id) {
            return self.edges_view();
        }
        let Some(s) = self.surfaces.get(&id) else {
            return widget::Space::new().into();
        };
        let left_pages = self.left_pages();
        // Page d'état montrée à la place des apps : page de gauche, ou état qui remplace l'accueil.
        let state_shown: Option<(&ScreenStateDef, LeftPage)> = if s.left > 0 {
            left_pages.get(s.left - 1).and_then(|p| {
                let (LeftPage::Active(sid) | LeftPage::Suspended(sid)) = p;
                self.state(sid).map(|d| (d, p.clone()))
            })
        } else {
            self.replacing_state()
                .map(|d| (d, LeftPage::Active(d.id.clone())))
        };
        let edit = s.mode == Mode::Edit && state_shown.is_none();
        let installed = self.installed();
        let apps = self.home.visible_apps(s.page, &installed);
        // Cartes à côté des apps : seulement sur la grille (WD3) ; WD1 et WD2 ont leur surface.
        let cards: Vec<Element<'_, Message>> = if self.look.widgets == WidgetPlacement::Grid {
            self.home
                .pages
                .get(s.page)
                .map(|p| p.widgets.iter().filter_map(|w| self.card(w)).collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        // La colonne WD2 couvre le bord droit de l'accueil.
        let column = if self.look.widgets == WidgetPlacement::Column {
            widgets::COLUMN_WIDTH
        } else {
            0.0
        };
        let widgets_width = column
            + if cards.is_empty() {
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
                    self.home_tile(id, a)
                }
            })
            .collect();
        let grid = self.grid(tiles, s.size.width - widgets_width);
        // Les apps s'ajoutent depuis le lanceur (clic droit, LNX-91) ; « Modifier » agit sur les
        // pages d'accueil : caché sur une page d'état.
        let mut bar: Vec<Element<'_, Message>> = Vec::new();
        let mut marks: Vec<Element<'_, Message>> = (1..=left_pages.len())
            .rev()
            .map(|k| {
                let mark = if s.left == k { "◆" } else { "◇" };
                button::custom(text(mark).size(18))
                    .class(cosmic::theme::Button::Icon)
                    .padding([4, 8])
                    .on_press(Message::GoLeft(id, k))
                    .into()
            })
            .collect();
        let replaced = self.replacing_state().is_some();
        let home_pages = if replaced { 1 } else { self.home.shown_pages() };
        let shown = self.home.shown_of(s.page);
        marks.extend((0..home_pages).map(|i| {
            let mark = if s.left == 0 && (replaced || i == shown) {
                "●"
            } else {
                "○"
            };
            button::custom(text(mark).size(18))
                .class(cosmic::theme::Button::Icon)
                .padding([4, 8])
                .on_press(Message::GoTo(id, self.home.page_at(i)))
                .into()
        }));
        // Une seule page en tout (pages coupées, aucun état) : pas de point.
        if marks.len() > 1 {
            bar.push(widget::row::with_children(marks).spacing(4).into());
        }
        if edit && self.home.paged {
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
        }
        if edit {
            bar.push(
                button::suggested("Terminé")
                    .on_press(Message::SetMode(id, Mode::Normal))
                    .into(),
            );
        }
        let bar = widget::row::with_children(bar)
            .spacing(12)
            .align_y(Alignment::Center);
        let top: Element<'_, Message> = match &state_shown {
            Some((d, page)) => self.state_page(id, d, page),
            None => {
                let mut top = widget::row::with_capacity(2)
                    .push(container(grid).width(Length::Fill))
                    .spacing(SPACING);
                if !cards.is_empty() {
                    top = top.push(widget::column::with_children(cards).spacing(SPACING));
                }
                top.into()
            }
        };
        let mut body = widget::column::with_capacity(3)
            .push(
                container(top)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding([TOP, SPACING + column, SPACING, SPACING]),
            )
            .push(
                container(bar)
                    .center_x(Length::Fill)
                    .padding([0.0, column, 96.0, 0.0]),
            );
        if let Some(e) = &self.error {
            body = body.push(container(text(e.clone())).center_x(Length::Fill).padding(8));
        }
        let page: Element<'_, Message> = container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        // Clic droit et clic sur le fond : sur les pages d'accueil seulement (LNX-92).
        let page = if state_shown.is_none() {
            self.desk(id, (s.size.width, s.size.height), page)
        } else {
            page
        };
        match self.free_handles(id, s) {
            Some(handles) => cosmic::iced::widget::stack([page, handles]).into(),
            None => page,
        }
    }
}

impl HomeApp {
    /// Après chaque message : annonce l'état qui vient de démarrer (SS2), ferme l'annonce
    /// expirée ou devenue fausse (état fini ou annulé).
    fn announce_change(
        &mut self,
        before: Option<&states::ActiveState>,
    ) -> cosmic::app::Task<Message> {
        let now = self.start.elapsed().as_secs_f64();
        let mut tasks = Vec::new();
        if let Some(a) = &self.announce {
            let still = self
                .engine
                .active
                .as_ref()
                .is_some_and(|x| x.state_id == a.state);
            if !still || now - a.since >= model::ANNOUNCE_SECS {
                tasks.push(self.close_announce());
            }
        }
        let wanted = self.look.signals.contains(&StateSignal::Announce);
        if let Some(state) = model::announced(before, self.engine.active.as_ref())
            .filter(|id| wanted && self.state(id).is_some())
        {
            // Une autre annonce part tout de suite, sans animation.
            if let Some(old) = self.announce.take() {
                self.appear.remove(&old.surface);
                tasks.push(destroy_layer_surface(old.surface));
            }
            let surface = SurfaceId::unique();
            self.appear(surface, self.look.motion, ANNOUNCE_HEIGHT as f32);
            self.announce = Some(Announce {
                surface,
                state,
                since: now,
            });
            tasks.push(cosmic::task::message(cosmic::Action::Surface(
                cosmic::surface::action::app_layer_shell(
                    |_| Default::default(),
                    move |_: &mut HomeApp| SctkLayerSurfaceSettings {
                        id: surface,
                        layer: Layer::Overlay,
                        keyboard_interactivity: KeyboardInteractivity::None,
                        input_zone: None,
                        anchor: Anchor::TOP,
                        output: IcedOutput::Active,
                        namespace: "phasma-annonce".into(),
                        size: Some((Some(ANNOUNCE_WIDTH), Some(ANNOUNCE_HEIGHT))),
                        margin: IcedMargin {
                            top: 56,
                            ..IcedMargin::default()
                        },
                        exclusive_zone: 0,
                        size_limits: Limits::NONE.min_width(1.0).min_height(1.0),
                    },
                    None,
                ),
            )));
        }
        cosmic::app::Task::batch(tasks)
    }

    /// Ferme l'annonce en l'animant ; elle s'en va à la fin de l'animation.
    fn close_announce(&mut self) -> cosmic::app::Task<Message> {
        if let Some(id) = self.announce.as_ref().map(|a| a.surface) {
            self.leave(id, self.look.motion);
        }
        cosmic::app::Task::none()
    }

    /// « <état> démarre », la raison, Annuler (désactive l'état s'il est toujours actif) et OK.
    fn announce_view(&self, a: &Announce) -> Element<'_, Message> {
        let Some(d) = self.state(&a.state) else {
            return widget::Space::new().into();
        };
        let look = self.vlook();
        let color = look.state_color.unwrap_or(look.accent);
        let dot = dot(color, 12.0);
        let words = widget::column::with_capacity(2)
            .push(
                text(format!("{} démarre", d.name))
                    .size(18)
                    .font(look::display_font(look.typeface, true)),
            )
            .push(text(states::describe(&d.trigger())).size(12))
            .width(Length::Fill);
        let cancel = EngineCommand::IfActive(
            Some(d.id.clone()),
            Box::new(EngineCommand::Deactivate(DeactivationReason::Manual)),
        );
        let row = widget::row::with_capacity(4)
            .push(dot)
            .push(words)
            .push(button::standard("Annuler").on_press(Message::StateCmd(a.surface, cancel)))
            .push(button::suggested("OK").on_press(Message::CloseAnnounce))
            .spacing(12)
            .align_y(Alignment::Center);
        let panel = look::panel_style(look, 0.94);
        let panel = container(row)
            .padding([14, 18])
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(cosmic::iced::alignment::Vertical::Center)
            .class(cosmic::theme::Container::custom(move |_| panel))
            .into();
        self.squares_over(a.surface, panel)
    }

    fn handle(&mut self, message: Message) -> cosmic::app::Task<Message> {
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
            Message::RemoveApp(id, app) => {
                if let Some(page) = self.page_of(id) {
                    self.change(|h| h.remove_app(page, &app));
                }
            }
            Message::MoveApp(id, app, forward) => {
                if let Some(page) = self.page_of(id) {
                    let to = self.home.neighbour(page, forward);
                    if to != page {
                        self.change(|h| h.move_app(page, &app, to, None));
                    }
                }
            }
            Message::AddPage(id) => {
                if let Some(page) = self.page_of(id)
                    && self.change(|h| h.add_page(Some(page)).map(|_| ()))
                {
                    let new = page + 1;
                    for (sid, s) in &mut self.surfaces {
                        s.page = if *sid == id {
                            new
                        } else {
                            model::page_after_insert(s.page, new)
                        };
                    }
                }
            }
            Message::RemovePage(id) => {
                if let Some(page) = self.page_of(id)
                    && self.change(|h| h.remove_page(page))
                {
                    let remaining = self.home.pages.len();
                    for s in self.surfaces.values_mut() {
                        s.page = model::page_after_remove(s.page, page, remaining);
                    }
                }
            }
            Message::GoTo(id, page) => {
                if let Some(s) = self.surfaces.get_mut(&id)
                    && page < self.home.pages.len()
                    && (self.home.paged || page == self.home.home)
                {
                    s.page = page;
                    s.left = 0;
                    self.error = None;
                }
            }
            Message::Wheel(id, x, y) => {
                let now = self.start.elapsed().as_secs_f64();
                let left_count = self.left_pages().len();
                let pages = if self.replacing_state().is_some() {
                    1
                } else {
                    self.home.shown_pages()
                };
                let spaces = self.look.parallax == Parallax::Spaces;
                let (axis, lines) = if y.abs() >= x.abs() {
                    (model::Axis::Vertical, y)
                } else {
                    (model::Axis::Horizontal, x)
                };
                if let Some(s) = self.surfaces.get_mut(&id)
                    && let Some(forward) = s.pager.scroll(lines, now)
                {
                    let shown = self.home.shown_of(s.page);
                    let (left, shown) = if spaces {
                        model::spaces_position(s.left, shown, axis, forward, left_count, pages)
                    } else {
                        // PX1 : une seule file, de la plus lointaine page d'état à la dernière
                        // page de l'accueil ; les deux sens de la molette la parcourent.
                        model::scroll_position(s.left, shown, forward, left_count, pages)
                    };
                    s.left = left;
                    s.page = self.home.page_at(shown);
                    self.error = None;
                }
            }
            Message::Cursor(id, p) => {
                self.cursor = Some((id, p));
                self.drag_move(id, p);
                self.app_drag_move(id, p);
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
                self.surface_opened(id);
                if let Some(s) = self.surfaces.get_mut(&id) {
                    s.size = size;
                } else {
                    self.sizes.insert(id, size);
                }
                // Le lanceur vient de s'ouvrir : le clavier va à sa recherche.
                if self.launcher.as_ref().is_some_and(|l| l.surface == id) {
                    return launcher::focus();
                }
            }
            Message::Tick => {
                if let Some(home) = (self.reload)() {
                    self.home = home;
                    let last = self.home.pages.len().saturating_sub(1);
                    for s in self.surfaces.values_mut() {
                        // Pages coupées : la page d'accueil seule.
                        s.page = if self.home.paged {
                            s.page.min(last)
                        } else {
                            self.home.home
                        };
                    }
                }
                if let Some(states) = (self.reload_states)() {
                    self.states = states;
                    self.clamp_left();
                }
                if let Some(engine) = (self.reload_engine)() {
                    self.engine = engine;
                    self.clamp_left();
                }
                if let Some(style) = (self.reload_style)() {
                    self.style = style;
                }
                self.refresh_look();
                let now = self.start.elapsed().as_secs_f64();
                if self
                    .last_eval
                    .is_none_or(|t| (now - t) * 1000.0 >= TriggerDebouncer::TICK_MS as f64)
                {
                    self.evaluate();
                }
                return cosmic::app::Task::batch([self.refresh_widgets(), self.refresh_contours()]);
            }
            Message::StateCmd(id, cmd) => {
                self.user_command(&cmd);
                if let Some(s) = self.surfaces.get_mut(&id) {
                    s.left = 0;
                }
                self.clamp_left();
            }
            Message::GoLeft(id, k) => {
                let max = self.left_pages().len();
                if let Some(s) = self.surfaces.get_mut(&id) {
                    s.left = k.min(max);
                }
            }
            Message::CloseAnnounce => return self.close_announce(),
            Message::MotionFrame => return self.motion_frame(),
            Message::ToggleLauncher => return self.toggle_launcher(),
            Message::LauncherQuery(q) => self.launcher_query(q),
            Message::LauncherSubmit => return self.launcher_submit(),
            Message::LauncherPick(_) if self.launcher_leaving() => {}
            Message::LauncherPick(p) => return self.pick(p),
            Message::LauncherAddHome(_) if self.launcher_leaving() => {}
            Message::LauncherAddHome(app) => self.add_from_launcher(&app),
            Message::Select(id, app) => {
                // Un clic sur l'app déjà sélectionnée l'ouvre (Timothe, 2026-12-10, Q-11), au
                // relâchement seulement : une app sélectionnée peut encore être glissée. Un clic
                // qui ferme un menu ouvert ne compte pas (revue de Revuo sur #64).
                // Sans position connue sur cet écran, le premier mouvement fixera le point
                // d'appui : un simple clic ne doit pas devenir un glisser (revue de Revuo sur #64).
                let at = self.cursor.filter(|(s, _)| *s == id).map(|(_, p)| p);
                let was_selected = self.menu.take().is_none()
                    && self
                        .selection
                        .as_ref()
                        .is_some_and(|(s, a)| *s == id && *a == app);
                self.press = Some(edit::Press {
                    surface: id,
                    app: app.clone(),
                    at,
                    was_selected,
                });
                self.selection = Some((id, app));
                self.selection_page = self.page_of(id);
            }
            Message::AppHover(app) => {
                if let Some(d) = self.app_drag.as_mut() {
                    d.hover = app;
                }
            }
            Message::AppHoverEnd(app) => {
                if let Some(d) = self.app_drag.as_mut()
                    && d.hover.as_deref() == Some(app.as_str())
                {
                    d.hover = None;
                }
            }
            Message::AppDrop => return self.app_drop(),
            Message::AppDragTick => self.app_drag_tick(),
            Message::Deselect => {
                self.menu = None;
                self.selection = None;
            }
            Message::OpenMenu(id, target) => self.open_menu(id, target),
            Message::MenuPick(item) => return self.menu_pick(item),
            Message::EditKey(key) => return self.edit_key_pressed(key),
            Message::LauncherCategory(c) => self.launcher_category(c),
            Message::LauncherKey(window, k) => {
                if self.launcher.as_ref().is_some_and(|l| l.surface == window) {
                    return self.launcher_key(k);
                }
            }
            Message::Ignore => {}
            Message::ToggleDashboard => return self.toggle_dashboard(),
            Message::Idle(true) | Message::ShowSleep => return self.open_sleep(),
            Message::Idle(false) => return self.close_sleep(false),
            Message::WakeUp => return self.close_sleep(true),
            Message::SleepPointer(surface, at) => return self.sleep_pointer(surface, at),
            Message::ContoursLoaded(cache) => self.contours_loaded(*cache),
            Message::DragStart(id, w) => self.drag_start(id, w),
            Message::DragEnd => self.drag_end(),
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
                // Nouvelles données : les déclencheurs d'API sont réévalués tout de suite.
                self.evaluate();
            }
        }
        cosmic::app::Task::none()
    }
}

/// Instant présent en ms (horloge murale), pour `activatedAt` / `suspendedAt`.
pub(crate) fn epoch_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Point de couleur (annonce, résultats du lanceur).
fn dot<'a>(c: phasma_core::style::Rgba, size: f32) -> Element<'a, Message> {
    container(widget::Space::new())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .class(cosmic::theme::Container::custom(move |_| {
            container::Style {
                background: Some(cosmic::iced::Background::Color(look::color(c))),
                border: Border {
                    radius: (size / 2.0).into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }))
        .into()
}
