//! Barre et dock de COSMIC selon le style (LNX-72) : BA1 à BA5 et l'aspect de la barre, par les
//! réglages de `cosmic-panel` (`com.system76.CosmicPanel.Panel` et `.Dock`, mêmes noms et
//! mêmes valeurs que `cosmic-panel-config`), plus la pastille d'état PHASMA (SS1) dans la barre.
//! Sauvegarde et remise à l'identique : voir [`crate::snapshot`].

use std::path::Path;

use cosmic_config::{Config, ConfigGet, ConfigSet};
use phasma_core::style::{BarLayout, BarLook, Look, Rgba, StateSignal};
use serde::{Deserialize, Serialize};

pub const PANEL: &str = "com.system76.CosmicPanel.Panel";
pub const DOCK: &str = "com.system76.CosmicPanel.Dock";
pub const PANELS: &str = "com.system76.CosmicPanel";
/// Applet « pastille d'état » de PHASMA (SS1), son identifiant de fichier `.desktop`.
pub const STATE_APPLET: &str = "fr.phasma.StateApplet";
/// Liste des apps épinglées de COSMIC, mise dans la barre unique de BA2.
pub const APP_LIST: &str = "com.system76.CosmicAppList";

/// Bord de l'écran (`PanelAnchor` de cosmic-panel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    Left,
    Right,
    Top,
    Bottom,
}

/// Masquage (`AutoHide` de cosmic-panel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoHide {
    Never,
    OnOverlap,
    Always,
}

/// Fond (`CosmicPanelBackground` de cosmic-panel).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Background {
    ThemeDefault,
    Dark,
    Light,
    Color([f32; 3]),
}

/// Ce que PHASMA règle d'un panneau (barre ou dock).
#[derive(Debug, Clone, PartialEq)]
pub struct PanelLook {
    pub anchor: Anchor,
    pub anchor_gap: bool,
    pub expand_to_edges: bool,
    pub autohide: AutoHide,
    pub background: Background,
    pub opacity: f32,
    pub border_radius: u32,
    pub margin: u16,
}

/// Les applets de la barre : centre, puis ailes gauche et droite.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plugins {
    pub center: Vec<String>,
    pub left: Vec<String>,
    pub right: Vec<String>,
}

/// Plan complet : barre, dock (absent : retiré des panneaux), applets de la barre (absents :
/// applets actuels introuvables, ils ne sont pas écrits).
#[derive(Debug, Clone, PartialEq)]
pub struct PanelPlan {
    pub panel: PanelLook,
    pub dock: Option<PanelLook>,
    pub plugins: Option<Plugins>,
}

fn rgb(c: Rgba) -> [f32; 3] {
    let [r, g, b, _] = c.to_f32();
    [r, g, b]
}

/// Barre et dock pour `look`, à partir des applets actuels de la barre.
/// Plan d'après le style et les applets actuels. Sans applets connus (`None` : ni réglage de
/// l'utilisateur ni réglage livré avec COSMIC), la liste des applets n'est pas touchée : l'écrire
/// vide retirerait tous les applets de la barre.
pub fn plan(look: &Look, current: Option<&Plugins>) -> PanelPlan {
    let t = &look.tokens;
    let (background, opacity) = match t.bar_look {
        BarLook::Solid | BarLook::Module => (Background::ThemeDefault, 1.0),
        BarLook::Clear => (Background::ThemeDefault, 0.0),
        BarLook::Glass => (Background::ThemeDefault, 0.55),
        BarLook::Color => (
            Background::Color(rgb(look.state_color.unwrap_or(t.background))),
            1.0,
        ),
    };
    let bar = |anchor| PanelLook {
        anchor,
        anchor_gap: false,
        expand_to_edges: true,
        autohide: AutoHide::Never,
        background,
        opacity,
        border_radius: 0,
        margin: 0,
    };
    let floating_dock = |anchor| PanelLook {
        anchor,
        anchor_gap: true,
        expand_to_edges: false,
        autohide: AutoHide::OnOverlap,
        background: Background::ThemeDefault,
        opacity: if t.blur { 0.55 } else { 0.8 },
        border_radius: 160,
        margin: 4,
    };
    let (panel, dock) = match look.bar {
        BarLayout::TopAndDock => (bar(Anchor::Top), Some(floating_dock(Anchor::Bottom))),
        BarLayout::SingleBottom => (bar(Anchor::Bottom), None),
        BarLayout::Island => (
            PanelLook {
                anchor_gap: true,
                expand_to_edges: false,
                border_radius: 160,
                margin: 6,
                ..bar(Anchor::Top)
            },
            Some(floating_dock(Anchor::Bottom)),
        ),
        BarLayout::SideDock => (bar(Anchor::Top), Some(floating_dock(Anchor::Left))),
        BarLayout::Hidden => (
            PanelLook {
                autohide: AutoHide::Always,
                ..bar(Anchor::Top)
            },
            Some(PanelLook {
                autohide: AutoHide::Always,
                ..floating_dock(Anchor::Bottom)
            }),
        ),
    };
    PanelPlan {
        panel,
        dock,
        plugins: current.map(|c| plugins(look, c)),
    }
}

