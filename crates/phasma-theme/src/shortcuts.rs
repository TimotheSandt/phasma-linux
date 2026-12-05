//! Raccourcis de COSMIC pris par PHASMA :
//! - Super seul (LNX-74) : l'action « lanceur » de COSMIC lance le lanceur PHASMA
//!   (`system_actions`, que COSMIC fusionne avec celles du système) ;
//! - Super + W (LNX-75) : le tableau de bord des widgets WD4 (`custom`, les raccourcis de
//!   l'utilisateur, qui passent devant ceux du système : Super + W y montre les espaces de
//!   travail). Retiré quand le tableau de bord est désactivé.
//!
//! Seules ces entrées sont écrites, les autres de l'utilisateur sont gardées. Les fichiers
//! d'avant sont gardés la première fois et remis en partant.

use std::collections::BTreeMap;
use std::path::Path;

use cosmic_config::{Config, ConfigGet, ConfigSet};
use cosmic_settings_config::shortcuts::action::System;
use cosmic_settings_config::shortcuts::{Action, Binding, Shortcuts};

pub const ID: &str = "com.system76.CosmicSettings.Shortcuts";
const ACTIONS: &str = "system_actions";
const CUSTOM: &str = "custom";
/// Commande lancée par Super : montre ou cache le lanceur de l'accueil PHASMA, ou lance celui de
/// COSMIC si l'accueil ne tourne pas.
pub const COMMAND: &str = "phasma-shell launcher";
/// Touche du tableau de bord (choix du rapport de DA, Q-06).
pub const DASHBOARD_KEY: &str = "Super+w";
/// Commande du tableau de bord : le montre ou le cache.
pub const DASHBOARD_COMMAND: &str = "phasma-shell dashboard";

fn at(p: &Path, e: &dyn std::fmt::Display) -> String {
    format!("{} : {e}", p.display())
}

fn file(config_home: &Path, key: &str) -> std::path::PathBuf {
    config_home.join("cosmic").join(ID).join("v1").join(key)
}

/// Marque « ce fichier n'existait pas » dans la sauvegarde.
fn absent(key: &str) -> String {
    format!("absent-{key}")
}

fn dashboard_binding() -> Binding {
    Binding::from_str_partial(DASHBOARD_KEY).expect("touche du tableau de bord valide")
}

/// Lit un fichier de l'utilisateur ; vide s'il n'existe pas ; erreur s'il est illisible (on
/// n'écrit alors rien par-dessus).
fn read<T: Default + serde::de::DeserializeOwned>(
    config: &Config,
    config_home: &Path,
    key: &str,
) -> Result<T, String> {
    let path = file(config_home, key);
    if !path.is_file() {
        return Ok(T::default());
    }
    config.get_local(key).map_err(|e| {
        format!(
            "{} illisible, raccourcis laissés tels quels : {e}",
            path.display()
        )
    })
}

/// Garde le fichier `key` d'avant PHASMA dans `backup`, une seule fois.
fn save_before(config_home: &Path, backup: &Path, key: &str) -> Result<(), String> {
    if backup.join(key).exists() || backup.join(absent(key)).exists() {
        return Ok(());
    }
    std::fs::create_dir_all(backup).map_err(|e| at(backup, &e))?;
    let path = file(config_home, key);
    if path.is_file() {
        std::fs::copy(&path, backup.join(key)).map_err(|e| at(&path, &e))?;
    } else {
        std::fs::write(backup.join(absent(key)), "").map_err(|e| at(backup, &e))?;
    }
    Ok(())
}

/// Met le lanceur PHASMA sur l'action « lanceur » de COSMIC et, si `dashboard`, le tableau de
/// bord sur Super + W, en gardant le reste des raccourcis de l'utilisateur.
pub fn apply(config_home: &Path, backup: &Path, dashboard: bool) -> Result<(), String> {
    let config = Config::with_custom_path(ID, 1, config_home.to_path_buf())
        .map_err(|e| format!("{ID} : {e}"))?;
    // Les deux fichiers sont lus avant d'écrire quoi que ce soit.
    let mut actions: BTreeMap<System, String> = read(&config, config_home, ACTIONS)?;
    let mut custom: Shortcuts = read(&config, config_home, CUSTOM)?;

    if actions.get(&System::Launcher).map(String::as_str) != Some(COMMAND) {
        save_before(config_home, backup, ACTIONS)?;
        actions.insert(System::Launcher, COMMAND.into());
        config
            .set(ACTIONS, actions)
            .map_err(|e| format!("{ID}/{ACTIONS} : {e}"))?;
    }

    let key = dashboard_binding();
    let ours = Action::Spawn(DASHBOARD_COMMAND.into());
    let has = custom.0.get(&key) == Some(&ours);
    if dashboard != has {
        save_before(config_home, backup, CUSTOM)?;
        if dashboard {
            custom.0.insert(key, ours);
        } else {
            custom.0.remove(&key);
        }
        config
            .set(CUSTOM, custom)
            .map_err(|e| format!("{ID}/{CUSTOM} : {e}"))?;
    }
    Ok(())
}

