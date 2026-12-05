//! Côté Wayland : une surface layer-shell (couche « background ») par écran, suivi du pointeur,
//! rafraîchissement seulement pendant l'animation (aucun calcul au repos).

use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::time::Instant;

use image::RgbaImage;
use phasma_core::pointer::PointerMessage;
use phasma_depth::parallax::ParallaxConfig;
use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle,
};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, FrameCallbackData};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, Mode, PostAction};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::{delegate_registry, registry_handlers};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_output, wl_pointer, wl_seat, wl_surface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

use crate::WallpaperError;
use crate::motion::Motion;
use crate::render::Gpu;
use crate::transform::{self, SCALE_ONE};

pub fn run(
    layers: Vec<RgbaImage>,
    config: ParallaxConfig,
    pointer_socket: Option<&Path>,
) -> Result<(), WallpaperError> {
    let wl = |e: &dyn std::fmt::Display| WallpaperError::Wayland(e.to_string());
    let conn = Connection::connect_to_env().map_err(|e| wl(&e))?;
    let (globals, queue) = registry_queue_init(&conn).map_err(|e| wl(&e))?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh)
        .map_err(|_| WallpaperError::Missing("wl_compositor"))?;
    let layer_shell = LayerShell::bind(&globals, &qh)
        .map_err(|_| WallpaperError::Missing("zwlr_layer_shell_v1 (fonds d'écran)"))?;
    // Échelle fractionnaire : les deux protocoles sont nécessaires (sinon, échelle entière).
    let fractional = match (
        globals.bind::<WpFractionalScaleManagerV1, _, _>(&qh, 1..=1, ()),
        globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()),
    ) {
        (Ok(m), Ok(v)) => Some((m, v)),
        _ => None,
    };
    let mut state = Wallpaper {
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        compositor,
        layer_shell,
        fractional,
        conn: conn.clone(),
        instance: wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        }),
        gpu: None,
        layers,
        config,
        screens: Vec::new(),
        pointer: None,
        start: Instant::now(),
        error: None,
        exit: false,
        qh: qh.clone(),
    };
    let mut event_loop: EventLoop<Wallpaper> = EventLoop::try_new().map_err(|e| wl(&e))?;
    WaylandSource::new(conn.clone(), queue)
        .insert(event_loop.handle())
        .map_err(|e| wl(&e.error))?;
    // Pointeur transmis par la page d'accueil (sous COSMIC, le fond ne le reçoit pas lui-même).
    let _socket = match pointer_socket.map(PointerSocket::bind).transpose() {
        Ok(Some(socket)) => {
            let fd = socket.socket.try_clone().map_err(|e| wl(&e))?;
            event_loop
                .handle()
                .insert_source(
                    Generic::new(fd, Interest::READ, Mode::Level),
                    |_, sock, state: &mut Wallpaper| {
                        let mut buf = [0u8; 256];
                        while let Ok(n) = sock.recv(&mut buf) {
                            if let Some(msg) = std::str::from_utf8(&buf[..n])
                                .ok()
                                .and_then(PointerMessage::decode)
                            {
                                state.remote_pointer(&msg);
                            }
                        }
                        Ok(PostAction::Continue)
                    },
                )
                .map_err(|e| wl(&e.error))?;
            Some(socket)
        }
        Ok(None) => None,
        // Sans le lien, le fond marche quand même (pointeur direct, comme sous sway).
        Err(e) => {
            eprintln!("attention : lien avec l'accueil impossible : {e}");
            None
        }
    };
    while !state.exit {
        event_loop.dispatch(None, &mut state).map_err(|e| wl(&e))?;
        if let Some(e) = state.error.take() {
            return Err(e);
        }
    }
    Ok(())
}

/// Socket où l'accueil envoie le pointeur ; le fichier est retiré à la fin.
struct PointerSocket {
    socket: UnixDatagram,
    path: PathBuf,
}

