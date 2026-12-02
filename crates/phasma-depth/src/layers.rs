//! Découpe d'une image en couches de profondeur (LNX-21).
//!
//! Convention : `DepthMap` contient des valeurs normalisées dans `[0, 1]` où **1 = le plus proche**
//! (MiDaS renvoie une profondeur inverse : plus la valeur est grande, plus le point est proche).
//!
//! La couche 0 est le fond (le plus loin), la couche `n - 1` le premier plan. Chaque couche `i`
//! est opaque sur toutes les zones de profondeur `>= i` : sa propre zone avec les vraies couleurs,
//! et les zones plus proches remplies à partir de ce qui est derrière. Ainsi, quand le parallax
//! décale les couches, on voit un arrière-plan plausible au lieu d'un trou.

use image::{GrayImage, Luma, Rgb, RgbImage, Rgba, RgbaImage};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LayerError {
    #[error("la carte de profondeur ({dw}x{dh}) n'a pas la taille de l'image ({iw}x{ih})")]
    SizeMismatch { iw: u32, ih: u32, dw: u32, dh: u32 },
    #[error("nombre de couches invalide : {0} (de 2 à 8)")]
    LayerCount(usize),
    #[error("carte de profondeur vide")]
    Empty,
}

/// Carte de profondeur normalisée, une valeur par pixel, ligne par ligne.
#[derive(Debug, Clone, PartialEq)]
pub struct DepthMap {
    pub width: u32,
    pub height: u32,
    pub data: Vec<f32>,
}

impl DepthMap {
    /// Construit une carte et ramène les valeurs dans `[0, 1]` (min → 0, max → 1).
    /// Une carte uniforme devient entièrement 0. Les valeurs non finies comptent comme le minimum.
    pub fn normalized(width: u32, height: u32, mut data: Vec<f32>) -> Result<Self, LayerError> {
        if data.is_empty() || data.len() != (width as usize) * (height as usize) {
            return Err(LayerError::Empty);
        }
        let finite = data.iter().copied().filter(|v| v.is_finite());
        let (min, max) = finite.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), v| {
            (a.min(v), b.max(v))
        });
        let range = max - min;
        for v in &mut data {
            *v = if v.is_finite() && range > f32::EPSILON {
                (*v - min) / range
            } else {
                0.0
            };
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// Carte lue depuis une image en niveaux de gris (blanc = proche), normalisée.
    pub fn from_gray(img: &GrayImage) -> Result<Self, LayerError> {
        let data = img.pixels().map(|Luma([v])| *v as f32).collect();
        Self::normalized(img.width(), img.height(), data)
    }

    /// Carte en niveaux de gris (blanc = proche), pour l'enregistrer ou l'inspecter.
    pub fn to_gray(&self) -> GrayImage {
        GrayImage::from_fn(self.width, self.height, |x, y| {
            let v = self.data[(y * self.width + x) as usize];
            Luma([(v * 255.0).round().clamp(0.0, 255.0) as u8])
        })
    }

    /// Seuils entre couches, choisis par quantiles pour que chaque couche couvre à peu près la même
    /// surface. Renvoie `n - 1` seuils croissants.
    pub fn thresholds(&self, n: usize) -> Vec<f32> {
        let mut sorted = self.data.clone();
        sorted.sort_by(f32::total_cmp);
        (1..n)
            .map(|k| sorted[(k * (sorted.len() - 1)) / n])
            .collect()
    }

    /// Indice de couche (0 = fond) de chaque pixel.
    pub fn bins(&self, n: usize) -> Vec<u8> {
        let t = self.thresholds(n);
        self.data
            .iter()
            .map(|v| t.iter().take_while(|th| *v > **th).count() as u8)
            .collect()
    }
}

