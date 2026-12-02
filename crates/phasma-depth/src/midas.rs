//! Estimation de profondeur avec MiDaS v2.1 « small » au format ONNX (LNX-21).
//!
//! Même modèle officiel que l'app Android (isl-org/MiDaS, release v2_1, `model-small.onnx`,
//! 66,8 Mo). Il n'est jamais versionné : voir [`MODEL_URL`] et [`MODEL_SHA256`].
//! L'inférence passe par `tract` (pur Rust) : rien à installer sur le système.

use std::path::Path;

use image::imageops::FilterType;
use image::{ImageBuffer, Luma, RgbImage};
use thiserror::Error;
use tract_onnx::prelude::*;

use crate::layers::{DepthMap, LayerError};

/// Adresse officielle du modèle.
pub const MODEL_URL: &str =
    "https://github.com/isl-org/MiDaS/releases/download/v2_1/model-small.onnx";
/// Empreinte SHA-256 du fichier officiel (vérifiée le 2026-12-02).
pub const MODEL_SHA256: &str = "2d8c6cb8f415229daf1eb041024208e2608c9f98e17c81cc7c6ecb449c56fd58";

/// Taille exacte du fichier officiel, en octets.
pub const MODEL_BYTES: u64 = 66_764_249;
/// Taille d'entrée du modèle « small ».
pub const INPUT_SIZE: u32 = 256;

const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

#[derive(Debug, Error)]
pub enum MidasError {
    #[error("modèle MiDaS illisible : {0}")]
    Model(String),
    #[error("inférence MiDaS impossible : {0}")]
    Inference(String),
    #[error(transparent)]
    Layer(#[from] LayerError),
}

type Plan = Arc<TypedRunnableModel>;

/// Modèle chargé et optimisé, réutilisable pour plusieurs images.
pub struct Midas {
    plan: Plan,
}

impl Midas {
    pub fn load(path: &Path) -> Result<Self, MidasError> {
        let err = |e: TractError| MidasError::Model(format!("{}: {e}", path.display()));
        let plan = tract_onnx::onnx()
            .model_for_path(path)
            .map_err(err)?
            .with_input_fact(
                0,
                f32::fact([1, 3, INPUT_SIZE as usize, INPUT_SIZE as usize]).into(),
            )
            .map_err(err)?
            .into_optimized()
            .map_err(err)?
            .into_runnable()
            .map_err(err)?;
        Ok(Self { plan })
    }

    /// Profondeur de `image`, à la taille de l'image, normalisée (1 = proche).
    pub fn estimate(&self, image: &RgbImage) -> Result<DepthMap, MidasError> {
        let input = preprocess(image);
        let out = self
            .plan
            .run(tvec!(input.into()))
            .map_err(|e| MidasError::Inference(e.to_string()))?;
        let view = out[0]
            .to_plain_array_view::<f32>()
            .map_err(|e| MidasError::Inference(e.to_string()))?;
        let raw: Vec<f32> = view.iter().copied().collect();
        let side = INPUT_SIZE;
        if raw.len() != (side * side) as usize {
            return Err(MidasError::Inference(format!(
                "sortie inattendue : {:?}",
                view.shape()
            )));
        }
        Ok(upscale(raw, side, image.dimensions())?)
    }
}

/// Sortie brute carrée `side`×`side` → carte normalisée à la taille `(w, h)` de l'image.
/// On normalise avant d'agrandir car `imageops::resize` borne les pixels f32 à `[0, 1]`.
pub fn upscale(raw: Vec<f32>, side: u32, (w, h): (u32, u32)) -> Result<DepthMap, LayerError> {
    let raw = DepthMap::normalized(side, side, raw)?.data;
    let small: ImageBuffer<Luma<f32>, Vec<f32>> =
        ImageBuffer::from_raw(side, side, raw).ok_or(LayerError::Empty)?;
    let full = image::imageops::resize(&small, w, h, FilterType::Triangle);
    DepthMap::normalized(w, h, full.into_raw())
}

/// Image → tenseur `[1, 3, 256, 256]` normalisé comme à l'entraînement (moyenne/écart ImageNet).
pub fn preprocess(image: &RgbImage) -> Tensor {
    let resized = image::imageops::resize(image, INPUT_SIZE, INPUT_SIZE, FilterType::CatmullRom);
    let s = INPUT_SIZE as usize;
    tract_ndarray::Array4::from_shape_fn((1, 3, s, s), |(_, c, y, x)| {
        let v = resized.get_pixel(x as u32, y as u32).0[c] as f32 / 255.0;
        (v - MEAN[c]) / STD[c]
    })
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preprocess_shape_and_normalization() {
        let img = RgbImage::from_pixel(10, 20, image::Rgb([255, 0, 124]));
        let t = preprocess(&img);
        assert_eq!(t.shape(), &[1, 3, 256, 256]);
        let a = t.to_plain_array_view::<f32>().unwrap();
        assert!((a[[0, 0, 5, 5]] - (1.0 - MEAN[0]) / STD[0]).abs() < 1e-4);
        assert!((a[[0, 1, 5, 5]] - (0.0 - MEAN[1]) / STD[1]).abs() < 1e-4);
    }

    #[test]
    fn upscale_keeps_raw_values_above_one() {
        // Valeurs typiques de MiDaS (centaines) : haut loin, bas proche.
        let raw: Vec<f32> = (0..16).map(|i| 200.0 + (i / 4) as f32 * 400.0).collect();
        let d = upscale(raw, 4, (8, 8)).unwrap();
        assert_eq!((d.width, d.height), (8, 8));
        assert!(d.data[0] < 0.1 && d.data[63] > 0.9, "{:?}", d.data);
    }

    #[test]
    fn missing_model_is_a_clear_error() {
        let Err(e) = Midas::load(Path::new("/nexiste/pas.onnx")) else {
            panic!("doit échouer")
        };
        assert!(e.to_string().contains("/nexiste/pas.onnx"));
    }

    /// Test avec le vrai modèle, lancé seulement si `PHASMA_MIDAS_MODEL` pointe vers le fichier.
    #[test]
    fn real_model_sees_the_bottom_closer() {
        let Ok(path) = std::env::var("PHASMA_MIDAS_MODEL") else {
            eprintln!("PHASMA_MIDAS_MODEL absent : test du vrai modèle ignoré");
            return;
        };
        let midas = Midas::load(Path::new(&path)).unwrap();
        // Scène simple : sol en dégradé (proche en bas) — MiDaS doit voir le bas plus proche.
        let img = RgbImage::from_fn(128, 128, |_, y| {
            let v = (40 + y) as u8;
            image::Rgb([v, v / 2, 30])
        });
        let d = midas.estimate(&img).unwrap();
        let mean = |rows: std::ops::Range<u32>| {
            let vals: Vec<f32> = rows
                .flat_map(|y| (0..128).map(move |x| (x, y)))
                .map(|(x, y)| d.data[(y * 128 + x) as usize])
                .collect();
            vals.iter().sum::<f32>() / vals.len() as f32
        };
        assert_eq!((d.width, d.height), (128, 128));
        assert!(d.data.iter().all(|v| (0.0..=1.0).contains(v)));
        let (top, bottom) = (mean(0..32), mean(96..128));
        eprintln!("haut={top} bas={bottom}");
        assert!(bottom > top, "le bas de la scène doit être plus proche");
    }
}