/// Applets de la barre pour ce style : la liste des apps au centre avec BA2 seulement (retirée
/// en quittant BA2), la pastille d'état (SS1) au début de l'aile droite si elle est choisie.
fn plugins(look: &Look, current: &Plugins) -> Plugins {
    let mut plugins = current.clone();
    if look.bar == BarLayout::SingleBottom {
        if !plugins.center.iter().any(|p| p == APP_LIST) {
            plugins.center.insert(0, APP_LIST.to_string());
        }
    } else {
        plugins.center.retain(|p| p != APP_LIST);
    }
    let pill = look.signals.contains(&StateSignal::Pill);
    let has = |p: &Plugins| {
        p.center
            .iter()
            .chain(&p.left)
            .chain(&p.right)
            .any(|x| x == STATE_APPLET)
    };
    if pill && !has(&plugins) {
        plugins.right.insert(0, STATE_APPLET.to_string());
    } else if !pill {
        for side in [&mut plugins.center, &mut plugins.left, &mut plugins.right] {
            side.retain(|x| x != STATE_APPLET);
        }
    }
    plugins
}

fn config(config_home: &Path, id: &str) -> Result<Config, String> {
    Config::with_custom_path(id, 1, config_home.to_path_buf()).map_err(|e| format!("{id} : {e}"))
}

/// Valeur de l'utilisateur, sinon celle livrée avec COSMIC (`/usr/share/cosmic`).
fn get<T: serde::de::DeserializeOwned>(config_home: &Path, id: &str, key: &str) -> Option<T> {
    config(config_home, id)
        .ok()
        .and_then(|c| c.get_local(key).ok())
        .or_else(|| Config::system(id, 1).ok().and_then(|c| c.get(key).ok()))
}

/// Applets actuels de la barre, s'ils sont connus.
pub fn current_plugins(config_home: &Path) -> Option<Plugins> {
    plugins_from(
        get(config_home, PANEL, "plugins_center").flatten(),
        get(config_home, PANEL, "plugins_wings").flatten(),
    )
}

/// Applets lus : il faut le centre et les ailes, sinon on ne sait pas ce qu'il y a.
fn plugins_from(
    center: Option<Vec<String>>,
    wings: Option<(Vec<String>, Vec<String>)>,
) -> Option<Plugins> {
    let (center, (left, right)) = (center?, wings?);
    Some(Plugins {
        center,
        left,
        right,
    })
}