/// Découpe `image` en `n` couches RGBA, du fond (indice 0) au premier plan.
/// `feather` : rayon en pixels de l'adoucissement des bords (0 = bords nets).
pub fn split_layers(
    image: &RgbImage,
    depth: &DepthMap,
    n: usize,
    feather: u32,
) -> Result<Vec<RgbaImage>, LayerError> {
    if !(2..=8).contains(&n) {
        return Err(LayerError::LayerCount(n));
    }
    let (w, h) = image.dimensions();
    if (w, h) != (depth.width, depth.height) {
        return Err(LayerError::SizeMismatch {
            iw: w,
            ih: h,
            dw: depth.width,
            dh: depth.height,
        });
    }
    let bins = depth.bins(n);
    let layer = |i: u8| {
        // Couleurs connues : tout ce qui est à la profondeur de la couche ou derrière.
        let known: Vec<bool> = bins.iter().map(|b| *b <= i).collect();
        let colors = push_pull_fill(image, &known);
        // Opacité : la zone de la couche et tout ce qui est devant (rempli).
        let mask: Vec<f32> = bins
            .iter()
            .map(|b| if *b >= i { 1.0 } else { 0.0 })
            .collect();
        let alpha = if i == 0 {
            mask
        } else {
            box_blur(&mask, w, h, feather)
        };
        let mut out = RgbaImage::new(w, h);
        for (idx, px) in out.pixels_mut().enumerate() {
            let [r, g, b] = colors[idx];
            *px = Rgba([to_u8(r), to_u8(g), to_u8(b), to_u8(alpha[idx] * 255.0)]);
        }
        out
    };
    // Les couches sont indépendantes : plusieurs à la fois, mais pas plus de MAX_THREADS, car
    // chacune demande environ 200 Mo de mémoire de travail pour une image 4K.
    let threads = std::thread::available_parallelism()
        .map_or(1, |p| p.get())
        .clamp(1, MAX_THREADS);
    let mut layers = Vec::with_capacity(n);
    let indices: Vec<u8> = (0..n as u8).collect();
    for batch in indices.chunks(threads) {
        std::thread::scope(|s| {
            let handles: Vec<_> = batch.iter().map(|&i| s.spawn(move || layer(i))).collect();
            for h in handles {
                layers.push(h.join().expect("le calcul d'une couche ne panique pas"));
            }
        });
    }
    Ok(layers)
}

/// Nombre maximal de couches calculées en même temps.
const MAX_THREADS: usize = 4;

fn to_u8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// Remplit les pixels inconnus par « push-pull » : pyramide de moyennes pondérées, puis
/// redescente en ne remplaçant que ce qui manque. Coût linéaire, pas de trou résiduel tant qu'au
/// moins un pixel est connu.
pub fn push_pull_fill(image: &RgbImage, known: &[bool]) -> Vec<[f32; 3]> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    // Niveau 0 : couleur prémultipliée par le poids (0 ou 1) et poids.
    let base: Vec<[f32; 4]> = image
        .pixels()
        .zip(known)
        .map(|(Rgb([r, g, b]), k)| {
            let wgt = if *k { 1.0 } else { 0.0 };
            [*r as f32 * wgt, *g as f32 * wgt, *b as f32 * wgt, wgt]
        })
        .collect();
    let mut levels = vec![(w, h, base)];
    while let Some((lw, lh, data)) = levels.last() {
        if *lw <= 1 && *lh <= 1 {
            break;
        }
        let (nw, nh) = (lw.div_ceil(2), lh.div_ceil(2));
        let mut next = vec![[0.0f32; 4]; nw * nh];
        for y in 0..*lh {
            for x in 0..*lw {
                let s = data[y * lw + x];
                let d = &mut next[(y / 2) * nw + x / 2];
                for c in 0..4 {
                    d[c] += s[c];
                }
            }
        }
        // Renormaliser : couleur moyenne des pixels connus, poids plafonné à 1.
        for d in &mut next {
            if d[3] > 0.0 {
                let k = d[3].min(1.0) / d[3];
                for c in d.iter_mut() {
                    *c *= k;
                }
            }
        }
        levels.push((nw, nh, next));
    }
    // Redescente : chaque niveau complète ce qui lui manque avec le niveau du dessus, lu en
    // interpolation bilinéaire (sinon les zones remplies forment des blocs visibles).
    for k in (0..levels.len() - 1).rev() {
        let (lower, upper) = levels.split_at_mut(k + 1);
        let (uw, uh, upper) = (upper[0].0, upper[0].1, &upper[0].2);
        let (lw, _, data) = &mut lower[k];
        let lw = *lw;
        for (idx, d) in data.iter_mut().enumerate() {
            let missing = 1.0 - d[3];
            if missing <= 0.0 {
                continue;
            }
            let u = bilinear(upper, uw, uh, idx % lw, idx / lw);
            if u[3] > 0.0 {
                for c in 0..3 {
                    d[c] += u[c] / u[3] * missing;
                }
                d[3] = 1.0;
            }
        }
    }
    levels[0]
        .2
        .iter()
        .map(|d| {
            if d[3] > 0.0 {
                [d[0] / d[3], d[1] / d[3], d[2] / d[3]]
            } else {
                [0.0; 3]
            }
        })
        .collect()
}

