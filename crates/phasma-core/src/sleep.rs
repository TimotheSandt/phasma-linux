//! Veille en courbes de niveau (VR2, LNX-78) : après quelques minutes sans activité, l'accueil
//! couvre chaque écran de noir, avec les contours des couches du fond et l'heure en traits fins.
//! Le fond (`phasma-shell wallpaper`) écrit les contours dans `$XDG_RUNTIME_DIR` ; l'accueil les
//! relit à chaque veille. `phasma-shell sleep` montre la veille tout de suite.

use std::path::PathBuf;

/// Masque des contours (PNG en niveaux de gris, noir hors des traits), dans `$XDG_RUNTIME_DIR`.
pub const CONTOUR_FILE: &str = "phasma-veille.png";
/// Message de `phasma-shell sleep` sur la socket du lanceur : montrer la veille.
pub const SHOW: &[u8] = b"veille";
/// Côté le plus long du masque : des traits d'un pixel sur un écran 1080p.
pub const CONTOUR_SIDE: u32 = 1920;
/// Après l'ouverture, la souris et le clavier sont ignorés ce temps-là : l'arrivée du pointeur
/// sur la nouvelle surface ne doit pas la refermer aussitôt.
pub const GRACE_MS: u64 = 1000;
/// Distance (px logiques) dont la souris doit bouger pour refermer la veille : un pointeur qui
/// tremble ou qui « entre » dans la surface ne la referme pas.
pub const WAKE_DISTANCE: f32 = 8.0;

/// La souris, vue d'abord en `first`, est en `now` : assez loin pour refermer la veille ?
pub fn moved_enough(first: (f32, f32), now: (f32, f32)) -> bool {
    let (dx, dy) = (now.0 - first.0, now.1 - first.1);
    dx * dx + dy * dy > WAKE_DISTANCE * WAKE_DISTANCE
}

/// Première place de la souris sur chaque écran de la veille : chaque surface a son propre
/// repère, on ne compare que deux places vues sur le même écran.
#[derive(Debug, Clone)]
pub struct WakeWatch<K> {
    first: Vec<(K, (f32, f32))>,
}

impl<K> Default for WakeWatch<K> {
    fn default() -> Self {
        Self { first: Vec::new() }
    }
}

impl<K: PartialEq> WakeWatch<K> {
    /// La souris est en `at` sur l'écran `screen` : assez loin de sa première place sur cet
    /// écran pour refermer la veille ? La première place vue sur un écran ne réveille jamais.
    pub fn moved(&mut self, screen: K, at: (f32, f32)) -> bool {
        match self.first.iter().find(|(k, _)| *k == screen) {
            Some((_, first)) => moved_enough(*first, at),
            None => {
                self.first.push((screen, at));
                false
            }
        }
    }
}

pub fn contour_path(runtime_dir: Option<&str>) -> Option<PathBuf> {
    runtime_dir
        .filter(|d| d.starts_with('/'))
        .map(|d| PathBuf::from(d).join(CONTOUR_FILE))
}

/// Taille du masque pour une image `width` × `height` : même rapport, côté le plus long à
/// [`CONTOUR_SIDE`], même pour une petite image (les traits restent fins à l'écran).
pub fn contour_size(width: u32, height: u32) -> (u32, u32) {
    let long = width.max(height);
    if long == 0 {
        return (width, height);
    }
    let scale = CONTOUR_SIDE as f64 / long as f64;
    let side = |v: u32| ((v as f64 * scale).round() as u32).max(1);
    (side(width), side(height))
}

/// Délai avant la veille, en millisecondes, pour le compositeur (`ext-idle-notify-v1`).
pub fn idle_timeout_ms(minutes: u16) -> u32 {
    u32::from(minutes) * 60_000
}

/// Session live d'une ISO : la ligne de commande du noyau contient `rd.live.image` (dracut, ISO de
/// Pop!_OS 26.04) ou `boot=casper` (ISO Ubuntu). Pas de veille dans la session live : elle
/// recouvrait l'installateur pendant la copie (G-28).
pub fn live_session(cmdline: &str) -> bool {
    cmdline
        .split_whitespace()
        .any(|w| w == "rd.live.image" || w == "boot=casper")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_session_is_casper_boot() {
        // Ligne de la session live de l'ISO PHASMA (`boot/grub/grub.cfg` de l'ISO, Pop!_OS 26.04).
        assert!(live_session(
            "/casper_pop-os_26.04_amd64_generic_debug_236/vmlinuz.efi \
             root=live:CDLABEL=Pop_OS_26.04_amd64 rd.live.image \
             rd.live.dir=/casper_pop-os_26.04_amd64_generic_debug_236 \
             rd.live.squashimg=filesystem.squashfs rd.live.overlay rd.live.debug=1 \
             hostname=pop-os username=pop-os noprompt quiet splash ---\n"
        ));
        // ISO Ubuntu (casper).
        assert!(live_session(
            "BOOT_IMAGE=/casper/vmlinuz boot=casper quiet splash ---"
        ));
        // Système installé : pas de casper.
        assert!(!live_session(
            "initrd=\\EFI\\Pop_OS-1234\\initrd.img root=UUID=abcd ro quiet loglevel=0 splash"
        ));
        // Un mot qui contient seulement « casper » ne compte pas.
        assert!(!live_session(
            "root=/dev/vda2 note=boot=casperx rd.live.imagex"
        ));
        assert!(!live_session(""));
    }

    #[test]
    fn each_screen_keeps_its_own_first_pointer() {
        // Revue de #48 : avec deux écrans, la souris vue d'abord sur l'un puis sur l'autre était
        // comparée dans deux repères différents.
        let mut w = WakeWatch::default();
        assert!(!w.moved(1, (10.0, 10.0)), "première place sur l'écran 1");
        assert!(
            !w.moved(2, (900.0, 500.0)),
            "première place sur l'écran 2, pas un réveil"
        );
        assert!(!w.moved(1, (12.0, 12.0)), "souris qui tremble");
        assert!(w.moved(2, (950.0, 500.0)), "vrai mouvement sur l'écran 2");
    }

    #[test]
    fn contour_file_in_the_runtime_dir() {
        assert_eq!(
            contour_path(Some("/run/user/1000")),
            Some(PathBuf::from("/run/user/1000/phasma-veille.png"))
        );
        assert_eq!(contour_path(Some("relatif")), None);
        assert_eq!(contour_path(None), None);
    }

    #[test]
    fn contour_size_keeps_the_ratio() {
        assert_eq!(contour_size(3840, 2160), (1920, 1080));
        assert_eq!(contour_size(2000, 4000), (960, 1920));
        assert_eq!(contour_size(320, 200), (1920, 1200), "agrandi aussi");
        assert_eq!(contour_size(0, 0), (0, 0));
    }

    #[test]
    fn a_small_jiggle_does_not_wake() {
        assert!(!moved_enough((100.0, 100.0), (103.0, 104.0)));
        assert!(moved_enough((100.0, 100.0), (106.0, 107.0)));
        assert!(moved_enough((100.0, 100.0), (100.0, 80.0)));
    }

    #[test]
    fn minutes_to_milliseconds() {
        assert_eq!(idle_timeout_ms(5), 300_000);
        assert_eq!(idle_timeout_ms(240), 14_400_000);
    }
}