fn write_look(c: &Config, id: &str, l: &PanelLook) -> Result<(), String> {
    let e = |k: &str, err: cosmic_config::Error| format!("{id}/{k} : {err}");
    c.set("anchor", l.anchor).map_err(|x| e("anchor", x))?;
    c.set("anchor_gap", l.anchor_gap)
        .map_err(|x| e("anchor_gap", x))?;
    c.set("expand_to_edges", l.expand_to_edges)
        .map_err(|x| e("expand_to_edges", x))?;
    c.set("autohide", l.autohide)
        .map_err(|x| e("autohide", x))?;
    c.set("background", l.background)
        .map_err(|x| e("background", x))?;
    c.set("opacity", l.opacity).map_err(|x| e("opacity", x))?;
    c.set("border_radius", l.border_radius)
        .map_err(|x| e("border_radius", x))?;
    c.set("margin", l.margin).map_err(|x| e("margin", x))?;
    Ok(())
}

/// Écrit le plan dans les réglages de cosmic-panel, qui les relit seul.
pub fn write(plan: &PanelPlan, config_home: &Path) -> Result<(), String> {
    let panel = config(config_home, PANEL)?;
    write_look(&panel, PANEL, &plan.panel)?;
    if let Some(p) = &plan.plugins {
        panel
            .set("plugins_center", Some(p.center.clone()))
            .map_err(|e| format!("{PANEL}/plugins_center : {e}"))?;
        panel
            .set("plugins_wings", Some((p.left.clone(), p.right.clone())))
            .map_err(|e| format!("{PANEL}/plugins_wings : {e}"))?;
    }
    let mut entries = vec!["Panel".to_string()];
    if let Some(dock) = &plan.dock {
        write_look(&config(config_home, DOCK)?, DOCK, dock)?;
        entries.push("Dock".into());
    }
    config(config_home, PANELS)?
        .set("entries", entries)
        .map_err(|e| format!("{PANELS}/entries : {e}"))
}

