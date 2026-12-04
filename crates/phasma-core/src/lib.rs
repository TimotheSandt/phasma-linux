//! Cœur de PHASMA Linux : logique pure, sans interface ni accès système.
//!
//! Ce crate ne dépend d'aucun crate graphique ou Wayland, pour rester testable partout
//! (CI, conteneur) et partageable entre le shell et les outils.

pub mod apps;
pub mod hosts;
pub mod jsonpath;
pub mod launcher;
pub mod motion;
pub mod pages;
pub mod pointer;
pub mod sleep;
pub mod state_edit;
pub mod states;
pub mod style;
pub mod trigger;
pub mod widget;