/// Remet les raccourcis d'avant PHASMA. Renvoie vrai si quelque chose a été remis.
pub fn restore(config_home: &Path, backup: &Path) -> Result<bool, String> {
    if !backup.exists() {
        return Ok(false);
    }
    for key in [ACTIONS, CUSTOM] {
        let path = file(config_home, key);
        if backup.join(absent(key)).exists() {
            if path.exists() {
                std::fs::remove_file(&path).map_err(|e| at(&path, &e))?;
            }
        } else if backup.join(key).exists() {
            std::fs::copy(backup.join(key), &path).map_err(|e| at(&path, &e))?;
        }
    }
    std::fs::remove_dir_all(backup).map_err(|e| at(backup, &e))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(home: &Path) -> Config {
        Config::with_custom_path(ID, 1, home.to_path_buf()).unwrap()
    }

    fn actions(home: &Path) -> BTreeMap<System, String> {
        config(home).get_local(ACTIONS).unwrap()
    }

    fn custom(home: &Path) -> Shortcuts {
        config(home).get_local(CUSTOM).unwrap()
    }

    fn root(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("phasma-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    #[test]
    fn super_opens_phasma_and_user_actions_are_kept() {
        let root = root("raccourcis");
        let (home, backup) = (root.join("config"), root.join("state/raccourcis-avant"));
        let dir = home.join("cosmic").join(ID).join("v1");
        std::fs::create_dir_all(&dir).unwrap();
        let before = "{\n    Terminal: \"kitty\",\n}";
        std::fs::write(dir.join(ACTIONS), before).unwrap();

        apply(&home, &backup, false).unwrap();
        let now = actions(&home);
        assert_eq!(
            now.get(&System::Launcher).map(String::as_str),
            Some(COMMAND)
        );
        assert_eq!(
            now.get(&System::Terminal).map(String::as_str),
            Some("kitty")
        );
        assert!(!dir.join(CUSTOM).exists(), "sans tableau de bord, rien");
        apply(&home, &backup, false).unwrap();
        assert!(restore(&home, &backup).unwrap());
        assert_eq!(std::fs::read_to_string(dir.join(ACTIONS)).unwrap(), before);
        assert!(!restore(&home, &backup).unwrap());

        // Sans fichier avant : retiré en partant.
        std::fs::remove_file(dir.join(ACTIONS)).unwrap();
        apply(&home, &backup, false).unwrap();
        assert_eq!(actions(&home).len(), 1);
        assert!(restore(&home, &backup).unwrap());
        assert!(!dir.join(ACTIONS).exists());

        // Fichier illisible : refus, rien d'écrit.
        std::fs::write(dir.join(ACTIONS), "{ PasUneAction: 3 }").unwrap();
        assert!(apply(&home, &backup, true).is_err());
        assert!(!backup.exists());
        assert!(!dir.join(CUSTOM).exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn super_w_shows_the_dashboard_and_custom_keys_are_kept() {
        let root = root("tableau");
        let (home, backup) = (root.join("config"), root.join("state/raccourcis-avant"));
        let dir = home.join("cosmic").join(ID).join("v1");
        std::fs::create_dir_all(&dir).unwrap();
        let before = "{\n    (modifiers: [Super], key: \"e\"): System(HomeFolder),\n}";
        std::fs::write(dir.join(CUSTOM), before).unwrap();

        apply(&home, &backup, true).unwrap();
        let now = custom(&home);
        assert_eq!(
            now.0.get(&dashboard_binding()),
            Some(&Action::Spawn(DASHBOARD_COMMAND.into()))
        );
        assert_eq!(
            now.0.get(&Binding::from_str_partial("Super+e").unwrap()),
            Some(&Action::System(System::HomeFolder))
        );
        // Tableau de bord désactivé : Super + W rendu à COSMIC, le reste gardé.
        apply(&home, &backup, false).unwrap();
        let now = custom(&home);
        assert_eq!(now.0.get(&dashboard_binding()), None);
        assert_eq!(now.0.len(), 1);
        apply(&home, &backup, true).unwrap();
        assert!(restore(&home, &backup).unwrap());
        assert_eq!(std::fs::read_to_string(dir.join(CUSTOM)).unwrap(), before);
        assert!(!dir.join(ACTIONS).exists(), "absent avant, absent après");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