/// Valeur (prémultipliée) du niveau `upper` au centre du pixel `(x, y)` du niveau deux fois
/// plus fin, en interpolation bilinéaire, bords répliqués.
fn bilinear(upper: &[[f32; 4]], uw: usize, uh: usize, x: usize, y: usize) -> [f32; 4] {
    let axis = |v: usize, len: usize| {
        let p = ((v as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, (len - 1) as f32);
        let i = p.floor() as usize;
        (i, (i + 1).min(len - 1), p - i as f32)
    };
    let ((x0, x1, fx), (y0, y1, fy)) = (axis(x, uw), axis(y, uh));
    let mut out = [0.0; 4];
    for (xi, yi, wgt) in [
        (x0, y0, (1.0 - fx) * (1.0 - fy)),
        (x1, y0, fx * (1.0 - fy)),
        (x0, y1, (1.0 - fx) * fy),
        (x1, y1, fx * fy),
    ] {
        let s = upper[yi * uw + xi];
        for c in 0..4 {
            out[c] += s[c] * wgt;
        }
    }
    out
}

/// Flou boîte séparable de rayon `r` (bords répliqués).
fn box_blur(src: &[f32], w: u32, h: u32, r: u32) -> Vec<f32> {
    if r == 0 {
        return src.to_vec();
    }
    let (w, h, r) = (w as usize, h as usize, r as isize);
    let pass = |input: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0.0; input.len()];
        let (len, lines) = if horizontal { (w, h) } else { (h, w) };
        for line in 0..lines {
            let at = |i: isize| {
                let i = i.clamp(0, len as isize - 1) as usize;
                if horizontal {
                    input[line * w + i]
                } else {
                    input[i * w + line]
                }
            };
            for i in 0..len as isize {
                let sum: f32 = (-r..=r).map(|d| at(i + d)).sum();
                let v = sum / (2 * r + 1) as f32;
                if horizontal {
                    out[line * w + i as usize] = v;
                } else {
                    out[i as usize * w + line] = v;
                }
            }
        }
        out
    };
    pass(&pass(src, true), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Image 8x4 : moitié gauche rouge « loin », moitié droite verte « proche ».
    fn halves() -> (RgbImage, DepthMap) {
        let img = RgbImage::from_fn(8, 4, |x, _| {
            if x < 4 {
                Rgb([200, 0, 0])
            } else {
                Rgb([0, 200, 0])
            }
        });
        let depth: Vec<f32> = (0..32).map(|i| if i % 8 < 4 { 0.1 } else { 5.0 }).collect();
        (img, DepthMap::normalized(8, 4, depth).unwrap())
    }

    #[test]
    fn normalization_and_bins() {
        let d = DepthMap::normalized(2, 2, vec![10.0, 20.0, f32::NAN, 30.0]).unwrap();
        assert_eq!(d.data, vec![0.0, 0.5, 0.0, 1.0]);
        let flat = DepthMap::normalized(2, 1, vec![3.0, 3.0]).unwrap();
        assert_eq!(flat.data, vec![0.0, 0.0]);
        assert!(DepthMap::normalized(2, 2, vec![1.0]).is_err());
        let (_, d) = halves();
        let bins = d.bins(2);
        assert_eq!(&bins[..8], &[0, 0, 0, 0, 1, 1, 1, 1]);
    }

    #[test]
    fn gray_round_trip() {
        let img = GrayImage::from_fn(3, 1, |x, _| Luma([[10, 110, 210][x as usize]]));
        let d = DepthMap::from_gray(&img).unwrap();
        assert_eq!(d.data, vec![0.0, 0.5, 1.0]);
        assert_eq!(d.to_gray().into_raw(), vec![0, 128, 255]);
    }

    #[test]
    fn background_is_opaque_and_filled_behind_foreground() {
        let (img, d) = halves();
        let layers = split_layers(&img, &d, 2, 0).unwrap();
        // Fond : opaque partout, et rouge (rempli) là où se trouve le premier plan vert.
        assert!(layers[0].pixels().all(|p| p.0[3] == 255));
        assert_eq!(layers[0].get_pixel(7, 0).0, [200, 0, 0, 255]);
        // Premier plan : transparent à gauche, vert opaque à droite.
        assert_eq!(layers[1].get_pixel(0, 0).0[3], 0);
        assert_eq!(layers[1].get_pixel(7, 3).0, [0, 200, 0, 255]);
    }

    #[test]
    fn feather_softens_edges_only() {
        let (img, d) = halves();
        let layers = split_layers(&img, &d, 2, 1).unwrap();
        let a = |x| layers[1].get_pixel(x, 1).0[3];
        assert_eq!(a(0), 0);
        assert!(a(3) > 0 && a(3) < 255, "bord adouci : {}", a(3));
        assert_eq!(a(7), 255);
    }

    #[test]
    fn rejects_bad_inputs() {
        let (img, d) = halves();
        assert_eq!(split_layers(&img, &d, 1, 0), Err(LayerError::LayerCount(1)));
        let small = DepthMap::normalized(2, 2, vec![0.0; 4]).unwrap();
        assert!(matches!(
            split_layers(&img, &small, 2, 0),
            Err(LayerError::SizeMismatch { .. })
        ));
    }

    #[test]
    fn push_pull_blends_between_known_sides() {
        // Noir connu à gauche, blanc connu à droite, trou de 8 px au milieu : le remplissage
        // doit passer progressivement de l'un à l'autre, sans palier brutal.
        let img = RgbImage::from_fn(
            16,
            1,
            |x, _| if x < 4 { Rgb([0; 3]) } else { Rgb([255; 3]) },
        );
        let known: Vec<bool> = (0..16).map(|x| !(4..12).contains(&x)).collect();
        let out = push_pull_fill(&img, &known);
        let row: Vec<f32> = out.iter().map(|c| c[0]).collect();
        assert!(
            row.windows(2).all(|w| w[1] >= w[0] - 1e-3),
            "monotone : {row:?}"
        );
        let max_step = row[3..13]
            .windows(2)
            .map(|w| w[1] - w[0])
            .fold(0.0, f32::max);
        assert!(max_step < 128.0, "palier trop brutal : {row:?}");
    }

    #[test]
    fn push_pull_fills_every_hole() {
        let img = RgbImage::from_fn(5, 3, |x, y| Rgb([(x * 50) as u8, (y * 100) as u8, 7]));
        let mut known = vec![false; 15];
        known[0] = true; // un seul pixel connu : tout prend sa couleur
        let out = push_pull_fill(&img, &known);
        assert!(out.iter().all(|c| c == &[0.0, 0.0, 7.0]));
        // Les pixels connus gardent leur couleur exacte.
        let all = push_pull_fill(&img, &[true; 15]);
        assert_eq!(all[14], [200.0, 200.0, 7.0]);
    }
}