impl PointerSocket {
    fn bind(path: &Path) -> std::io::Result<Self> {
        // Un fond précédent arrêté brutalement laisse le fichier : on le remplace.
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let socket = UnixDatagram::bind(path)?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            path: path.to_path_buf(),
        })
    }
}

impl Drop for PointerSocket {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Un écran : sa surface layer-shell et son rendu.
struct Screen {
    output: wl_output::WlOutput,
    layer: LayerSurface,
    surface: Option<wgpu::Surface<'static>>,
    bindings: Option<(wgpu::Buffer, wgpu::BindGroup)>,
    /// Taille logique donnée par le compositeur.
    size: (u32, u32),
    /// Échelle en 120es (`SCALE_ONE` = 100 %).
    scale120: u32,
    /// Échelle fractionnaire : le tampon est dessiné aux pixels réels puis ramené à la taille
    /// logique par le viewport. Absent si le compositeur ne la propose pas.
    fractional: Option<(WpFractionalScaleV1, WpViewport)>,
    motion: Motion,
    configured: bool,
    /// Un rappel de « frame » est déjà demandé : on attend le compositeur pour redessiner.
    frame_pending: bool,
}

struct Wallpaper {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    fractional: Option<(WpFractionalScaleManagerV1, WpViewporter)>,
    conn: Connection,
    instance: wgpu::Instance,
    gpu: Option<Gpu>,
    layers: Vec<RgbaImage>,
    config: ParallaxConfig,
    screens: Vec<Screen>,
    pointer: Option<wl_pointer::WlPointer>,
    start: Instant,
    error: Option<WallpaperError>,
    exit: bool,
    qh: QueueHandle<Self>,
}

/// Surface wgpu pour une surface Wayland.
fn create_wgpu_surface(
    instance: &wgpu::Instance,
    conn: &Connection,
    surface: &wl_surface::WlSurface,
) -> Result<wgpu::Surface<'static>, WallpaperError> {
    let display = NonNull::new(conn.backend().display_ptr().cast())
        .ok_or_else(|| WallpaperError::Wayland("pointeur d'affichage nul".into()))?;
    let window = NonNull::new(surface.id().as_ptr().cast())
        .ok_or_else(|| WallpaperError::Wayland("pointeur de surface nul".into()))?;
    let target = wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: Some(RawDisplayHandle::Wayland(WaylandDisplayHandle::new(
            display,
        ))),
        raw_window_handle: RawWindowHandle::Wayland(WaylandWindowHandle::new(window)),
    };
    // SÉCURITÉ : la connexion et la surface Wayland vivent plus longtemps que la surface wgpu :
    // `Screen` détruit `surface` (wgpu) avant `layer` (Wayland), et `Wallpaper` garde `conn`
    // jusqu'à la fin de `run`.
    #[allow(unsafe_code)]
    let surface = unsafe { instance.create_surface_unsafe(target) };
    surface.map_err(|e| WallpaperError::Gpu(e.to_string()))
}

