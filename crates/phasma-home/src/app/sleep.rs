//! Veille en courbes de niveau (VR2, LNX-78) : après `sleep_after` minutes sans activité
//! (`ext-idle-notify-v1`, qui respecte les apps qui l'empêchent, comme une vidéo), une surface
//! noire par écran, au-dessus des fenêtres, avec les contours des couches du fond (écrits par
//! `phasma-shell wallpaper`) et l'heure en traits fins. La souris ou le clavier la referment.

use chrono::Timelike;
use cosmic::cctk::wayland_client::globals::{GlobalListContents, registry_queue_init};
use cosmic::cctk::wayland_client::protocol::{wl_registry, wl_seat};
use cosmic::cctk::wayland_client::{Connection, Dispatch, QueueHandle};
use cosmic::cctk::wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};
use cosmic::iced::Color;
use cosmic::iced::futures::channel::mpsc::UnboundedSender;

use super::*;

/// Veille montrée : ses surfaces (une par écran), quand elle s'est ouverte, les contours, et
/// où la souris a été vue d'abord.
pub(super) struct SleepScreen {
    surfaces: Vec<SurfaceId>,
    opened: Instant,
    contours: Option<widget::image::Handle>,
    pointer: phasma_core::sleep::WakeWatch<Option<SurfaceId>>,
}

/// Contours déjà teintés : relus seulement si le fichier ou la couleur change.
#[derive(Debug, Clone)]
pub(super) struct ContourCache {
    modified: std::time::SystemTime,
    ink: phasma_core::style::Rgba,
    handle: widget::image::Handle,
}

impl HomeApp {
    pub(super) fn is_sleep_surface(&self, id: SurfaceId) -> bool {
        self.sleep
            .as_ref()
            .is_some_and(|s| s.surfaces.contains(&id))
    }

    /// Montre la veille sur chaque écran (rien si elle est déjà là).
    pub(super) fn open_sleep(&mut self) -> cosmic::app::Task<Message> {
        if self.sleep.is_some() {
            return cosmic::app::Task::none();
        }
        let outputs: Vec<WlOutput> = self.surfaces.values().map(|s| s.output.clone()).collect();
        let mut tasks = Vec::new();
        let mut ids = Vec::new();
        for (i, output) in outputs.into_iter().enumerate() {
            let id = SurfaceId::unique();
            ids.push(id);
            // Une seule surface peut avoir tout le clavier : celle du premier écran.
            let keyboard = if i == 0 {
                KeyboardInteractivity::Exclusive
            } else {
                KeyboardInteractivity::None
            };
            tasks.push(cosmic::task::message(cosmic::Action::Surface(
                cosmic::surface::action::app_layer_shell(
                    |_| Default::default(),
                    move |_: &mut HomeApp| SctkLayerSurfaceSettings {
                        id,
                        layer: Layer::Overlay,
                        keyboard_interactivity: keyboard,
                        input_zone: None,
                        anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                        output: IcedOutput::Output(output.clone()),
                        namespace: "phasma-veille".into(),
                        size: Some((None, None)),
                        margin: IcedMargin::default(),
                        exclusive_zone: -1,
                        size_limits: Limits::NONE.min_width(1.0).min_height(1.0),
                    },
                    None,
                ),
            )));
        }
        if ids.is_empty() {
            return cosmic::app::Task::none();
        }
        // Contours prêts d'avance s'ils sont à jour ; sinon lus en arrière-plan, et posés sur
        // la veille déjà ouverte dès qu'ils arrivent.
        let contours = self.current_contours();
        tasks.push(self.refresh_contours());
        self.sleep = Some(SleepScreen {
            surfaces: ids,
            opened: Instant::now(),
            contours,
            pointer: Default::default(),
        });
        cosmic::app::Task::batch(tasks)
    }

