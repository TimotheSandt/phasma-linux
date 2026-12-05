//! Page d'accueil PHASMA (LNX-30, LNX-32) : sur chaque écran, une surface layer-shell plein
//! écran sur la couche « bottom » (juste au-dessus du fond parallax), transparente, qui montre
//! les apps de la page courante et les points des pages. Elle reçoit le pointeur sur le bureau
//! et le transmet au fond (voir `phasma_core::pointer`), ce que le fond ne peut pas recevoir
//! lui-même sous COSMIC.
//!
//! L'interface utilise libcosmic (iced) : rendu et thème identiques à COSMIC.

pub mod model;

mod app;
pub mod applet;
pub mod editor;
mod look;
mod writer;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use phasma_core::pages::Home;
use phasma_core::states::{EngineState, ScreenStateDef};
use phasma_core::style::StyleSettings;

/// Une app affichable : identifiant (`.desktop`), nom traduit, icône (nom du thème ou chemin).
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    /// Pour la recherche du lanceur (LNX-74) : nom générique et mots-clés traduits.
    pub generic_name: Option<String>,
    pub keywords: Vec<String>,
    /// `Categories=` du `.desktop` (grille LA1).
    pub categories: Vec<String>,
}

/// Un widget affichable : identifiant, titre, intervalle de rafraîchissement.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetCard {
    pub id: String,
    pub label: String,
    pub interval: std::time::Duration,
}

/// Lecture d'un widget : `display` = (libellé, valeur) dans l'ordre d'affichage ; `fields` =
/// valeur de chaque champ par identifiant (`None` : absente), pour les déclencheurs des Screen
/// States.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WidgetReading {
    pub display: Vec<(String, String)>,
    pub fields: HashMap<String, Option<String>>,
}
/// Appelle l'API d'un widget (bloquant : lancé hors de l'interface).
pub type FetchFn = Arc<dyn Fn(&str) -> Result<WidgetReading, String> + Send + Sync>;
/// Enregistre l'état du moteur des Screen States.
pub type SaveEngineFn = Arc<dyn Fn(&EngineState) -> Result<(), String> + Send + Sync>;
/// Relit l'état du moteur (`Some` s'il a été changé ailleurs, par `phasma-shell state …`).
pub type ReloadEngineFn = Arc<dyn Fn() -> Option<EngineState> + Send + Sync>;
/// Relit les Screen States installés (`Some` si le dossier a changé).
pub type ReloadStatesFn = Arc<dyn Fn() -> Option<Vec<ScreenStateDef>> + Send + Sync>;

/// Relit les choix de style (`Some` si le fichier a changé), LNX-70.
pub type ReloadStyleFn = Arc<dyn Fn() -> Option<StyleSettings> + Send + Sync>;

/// Met COSMIC au style retenu (`true`) ou lui rend ses réglages (LNX-71).
pub type SyncCosmicFn =
    Arc<dyn Fn(&phasma_core::style::Look, bool) -> Result<String, String> + Send + Sync>;

/// Lance une app par son identifiant.
pub type LaunchFn = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;
/// Enregistre les pages modifiées à la souris.
pub type SaveFn = Arc<dyn Fn(&Home) -> Result<(), String> + Send + Sync>;
/// Relit les pages : `Some` si le fichier a changé depuis la dernière lecture.
pub type ReloadFn = Arc<dyn Fn() -> Option<Home> + Send + Sync>;

/// Ouvre un fichier (`file://…`) avec l'app par défaut.
pub type OpenFn = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;
/// Fichiers récents, du plus récent au plus ancien (menu LA4).
pub type RecentFn = Arc<dyn Fn() -> Vec<phasma_core::launcher::RecentFile> + Send + Sync>;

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
    /// Screen States installés et état du moteur (LNX-40).
    pub states: Vec<ScreenStateDef>,
    pub engine: EngineState,
    pub save_engine: SaveEngineFn,
    pub reload_engine: ReloadEngineFn,
    pub reload_states: ReloadStatesFn,
    /// Choix de style de l'utilisateur (LNX-70) ; un état actif peut en imposer un autre.
    pub style: StyleSettings,
    pub reload_style: ReloadStyleFn,
    pub sync_cosmic: SyncCosmicFn,
    /// Lanceur (LNX-74) : socket où arrive la touche Super, ouverture de fichiers, récents.
    pub launcher_socket: Option<PathBuf>,
    pub open: OpenFn,
    pub recent: RecentFn,
}

/// Affiche l'accueil jusqu'à la fin de la session. Bloquant.
pub fn run(flags: Flags) -> Result<(), String> {
    app::run(flags)
}
