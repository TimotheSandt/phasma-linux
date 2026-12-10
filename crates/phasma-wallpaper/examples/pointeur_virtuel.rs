//! Outil de test : un pointeur virtuel (protocole `zwlr_virtual_pointer_v1`) qui reste branché et
//! se déplace selon les lignes lues sur l'entrée standard : `x y` en pixels de l'écran
//! (taille donnée en arguments), `clic` (bouton gauche), `double-clic`, `clic-droit`, `appui` puis `lache` (bouton tenu,
//! pour glisser), `molette <crans>` (vers le bas si positif) ou `molette-h <crans>` (vers la
//! droite si positif). Sert à tester le fond sans souris réelle, par exemple sous sway
//! sans écran :
//!
//! ```sh
//! printf '0 0\n' | cargo run -p phasma-wallpaper --example pointeur_virtuel -- 1280 720
//! ```

use std::io::BufRead;
use std::time::{SystemTime, UNIX_EPOCH};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_pointer, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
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

macro_rules! ignore_events {
    ($($t:ty),*) => {$(
        impl Dispatch<$t, ()> for State {
            fn event(_: &mut Self, _: &$t, _: <$t as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
ignore_events!(
    wl_seat::WlSeat,
    ZwlrVirtualPointerManagerV1,
    ZwlrVirtualPointerV1
);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<u32> = std::env::args()
        .skip(1)
        .map(|a| a.parse())
        .collect::<Result<_, _>>()?;
    let [w, h] = args[..] else {
        return Err("usage : pointeur_virtuel <largeur> <hauteur>".into());
    };
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn)?;
    let qh = queue.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ())?;
    let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 1..=2, ())?;
    let pointer = manager.create_virtual_pointer(Some(&seat), &qh, ());
    queue.roundtrip(&mut State)?;
    let time = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u32)
    };
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        // BTN_LEFT et BTN_RIGHT (linux/input-event-codes.h).
        let click = match line.trim() {
            "clic" => Some((0x110, 1)),
            "double-clic" => Some((0x110, 2)),
            "clic-droit" => Some((0x111, 1)),
            _ => None,
        };
        if let Some((button, times)) = click {
            for _ in 0..times {
                for state in [
                    wl_pointer::ButtonState::Pressed,
                    wl_pointer::ButtonState::Released,
                ] {
                    pointer.button(time(), button, state);
                    pointer.frame();
                    queue.roundtrip(&mut State)?;
                }
            }
            println!("{}", line.trim());
            continue;
        }
        // Bouton gauche tenu puis lâché : glisser (déplacement des widgets libres, LNX-75).
        let held = match line.trim() {
            "appui" => Some(wl_pointer::ButtonState::Pressed),
            "lache" => Some(wl_pointer::ButtonState::Released),
            _ => None,
        };
        if let Some(state) = held {
            pointer.button(time(), 0x110, state);
            pointer.frame();
            queue.roundtrip(&mut State)?;
            println!("{}", line.trim());
            continue;
        }
        let wheel = line
            .trim()
            .strip_prefix("molette ")
            .map(|n| (wl_pointer::Axis::VerticalScroll, n))
            .or_else(|| {
                line.trim()
                    .strip_prefix("molette-h ")
                    .map(|n| (wl_pointer::Axis::HorizontalScroll, n))
            });
        if let Some((axis, n)) = wheel {
            let crans: i32 = n.trim().parse()?;
            pointer.axis_source(wl_pointer::AxisSource::Wheel);
            pointer.axis_discrete(time(), axis, 15.0 * f64::from(crans), crans);
            pointer.frame();
            queue.roundtrip(&mut State)?;
            println!("{}", line.trim());
            continue;
        }
        let mut it = line.split_whitespace().map(str::parse::<u32>);
        let (Some(Ok(x)), Some(Ok(y))) = (it.next(), it.next()) else {
            continue;
        };
        pointer.motion_absolute(time(), x.min(w), y.min(h), w, h);
        pointer.frame();
        queue.roundtrip(&mut State)?;
        println!("pointeur en {x} {y}");
    }
    pointer.destroy();
    queue.roundtrip(&mut State)?;
    Ok(())
}
