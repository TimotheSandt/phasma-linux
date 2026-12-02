//! Placement des couches à l'écran : pure, testable sans GPU.
//!
//! L'image est agrandie pour couvrir l'écran **plus** une marge (`overscan`) de chaque côté :
//! même décalée au maximum, une couche ne laisse jamais voir son bord.

use bytemuck::{Pod, Zeroable};

/// Nombre maximal de couches (même borne que `phasma_depth::layers::split_layers`).
pub const MAX_LAYERS: usize = 8;

/// Paramètres envoyés au shader. Pour chaque couche `i`, un pixel écran `p` lit l'image en
/// `uv = p * scale + shift[i].xy`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub struct Params {
    pub scale: [f32; 2],
    pub count: u32,
    pub _pad: u32,
    pub shift: [[f32; 4]; MAX_LAYERS],
}

/// Agrandissement « couvrir » d'une image `image` sur un écran `screen` avec une marge `margin`
/// (pixels physiques) de chaque côté. Renvoie la taille affichée de l'image et son coin haut-gauche.
pub fn cover(screen: (u32, u32), image: (u32, u32), margin: f32) -> ([f32; 2], [f32; 2]) {
    let (sw, sh) = (screen.0 as f32, screen.1 as f32);
    let (iw, ih) = (image.0.max(1) as f32, image.1.max(1) as f32);
    let s = ((sw + 2.0 * margin) / iw).max((sh + 2.0 * margin) / ih);
    let size = [iw * s, ih * s];
    (
        [size[0], size[1]],
        [(sw - size[0]) / 2.0, (sh - size[1]) / 2.0],
    )
}

/// Échelle d'un écran en 120es, comme le protocole `wp_fractional_scale_v1` (120 = 100 %,
/// 180 = 150 %).
pub const SCALE_ONE: u32 = 120;

/// Taille du tampon à dessiner (pixels physiques) pour une surface de taille `logical` à l'échelle
/// `scale120`. Arrondi au plus proche, comme le compositeur, jamais nul.
pub fn physical_size(logical: (u32, u32), scale120: u32) -> (u32, u32) {
    let s = u64::from(scale120.max(1));
    let one = u64::from(SCALE_ONE);
    let px = |l: u32| (((u64::from(l) * s + one / 2) / one).max(1)).min(u64::from(u32::MAX)) as u32;
    (px(logical.0), px(logical.1))
}

/// Paramètres du shader pour un écran, une image et les décalages (pixels physiques) de chaque couche.
pub fn params(
    screen: (u32, u32),
    image: (u32, u32),
    margin: f32,
    offsets: &[(f32, f32)],
) -> Params {
    let (size, origin) = cover(screen, image, margin);
    let mut p = Params {
        scale: [1.0 / size[0], 1.0 / size[1]],
        count: offsets.len().min(MAX_LAYERS) as u32,
        _pad: 0,
        shift: [[0.0; 4]; MAX_LAYERS],
    };
    for (s, o) in p.shift.iter_mut().zip(offsets) {
        s[0] = -(origin[0] + o.0) / size[0];
        s[1] = -(origin[1] + o.1) / size[1];
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uv(p: &Params, i: usize, x: f32, y: f32) -> (f32, f32) {
        (
            x * p.scale[0] + p.shift[i][0],
            y * p.scale[1] + p.shift[i][1],
        )
    }

    #[test]
    fn centered_without_offset() {
        let p = params((1920, 1080), (4000, 3000), 24.0, &[(0.0, 0.0)]);
        let (u, v) = uv(&p, 0, 960.0, 540.0);
        assert!((u - 0.5).abs() < 1e-5 && (v - 0.5).abs() < 1e-5);
        assert_eq!(p.count, 1);
    }

    #[test]
    fn edges_never_visible_at_max_offset() {
        let m = 24.0;
        for image in [(4000, 3000), (800, 2000), (1920, 1080), (10, 10)] {
            for o in [(m, m), (-m, -m), (m, -m), (-m, m)] {
                let p = params((2560, 1440), image, m, &[o]);
                for (x, y) in [(0.0, 0.0), (2560.0, 1440.0), (0.0, 1440.0), (2560.0, 0.0)] {
                    let (u, v) = uv(&p, 0, x, y);
                    assert!(
                        (-1e-5..=1.0 + 1e-5).contains(&u) && (-1e-5..=1.0 + 1e-5).contains(&v),
                        "image {image:?}, décalage {o:?}, coin ({x}, {y}) → ({u}, {v})"
                    );
                }
            }
        }
    }

    #[test]
    fn offset_moves_the_picture() {
        // Décaler une couche vers la droite fait lire l'image plus à gauche au même pixel.
        let p = params((1000, 1000), (1000, 1000), 0.0, &[(0.0, 0.0), (10.0, 0.0)]);
        let (u0, _) = uv(&p, 0, 500.0, 500.0);
        let (u1, _) = uv(&p, 1, 500.0, 500.0);
        assert!((u0 - u1 - 0.01).abs() < 1e-5);
    }

    #[test]
    fn fractional_scale_gives_exact_physical_pixels() {
        // Écran 2880x1800 à 150 % : surface logique 1920x1200, tampon aux pixels réels (pas 2x).
        assert_eq!(physical_size((1920, 1200), 180), (2880, 1800));
        assert_eq!(physical_size((1920, 1080), 2 * SCALE_ONE), (3840, 2160));
        assert_eq!(physical_size((1366, 768), SCALE_ONE), (1366, 768));
        // 125 % d'une largeur impaire : arrondi au plus proche, comme le compositeur.
        assert_eq!(physical_size((1365, 767), 150), (1706, 959));
        assert_eq!(physical_size((0, 0), 180), (1, 1));
    }

    #[test]
    fn layout_matches_the_shader() {
        // Le shader WGSL attend 16 octets d'en-tête puis 8 vec4 : 144 octets.
        assert_eq!(std::mem::size_of::<Params>(), 144);
        let p = params((10, 10), (10, 10), 0.0, &[(0.0, 0.0); 12]);
        assert_eq!(p.count, MAX_LAYERS as u32);
    }
}
