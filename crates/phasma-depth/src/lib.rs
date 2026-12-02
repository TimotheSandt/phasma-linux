//! Fond d'écran en profondeur de PHASMA Linux.
//!
//! - [`layers`] : carte de profondeur → couches RGBA (fond rempli derrière le premier plan).
//! - [`parallax`] : position du pointeur → décalage de chaque couche, lissé.
//! - [`midas`] (fonction `midas`, active par défaut) : estimation de profondeur MiDaS en ONNX.
//!
//! Aucune dépendance graphique ou Wayland : le rendu est dans `phasma-shell`.

pub mod layers;
#[cfg(feature = "midas")]
pub mod midas;
pub mod parallax;
