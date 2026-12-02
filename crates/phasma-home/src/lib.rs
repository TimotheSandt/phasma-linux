//! Page d'accueil PHASMA (LNX-30, LNX-32) : sur chaque écran, une surface layer-shell plein
//! écran sur la couche « bottom » (juste au-dessus du fond parallax), transparente, qui montre
//! les apps de la page courante et les points des pages. Elle reçoit le pointeur sur le bureau
//! et le transmet au fond (voir `phasma_core::pointer`), ce que le fond ne peut pas recevoir
//! lui-même sous COSMIC.
//!
//! L'interface utilise libcosmic (iced) : rendu et thème identiques à COSMIC.

pub mod model;

mod app;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use phasma_core::pages::Home;

/// Une app affichable : identifiant (`.desktop`), nom traduit, icône (nom du thème ou chemin).
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
}

/// Un widget affichable : identifiant, titre, intervalle de rafraîchissement.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetCard {
    pub id: String,
    pub label: String,
    pub interval: std::time::Duration,
}

/// Valeurs d'un widget : (libellé, valeur) dans l'ordre d'affichage.
pub type WidgetValues = Vec<(String, String)>;
/// Appelle l'API d'un widget (bloquant : lancé hors de l'interface).
pub type FetchFn = Arc<dyn Fn(&str) -> Result<WidgetValues, String> + Send + Sync>;

/// Lance une app par son identifiant.
pub type LaunchFn = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;
/// Enregistre les pages modifiées à la souris.
pub type SaveFn = Arc<dyn Fn(&Home) -> Result<(), String> + Send + Sync>;
/// Relit les pages : `Some` si le fichier a changé depuis la dernière lecture.
pub type ReloadFn = Arc<dyn Fn() -> Option<Home> + Send + Sync>;

/// Ce que le shell donne à l'accueil.
pub struct Flags {
    pub home: Home,
    /// Apps installées, par identifiant.
    pub tiles: HashMap<String, Tile>,
    pub launch: LaunchFn,
    pub reload: ReloadFn,
    pub save: SaveFn,
    /// Socket du fond parallax (`phasma_core::pointer::socket_path`).
    pub pointer_socket: Option<PathBuf>,
    /// Widgets installés, par identifiant.
    pub widgets: HashMap<String, WidgetCard>,
    pub fetch: FetchFn,
}

/// Affiche l'accueil jusqu'à la fin de la session. Bloquant.
pub fn run(flags: Flags) -> Result<(), String> {
    app::run(flags)
}
