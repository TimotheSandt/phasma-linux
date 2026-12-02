//! Fond d'écran parallax PHASMA (LNX-20) : une surface layer-shell en arrière-plan sur chaque
//! écran, rendue avec wgpu. Les couches viennent de `phasma_depth::layers::split_layers`.
//!
//! Seul module avec du code `unsafe` dans le workspace : wgpu ne peut pas créer une surface à
//! partir d'une surface Wayland sans lui faire confiance sur la durée de vie des pointeurs bruts
//! (voir `app::create_wgpu_surface`).

pub mod motion;
pub mod transform;

mod app;
mod render;

use image::RgbaImage;
use phasma_depth::parallax::ParallaxConfig;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum WallpaperError {
    #[error("connexion Wayland impossible : {0}")]
    Wayland(String),
    #[error("le compositeur ne gère pas {0}")]
    Missing(&'static str),
    #[error("GPU : {0}")]
    Gpu(String),
    #[error("aucune couche à afficher")]
    NoLayers,
    #[error("couches invalides (au plus 8, toutes de la même taille)")]
    BadLayers,
}

/// Affiche `layers` (du fond au premier plan) en fond d'écran jusqu'à ce que le compositeur
/// ferme la surface. Bloquant.
pub fn run(layers: Vec<RgbaImage>, config: ParallaxConfig) -> Result<(), WallpaperError> {
    if layers.is_empty() {
        return Err(WallpaperError::NoLayers);
    }
    app::run(layers, config)
}