    /// Prépare les contours en arrière-plan (toutes les 2 s) quand le fichier écrit par le fond
    /// ou la couleur de la veille a changé : la veille s'ouvre ensuite sans attendre.
    pub(super) fn refresh_contours(&mut self) -> cosmic::app::Task<Message> {
        if self.contour_loading {
            return cosmic::app::Task::none();
        }
        let Some(path) =
            phasma_core::sleep::contour_path(std::env::var("XDG_RUNTIME_DIR").ok().as_deref())
        else {
            return cosmic::app::Task::none();
        };
        let ink = self.look.sleep_ink();
        let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
            self.contour_cache = None;
            return cosmic::app::Task::none();
        };
        if self
            .contour_cache
            .as_ref()
            .is_some_and(|c| c.modified == modified && c.ink == ink)
        {
            return cosmic::app::Task::none();
        }
        self.contour_loading = true;
        cosmic::task::future(async move {
            let (tx, rx) = cosmic::iced::futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(load_contours(&path, ink).map(|handle| ContourCache {
                    modified,
                    ink,
                    handle,
                }));
            });
            Message::ContoursLoaded(Box::new(rx.await.ok().flatten()))
        })
    }

    /// Contours préparés d'avance, s'ils correspondent encore au fichier et à la couleur ;
    /// aucun si le fichier a disparu.
    fn current_contours(&mut self) -> Option<widget::image::Handle> {
        let path =
            phasma_core::sleep::contour_path(std::env::var("XDG_RUNTIME_DIR").ok().as_deref())?;
        let ink = self.look.sleep_ink();
        let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
            self.contour_cache = None;
            return None;
        };
        self.contour_cache
            .as_ref()
            .filter(|c| c.modified == modified && c.ink == ink)
            .map(|c| c.handle.clone())
    }

    pub(super) fn contours_loaded(&mut self, cache: Option<ContourCache>) {
        self.contour_loading = false;
        if let (Some(s), Some(c)) = (self.sleep.as_mut(), cache.as_ref())
            && s.contours.is_none()
        {
            s.contours = Some(c.handle.clone());
        }
        self.contour_cache = cache;
    }

    /// La souris bouge sur la veille : elle la referme si elle s'est assez éloignée de là où
    /// elle a été vue d'abord.
    pub(super) fn sleep_pointer(
        &mut self,
        surface: Option<SurfaceId>,
        at: Point,
    ) -> cosmic::app::Task<Message> {
        let woke = self
            .sleep
            .as_mut()
            .is_some_and(|s| s.pointer.moved(surface, (at.x, at.y)));
        if woke {
            self.close_sleep(true)
        } else {
            cosmic::app::Task::none()
        }
    }

    /// Referme la veille. `from_input` : souris ou clavier sur la veille, ignorés juste après
    /// l'ouverture.
    pub(super) fn close_sleep(&mut self, from_input: bool) -> cosmic::app::Task<Message> {
        let grace = Duration::from_millis(phasma_core::sleep::GRACE_MS);
        // Sans animation (LNX-79) : la veille dessine une grande image, chaque image d'un fondu
        // coûterait cher.
        match &self.sleep {
            Some(s) if from_input && s.opened.elapsed() < grace => cosmic::app::Task::none(),
            Some(_) => {
                let s = self.sleep.take().expect("veille vérifiée juste avant");
                cosmic::app::Task::batch(s.surfaces.into_iter().map(destroy_layer_surface))
            }
            None => cosmic::app::Task::none(),
        }
    }

    pub(super) fn sleep_view(&self) -> Element<'_, Message> {
        let opacity = self.vlook().opacity;
        let ink = look::color(self.vlook().sleep_ink());
        // L'encre de D4 et D5 est fixe : le fondu passe par son alpha.
        let ink = Color {
            a: ink.a.min(opacity),
            ..ink
        };
        let now = chrono::Local::now();
        let clock = text(format!("{:02}:{:02}", now.hour(), now.minute()))
            .size(128)
            .font(cosmic::font::Font {
                weight: cosmic::iced::font::Weight::ExtraLight,
                ..look::display_font(self.vlook().typeface, false)
            })
            .class(cosmic::theme::Text::Color(ink));
        let date = text(format!(
            "{} · bouger la souris pour revenir",
            launcher::short_date(&now)
        ))
        .size(18)
        .class(cosmic::theme::Text::Color(Color { a: 0.7, ..ink }));
        let middle = container(
            widget::column::with_capacity(2)
                .push(clock)
                .push(date)
                .spacing(12)
                .align_x(Alignment::Center),
        )
        .center(Length::Fill);
        let mut layers = cosmic::iced::widget::Stack::new()
            .width(Length::Fill)
            .height(Length::Fill);
        if let Some(h) = self.sleep.as_ref().and_then(|s| s.contours.clone()) {
            layers = layers.push(
                widget::image(h)
                    .opacity(opacity)
                    .content_fit(cosmic::iced::ContentFit::Cover)
                    .width(Length::Fill)
                    .height(Length::Fill),
            );
        }
        let screen = container(layers.push(middle))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::custom(move |_| {
                container::Style {
                    background: Some(
                        Color {
                            a: opacity,
                            ..Color::BLACK
                        }
                        .into(),
                    ),
                    ..Default::default()
                }
            }));
        // Chaque écran a son repère : la place de la souris est rapportée à sa surface.
        let surface = self.viewing.get();
        widget::mouse_area(screen)
            .on_press(Message::WakeUp)
            .on_move(move |at| Message::SleepPointer(surface, at))
            .into()
    }
}

