//! Courbes de niveau de la veille (VR2, LNX-78) : le contour de chaque couche du fond, en
//! traits fins d'un pixel. Une couche couvre un point si son alpha y dépasse la moitié ; le
//! point prend le numéro de la couche la plus proche qui le couvre, et un trait passe là où ce
//! numéro change d'un pixel au suivant. Les contours des couches proches sont plus clairs.

use image::{GrayImage, Luma, RgbaImage};

/// Masque des contours de `layers` (du fond au premier plan, toutes de la même taille), à la
/// taille `width` × `height` : 0 hors des traits, de 115 (couche du fond) à 255 (premier plan)
/// sur les traits. Une seule couche, ou une taille nulle : aucun trait.
pub fn contour_mask(layers: &[RgbaImage], width: u32, height: u32) -> GrayImage {
    let mut out = GrayImage::new(width, height);
    let Some(first) = layers.first() else {
        return out;
    };
    let n = layers.len();
    if n < 2 || width == 0 || height == 0 || first.width() == 0 || first.height() == 0 {
        return out;
    }
    let (lw, lh) = first.dimensions();
    let (sx, sy) = (lw as f32 / width as f32, lh as f32 / height as f32);
    let label = |x: u32, y: u32| -> usize {
        let fx = (x as f32 + 0.5) * sx - 0.5;
        let fy = (y as f32 + 0.5) * sy - 0.5;
        (1..n)
            .rev()
            .find(|&i| alpha_at(&layers[i], fx, fy) >= 128.0)
            .unwrap_or(0)
    };
    let shade = |l: usize| -> u8 { (115.0 + 140.0 * l as f32 / (n - 1) as f32).round() as u8 };
    let mut row: Vec<usize> = (0..width).map(|x| label(x, 0)).collect();
    for y in 0..height {
        let next: Vec<usize> = if y + 1 < height {
            (0..width).map(|x| label(x, y + 1)).collect()
        } else {
            row.clone()
        };
        for x in 0..width {
            let here = row[x as usize];
            let right = row[(x + 1).min(width - 1) as usize];
            let below = next[x as usize];
            let top = here.max(right).max(below);
            if here != right || here != below {
                out.put_pixel(x, y, Luma([shade(top)]));
            }
        }
        row = next;
    }
    out
}

/// Alpha de `img` au point (x, y), interpolé entre les quatre pixels voisins.
fn alpha_at(img: &RgbaImage, x: f32, y: f32) -> f32 {
    let (w, h) = img.dimensions();
    let x = x.clamp(0.0, (w - 1) as f32);
    let y = y.clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor() as u32, y.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = (x - x0 as f32, y - y0 as f32);
    let a = |x, y| img.get_pixel(x, y)[3] as f32;
    let top = a(x0, y0) * (1.0 - tx) + a(x1, y0) * tx;
    let bottom = a(x0, y1) * (1.0 - tx) + a(x1, y1) * tx;
    top * (1.0 - ty) + bottom * ty
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    /// Couche `size` × `size` opaque dans un disque de rayon `r` au centre, transparente ailleurs.
    fn disc(size: u32, r: f32) -> RgbaImage {
        let c = size as f32 / 2.0;
        RgbaImage::from_fn(size, size, |x, y| {
            let d = ((x as f32 + 0.5 - c).powi(2) + (y as f32 + 0.5 - c).powi(2)).sqrt();
            Rgba([200, 0, 0, if d <= r { 255 } else { 0 }])
        })
    }

    fn full(size: u32) -> RgbaImage {
        RgbaImage::from_pixel(size, size, Rgba([0, 0, 200, 255]))
    }

    #[test]
    fn a_disc_gives_a_thin_ring() {
        let m = contour_mask(&[full(64), disc(64, 16.0)], 128, 128);
        // Rayon 32 à la taille de sortie : un cercle de ~200 pixels, d'un pixel d'épaisseur.
        let lit = m.pixels().filter(|p| p[0] > 0).count();
        assert!((150..=300).contains(&lit), "{lit} pixels allumés");
        assert_eq!(
            m.get_pixel(64, 64)[0],
            0,
            "pas de trait au milieu du disque"
        );
        assert_eq!(m.get_pixel(2, 2)[0], 0, "ni dans le coin");
        // Sur le bord du disque (rayon 32 depuis le centre 64) : un trait.
        let ring = (28..36).any(|dx| m.get_pixel(64 + dx, 64)[0] > 0);
        assert!(ring, "le bord du disque est tracé");
    }

    #[test]
    fn nearer_layers_are_brighter() {
        let m = contour_mask(&[full(64), disc(64, 24.0), disc(64, 10.0)], 64, 64);
        let row: Vec<u8> = (0..64).map(|x| m.get_pixel(x, 32)[0]).collect();
        let far = row[..20].iter().copied().max().unwrap();
        let near = row[20..32].iter().copied().max().unwrap();
        assert_eq!(far, 185, "contour de la couche du milieu");
        assert_eq!(near, 255, "contour du premier plan");
    }

    #[test]
    fn nothing_to_draw() {
        assert!(contour_mask(&[full(8)], 16, 16).pixels().all(|p| p[0] == 0));
        assert!(contour_mask(&[], 16, 16).pixels().all(|p| p[0] == 0));
        assert_eq!(contour_mask(&[full(8), full(8)], 0, 0).dimensions(), (0, 0));
        // Deux couches pleines : un seul numéro partout, aucun trait.
        assert!(
            contour_mask(&[full(8), full(8)], 16, 16)
                .pixels()
                .all(|p| p[0] == 0)
        );
    }
}