/// Sauvegarde les réglages de l'utilisateur (une seule fois), puis met barre et dock au style.
pub fn apply(look: &Look, config_home: &Path, backup: &Path) -> Result<PanelPlan, String> {
    crate::snapshot::save(
        &config_home.join("cosmic"),
        backup,
        &crate::snapshot::COSMIC_IDS,
    )?;
    let p = plan(look, current_plugins(config_home).as_ref());
    write(&p, config_home)?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use phasma_core::style::{LauncherStyle, StyleSettings};

    fn look(style: LauncherStyle, bar: Option<BarLayout>) -> Look {
        StyleSettings {
            style,
            bar,
            ..StyleSettings::default()
        }
        .look()
    }

    fn cosmic_plugins() -> Plugins {
        Plugins {
            center: vec!["com.system76.CosmicAppletTime".into()],
            left: vec!["com.system76.CosmicAppletWorkspaces".into()],
            right: vec!["com.system76.CosmicAppletPower".into()],
        }
    }

    #[test]
    fn each_bar_layout() {
        let p = plan(&look(LauncherStyle::Matrix, None), Some(&cosmic_plugins()));
        assert_eq!(p.panel.anchor, Anchor::Top);
        assert!(p.panel.expand_to_edges);
        assert_eq!(p.dock.as_ref().unwrap().anchor, Anchor::Bottom);
        assert_eq!(p.panel.opacity, 1.0, "D1 : barre pleine");

        // D2 : barre transparente.
        let p = plan(&look(LauncherStyle::Strata, None), Some(&cosmic_plugins()));
        assert_eq!(p.panel.opacity, 0.0);

        // BA2 : une seule barre en bas, les apps épinglées dedans, plus de dock.
        let p = plan(
            &look(LauncherStyle::Strata, Some(BarLayout::SingleBottom)),
            Some(&cosmic_plugins()),
        );
        assert_eq!(p.panel.anchor, Anchor::Bottom);
        assert!(p.dock.is_none());
        assert_eq!(p.plugins.as_ref().unwrap().center[0], APP_LIST);

        // BA3 (D3) : îlot flottant arrondi.
        let p = plan(&look(LauncherStyle::Spectre, None), Some(&cosmic_plugins()));
        assert!(!p.panel.expand_to_edges && p.panel.anchor_gap);
        assert_eq!(p.panel.border_radius, 160);

        let p = plan(
            &look(LauncherStyle::Strata, Some(BarLayout::SideDock)),
            Some(&cosmic_plugins()),
        );
        assert_eq!(p.dock.unwrap().anchor, Anchor::Left);

        let p = plan(
            &look(LauncherStyle::Strata, Some(BarLayout::Hidden)),
            Some(&cosmic_plugins()),
        );
        assert_eq!(p.panel.autohide, AutoHide::Always);
        assert_eq!(p.dock.unwrap().autohide, AutoHide::Always);
    }

    #[test]
    fn leaving_single_bar_takes_the_app_list_back() {
        let ba2 = plan(
            &look(LauncherStyle::Strata, Some(BarLayout::SingleBottom)),
            Some(&cosmic_plugins()),
        );
        let back = plan(&look(LauncherStyle::Matrix, None), ba2.plugins.as_ref());
        let center = back.plugins.unwrap().center;
        assert!(!center.iter().any(|p| p == APP_LIST), "{center:?}");
    }

    #[test]
    fn index_bar_takes_the_state_color() {
        let mut l = look(LauncherStyle::Index, None);
        assert_eq!(l.bar, BarLayout::SingleBottom);
        assert_eq!(
            plan(&l, None).panel.background,
            Background::Color(rgb(Rgba::rgb(0x1238FF)))
        );
        l.state_color = Some(Rgba::rgb(0xE5302A));
        assert_eq!(
            plan(&l, None).panel.background,
            Background::Color(rgb(Rgba::rgb(0xE5302A)))
        );
    }

    #[test]
    fn state_pill_is_added_once_and_removed_when_not_chosen() {
        let l = look(LauncherStyle::Strata, None);
        let p = plan(&l, Some(&cosmic_plugins()));
        let plugins = p.plugins.clone().unwrap();
        assert_eq!(plugins.right[0], STATE_APPLET);
        assert_eq!(plugins.left, cosmic_plugins().left, "le reste ne bouge pas");
        let again = plan(&l, Some(&plugins));
        assert_eq!(again.plugins, p.plugins, "pas de doublon");
        let mut no_pill = l.clone();
        no_pill.signals.clear();
        assert_eq!(
            plan(&no_pill, Some(&plugins)).plugins,
            Some(cosmic_plugins())
        );
    }

    #[test]
    fn write_uses_cosmic_panel_values() {
        let root = std::env::temp_dir().join(format!("phasma-panel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("config");
        let p = plan(
            &look(LauncherStyle::Strata, Some(BarLayout::SingleBottom)),
            Some(&cosmic_plugins()),
        );
        write(&p, &home).unwrap();
        let read = |id: &str, key: &str| {
            std::fs::read_to_string(home.join(format!("cosmic/{id}/v1/{key}"))).unwrap()
        };
        assert_eq!(read(PANEL, "anchor").trim(), "Bottom");
        assert_eq!(read(PANEL, "autohide").trim(), "Never");
        assert_eq!(read(PANEL, "background").trim(), "ThemeDefault");
        assert!(read(PANELS, "entries").contains("\"Panel\""));
        assert!(!read(PANELS, "entries").contains("Dock"));
        assert_eq!(current_plugins(&home), p.plugins, "relu tel qu'écrit");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn unknown_applets_are_left_alone() {
        // Ni centre ni ailes (ou l'un des deux seulement) : on ne sait pas, rien n'est écrit.
        assert_eq!(plugins_from(None, None), None);
        assert_eq!(plugins_from(Some(vec![]), None), None);
        assert_eq!(plugins_from(None, Some((vec![], vec![]))), None);
        let root = std::env::temp_dir().join(format!("phasma-panel-vide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("config");
        let p = plan(&look(LauncherStyle::Strata, None), None);
        assert_eq!(p.plugins, None);
        write(&p, &home).unwrap();
        let dir = home.join(format!("cosmic/{PANEL}/v1"));
        assert!(dir.join("anchor").exists(), "la barre est réglée");
        assert!(
            !dir.join("plugins_center").exists(),
            "ses applets ne sont pas écrasés"
        );
        assert!(!dir.join("plugins_wings").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
