//! Touche Super (LNX-74) : l'action « lanceur » de COSMIC lance le lanceur PHASMA. Seule cette
//! action est écrite dans les raccourcis de l'utilisateur (`system_actions`, que COSMIC fusionne
//! avec ceux du système) ; le fichier d'avant est gardé et remis en partant.

use std::collections::BTreeMap;
use std::path::Path;

use cosmic_config::{Config, ConfigGet, ConfigSet};
use cosmic_settings_config::shortcuts::action::System;

pub const ID: &str = "com.system76.CosmicSettings.Shortcuts";
const KEY: &str = "system_actions";
/// Commande lancée par Super : montre ou cache le lanceur de l'accueil PHASMA, ou lance celui de
/// COSMIC si l'accueil ne tourne pas.
pub const COMMAND: &str = "phasma-shell launcher";
const ABSENT: &str = "absent";

fn at(p: &Path, e: &dyn std::fmt::Display) -> String {
    format!("{} : {e}", p.display())
}

fn file(config_home: &Path) -> std::path::PathBuf {
    config_home.join("cosmic").join(ID).join("v1").join(KEY)
}

/// Met le lanceur PHASMA sur l'action « lanceur » de COSMIC, en gardant les autres actions de
/// l'utilisateur. Le fichier d'avant est gardé dans `backup` la première fois.
pub fn apply(config_home: &Path, backup: &Path) -> Result<(), String> {
    let path = file(config_home);
    let config = Config::with_custom_path(ID, 1, config_home.to_path_buf())
        .map_err(|e| format!("{ID} : {e}"))?;
    let mut actions: BTreeMap<System, String> = if path.is_file() {
        // Fichier de l'utilisateur illisible : on n'écrit rien par-dessus.
        config.get_local(KEY).map_err(|e| {
            format!(
                "{} illisible, raccourcis laissés tels quels : {e}",
                path.display()
            )
        })?
    } else {
        BTreeMap::new()
    };
    if actions.get(&System::Launcher).map(String::as_str) == Some(COMMAND) {
        return Ok(());
    }
    if !backup.exists() {
        std::fs::create_dir_all(backup).map_err(|e| at(backup, &e))?;
        if path.is_file() {
            std::fs::copy(&path, backup.join(KEY)).map_err(|e| at(&path, &e))?;
        } else {
            std::fs::write(backup.join(ABSENT), "").map_err(|e| at(backup, &e))?;
        }
    }
    actions.insert(System::Launcher, COMMAND.into());
    config
        .set(KEY, actions)
        .map_err(|e| format!("{ID}/{KEY} : {e}"))
}

/// Remet les raccourcis d'avant PHASMA. Renvoie vrai si quelque chose a été remis.
pub fn restore(config_home: &Path, backup: &Path) -> Result<bool, String> {
    if !backup.exists() {
        return Ok(false);
    }
    let path = file(config_home);
    if backup.join(ABSENT).exists() {
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| at(&path, &e))?;
        }
    } else {
        std::fs::copy(backup.join(KEY), &path).map_err(|e| at(&path, &e))?;
    }
    std::fs::remove_dir_all(backup).map_err(|e| at(backup, &e))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(home: &Path) -> BTreeMap<System, String> {
        Config::with_custom_path(ID, 1, home.to_path_buf())
            .unwrap()
            .get_local(KEY)
            .unwrap()
    }

    #[test]
    fn super_opens_phasma_and_user_actions_are_kept() {
        let root = std::env::temp_dir().join(format!("phasma-raccourcis-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (home, backup) = (root.join("config"), root.join("state/raccourcis-avant"));
        let dir = home.join("cosmic").join(ID).join("v1");
        std::fs::create_dir_all(&dir).unwrap();
        let before = "{\n    Terminal: \"kitty\",\n}";
        std::fs::write(dir.join(KEY), before).unwrap();

        apply(&home, &backup).unwrap();
        let now = read(&home);
        assert_eq!(
            now.get(&System::Launcher).map(String::as_str),
            Some(COMMAND)
        );
        assert_eq!(
            now.get(&System::Terminal).map(String::as_str),
            Some("kitty")
        );
        apply(&home, &backup).unwrap();
        assert!(restore(&home, &backup).unwrap());
        assert_eq!(std::fs::read_to_string(dir.join(KEY)).unwrap(), before);
        assert!(!restore(&home, &backup).unwrap());

        // Sans fichier avant : retiré en partant.
        std::fs::remove_file(dir.join(KEY)).unwrap();
        apply(&home, &backup).unwrap();
        assert_eq!(read(&home).len(), 1);
        assert!(restore(&home, &backup).unwrap());
        assert!(!dir.join(KEY).exists());

        // Fichier illisible : refus, rien d'écrit.
        std::fs::write(dir.join(KEY), "{ PasUneAction: 3 }").unwrap();
        assert!(apply(&home, &backup).is_err());
        assert!(!backup.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
