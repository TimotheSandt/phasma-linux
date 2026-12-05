//! Fond d'écran en profondeur de PHASMA Linux.
//!
//! - [`layers`] : carte de profondeur → couches RGBA (fond rempli derrière le premier plan).
//! - [`contours`] : contours des couches, en traits fins, pour la veille (VR2).
//! - [`parallax`] : position du pointeur → décalage de chaque couche, lissé.
//! - [`midas`] (fonction `midas`, active par défaut) : estimation de profondeur MiDaS en ONNX.
//! - [`model`] (fonction `download`) : téléchargement du modèle au premier lancement.
//!
//! Aucune dépendance graphique ou Wayland : le rendu est dans `phasma-wallpaper`.

pub mod contours;
pub mod layers;
#[cfg(feature = "midas")]
pub mod midas;
#[cfg(feature = "download")]
pub mod model;
pub mod parallax;