/// Contours écrits par le fond, teintés de `ink`. Absents (fond pas lancé) : l'heure seule.
fn load_contours(
    path: &std::path::Path,
    ink: phasma_core::style::Rgba,
) -> Option<widget::image::Handle> {
    let mask = image::open(path).ok()?.into_luma8();
    let (w, h) = mask.dimensions();
    let [r, g, b, _] = ink.to_f32();
    let rgba = model::tint_mask(mask.as_raw(), [r, g, b], CONTOUR_STRENGTH);
    Some(widget::image::Handle::from_rgba(w, h, rgba))
}

/// Intensité des traits (maquette : contours à 32 % à 50 % d'opacité, mais en traits plus
/// épais ; à un pixel, il en faut plus pour qu'ils se voient).
const CONTOUR_STRENGTH: f32 = 0.8;

/// Flux « inactif / de retour » du compositeur, pour `minutes` sans activité. `&u16` : imposé
/// par `Subscription::run_with`.
/// Session live de l'ISO (lue une fois dans `/proc/cmdline`) : pas de veille, elle recouvrait
/// l'installateur (G-28).
pub(super) fn live_session() -> bool {
    static LIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LIVE.get_or_init(|| {
        std::fs::read_to_string("/proc/cmdline").is_ok_and(|c| phasma_core::sleep::live_session(&c))
    })
}

pub(super) fn idle_events(
    minutes: &u16,
) -> impl cosmic::iced::futures::Stream<Item = Message> + use<> {
    use cosmic::iced::futures::{SinkExt, StreamExt};
    let ms = phasma_core::sleep::idle_timeout_ms(*minutes);
    cosmic::iced::stream::channel(4, async move |mut out| {
        let (tx, mut rx) = cosmic::iced::futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            if let Err(e) = watch_idle(ms, tx) {
                eprintln!("veille : {e}");
            }
        });
        while let Some(msg) = rx.next().await {
            let _ = out.send(msg).await;
        }
    })
}

/// Fil de la connexion Wayland dédiée à `ext-idle-notify-v1`. Il s'arrête au premier événement
/// qu'il ne peut plus transmettre (délai changé, accueil arrêté).
fn watch_idle(ms: u32, tx: UnboundedSender<Message>) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, mut queue) =
        registry_queue_init::<IdleWatch>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let seat: wl_seat::WlSeat = globals
        .bind(&qh, 1..=1, ())
        .map_err(|_| "aucun siège (clavier, souris) annoncé")?;
    let notifier: ExtIdleNotifierV1 = globals
        .bind(&qh, 1..=1, ())
        .map_err(|_| "le compositeur ne gère pas ext-idle-notify-v1")?;
    let notification = notifier.get_idle_notification(ms, &seat, &qh, ());
    let mut watch = IdleWatch { tx, alive: true };
    while watch.alive {
        queue
            .blocking_dispatch(&mut watch)
            .map_err(|e| e.to_string())?;
    }
    notification.destroy();
    Ok(())
}

struct IdleWatch {
    tx: UnboundedSender<Message>,
    alive: bool,
}

impl Dispatch<ExtIdleNotificationV1, ()> for IdleWatch {
    fn event(
        state: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let msg = match event {
            ext_idle_notification_v1::Event::Idled => Message::Idle(true),
            ext_idle_notification_v1::Event::Resumed => Message::Idle(false),
            _ => return,
        };
        if state.tx.unbounded_send(msg).is_err() {
            state.alive = false;
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for IdleWatch {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for IdleWatch {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtIdleNotifierV1, ()> for IdleWatch {
    fn event(
        _: &mut Self,
        _: &ExtIdleNotifierV1,
        _: <ExtIdleNotifierV1 as cosmic::cctk::wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