impl Wallpaper {
    fn add_screen(&mut self, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let surface = self.compositor.create_surface(qh);
        let layer = self.layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Background,
            Some("phasma-wallpaper"),
            Some(&output),
        );
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(0, 0);
        let fractional = self.fractional.as_ref().map(|(manager, viewporter)| {
            let wl = layer.wl_surface();
            (
                manager.get_fractional_scale(wl, qh, wl.clone()),
                viewporter.get_viewport(wl, qh, ()),
            )
        });
        layer.commit();
        self.screens.push(Screen {
            output,
            layer,
            surface: None,
            bindings: None,
            size: (0, 0),
            scale120: SCALE_ONE,
            fractional,
            motion: Motion::new(self.config),
            configured: false,
            frame_pending: false,
        });
    }

    fn screen_of(&mut self, surface: &wl_surface::WlSurface) -> Option<usize> {
        self.screens
            .iter()
            .position(|s| s.layer.wl_surface() == surface)
    }

    /// (Re)configure la surface wgpu d'un écran à sa taille physique.
    fn configure_screen(&mut self, i: usize) {
        let screen = &mut self.screens[i];
        if screen.surface.is_none() {
            match create_wgpu_surface(&self.instance, &self.conn, screen.layer.wl_surface()) {
                Ok(s) => screen.surface = Some(s),
                Err(e) => {
                    self.error = Some(e);
                    return;
                }
            }
        }
        let Some(surface) = screen.surface.as_ref() else {
            return;
        };
        if self.gpu.is_none() {
            match Gpu::new(&self.instance, surface, &self.layers) {
                Ok(g) => self.gpu = Some(g),
                Err(e) => {
                    self.error = Some(e);
                    return;
                }
            }
        }
        let Some(gpu) = self.gpu.as_ref() else { return };
        if screen.bindings.is_none() {
            screen.bindings = Some(gpu.screen_bindings());
        }
        let physical = transform::physical_size(screen.size, screen.scale120);
        let wl = screen.layer.wl_surface();
        match &screen.fractional {
            // Tampon aux pixels réels, affiché à la taille logique.
            Some((_, viewport)) => {
                wl.set_buffer_scale(1);
                viewport.set_destination(screen.size.0 as i32, screen.size.1 as i32);
            }
            None => wl.set_buffer_scale((screen.scale120 / SCALE_ONE).max(1) as i32),
        }
        gpu.configure(surface, physical.0, physical.1);
    }

    fn draw(&mut self, qh: &QueueHandle<Self>, i: usize) {
        let now = self.start.elapsed().as_secs_f64();
        let Some(gpu) = self.gpu.as_ref() else { return };
        let screen = &mut self.screens[i];
        let (Some(surface), Some((buf, bind))) =
            (screen.surface.as_ref(), screen.bindings.as_ref())
        else {
            return;
        };
        let scale = screen.scale120 as f32 / SCALE_ONE as f32;
        let offsets: Vec<(f32, f32)> = screen
            .motion
            .tick(now, gpu.layer_count)
            .into_iter()
            .map(|(x, y)| (x * scale, y * scale))
            .collect();
        let physical = transform::physical_size(screen.size, screen.scale120);
        let margin = self.config.overscan_px() as f32 * scale;
        let params = transform::params(physical, gpu.image_size, margin, &offsets);
        // Le rappel doit être demandé avant `present`, qui valide la surface.
        screen.frame_pending = screen.motion.animating();
        if screen.frame_pending {
            let wl = screen.layer.wl_surface();
            wl.frame(qh, FrameCallbackData(wl.clone()));
        }
        if !gpu.draw(surface, buf, bind, &params) {
            gpu.configure(surface, physical.0, physical.1);
            screen.frame_pending = false;
        }
    }

    /// Nouvelle échelle pour la surface `surface` : reconfigure et redessine.
    fn set_scale(
        &mut self,
        qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        scale120: u32,
    ) {
        if let Some(i) = self.screen_of(surface)
            && self.screens[i].scale120 != scale120
        {
            self.screens[i].scale120 = scale120;
            if self.screens[i].configured {
                self.configure_screen(i);
                self.screens[i].frame_pending = false;
                self.wake(qh, i);
            }
        }
    }

    /// Position du pointeur reçue de l'accueil, pour l'écran qu'il nomme.
    fn remote_pointer(&mut self, msg: &PointerMessage) {
        let name = match msg {
            PointerMessage::At { output, .. }
            | PointerMessage::Left { output }
            | PointerMessage::View { output, .. } => output,
        };
        let Some(i) = self.screens.iter().position(|s| {
            self.outputs
                .info(&s.output)
                .and_then(|info| info.name)
                .is_some_and(|n| &n == name)
        }) else {
            return;
        };
        let size = self.screens[i].size;
        match *msg {
            PointerMessage::At {
                x,
                y,
                width,
                height,
                ..
            } => {
                // Même écran, mais la surface de l'accueil peut avoir une autre taille.
                let sx = x * f64::from(size.0) / width;
                let sy = y * f64::from(size.1) / height;
                self.screens[i].motion.pointer_at(sx, sy, size);
            }
            PointerMessage::Left { .. } => self.screens[i].motion.pointer_left(),
            PointerMessage::View { x, y, .. } => self.screens[i].motion.view_to(x, y),
        }
        let qh = self.qh.clone();
        self.wake(&qh, i);
    }

    /// Redessine un écran si rien n'est déjà prévu (sinon le prochain rappel s'en charge).
    fn wake(&mut self, qh: &QueueHandle<Self>, i: usize) {
        if self.screens[i].configured && !self.screens[i].frame_pending {
            self.draw(qh, i);
        }
    }
}

impl CompositorHandler for Wallpaper {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        factor: i32,
    ) {
        // Avec l'échelle fractionnaire, seule `preferred_scale` fait foi (l'échelle entière
        // est arrondie au-dessus : 2 pour un écran à 150 %).
        let fractional = self
            .screen_of(surface)
            .is_some_and(|i| self.screens[i].fractional.is_some());
        if !fractional {
            self.set_scale(qh, surface, factor.max(1) as u32 * SCALE_ONE);
        }
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _: u32,
    ) {
        if let Some(i) = self.screen_of(surface) {
            self.screens[i].frame_pending = false;
            if self.screens[i].motion.animating() {
                self.draw(qh, i);
            }
        }
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for Wallpaper {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.add_screen(qh, output);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn output_destroyed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        // `Screen` se détruit dans le bon ordre (surface wgpu avant la surface Wayland).
        self.screens.retain(|s| s.output != output);
    }
}

impl LayerShellHandler for Wallpaper {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.screens.retain(|s| &s.layer != layer);
        if self.screens.is_empty() {
            self.exit = true;
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let Some(i) = self.screens.iter().position(|s| &s.layer == layer) else {
            return;
        };
        let (w, h) = configure.new_size;
        self.screens[i].size = (w.max(1), h.max(1));
        self.screens[i].configured = true;
        self.configure_screen(i);
        self.screens[i].frame_pending = false;
        self.draw(qh, i);
    }
}

impl SeatHandler for Wallpaper {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seats.get_pointer(qh, &seat).ok();
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer
            && let Some(p) = self.pointer.take()
        {
            p.release();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for Wallpaper {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            let Some(i) = self.screen_of(&event.surface) else {
                continue;
            };
            let size = self.screens[i].size;
            match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    self.screens[i]
                        .motion
                        .pointer_at(event.position.0, event.position.1, size);
                }
                PointerEventKind::Leave { .. } => self.screens[i].motion.pointer_left(),
                _ => continue,
            }
            self.wake(qh, i);
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // La surface wgpu pointe vers la surface Wayland : elle doit partir en premier.
        self.bindings = None;
        self.surface = None;
        if let Some((scale, viewport)) = self.fractional.take() {
            viewport.destroy();
            scale.destroy();
        }
    }
}

delegate_registry!(Wallpaper);

impl ProvidesRegistryState for Wallpaper {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(Wallpaper);

impl Dispatch<WpFractionalScaleV1, wl_surface::WlSurface> for Wallpaper {
    fn event(
        state: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        surface: &wl_surface::WlSurface,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            state.set_scale(qh, surface, scale);
        }
    }
}

/// Objets sans évènements.
macro_rules! no_events {
    ($($proxy:ty),*) => {$(
        impl Dispatch<$proxy, ()> for Wallpaper {
            fn event(
                _: &mut Self,
                _: &$proxy,
                _: <$proxy as Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )*};
}
no_events!(WpFractionalScaleManagerV1, WpViewporter, WpViewport);
