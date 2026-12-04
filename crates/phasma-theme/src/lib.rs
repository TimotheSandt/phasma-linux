//! Le style PHASMA appliqué à COSMIC (LNX-71, LNX-72) : on écrit les réglages que COSMIC sait
//! lire (thème clair ou sombre, accent, arrondis, verre, liseré de la fenêtre active, fond des
//! apps, police ; place et aspect de la barre et du dock ; curseurs ; touche Super), exactement comme le font
//! `cosmic-settings` et `cosmic-panel`, sans modifier COSMIC (Q-07).
//!
//! Avant la première écriture, les réglages de l'utilisateur sont copiés tels quels
//! ([`snapshot`]) ; `restore` les remet à l'identique.

pub mod cursor;
pub mod panel;
pub mod shortcuts;
pub mod snapshot;
pub mod theme;

use std::path::{Path, PathBuf};

/// Dossier de réglages de l'utilisateur (`$XDG_CONFIG_HOME`, sinon `~/.config`), d'après les
/// variables données.
pub fn config_home_for(xdg_config_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    match (
        xdg_config_home.filter(|v| !v.is_empty()),
        home.filter(|v| !v.is_empty()),
    ) {
        (Some(x), _) => Some(PathBuf::from(x)),
        (None, Some(h)) => Some(Path::new(h).join(".config")),
        (None, None) => None,
    }
}

pub fn config_home() -> Option<PathBuf> {
    let var = |k: &str| std::env::var(k).ok();
    config_home_for(var("XDG_CONFIG_HOME").as_deref(), var("HOME").as_deref())
}

/// Dossier où sont gardés les réglages de COSMIC d'avant PHASMA
/// (`$XDG_STATE_HOME/phasma/cosmic-avant`).
pub fn backup_dir_for(xdg_state_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    match (
        xdg_state_home.filter(|v| !v.is_empty()),
        home.filter(|v| !v.is_empty()),
    ) {
        (Some(x), _) => Some(Path::new(x).join("phasma/cosmic-avant")),
        (None, Some(h)) => Some(Path::new(h).join(".local/state/phasma/cosmic-avant")),
        (None, None) => None,
    }
}

pub fn backup_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var(k).ok();
    backup_dir_for(var("XDG_STATE_HOME").as_deref(), var("HOME").as_deref())
}

/// Met COSMIC au style `look` si `enabled`, sinon lui rend les réglages d'avant PHASMA.
/// Renvoie ce qui a été fait, en une ligne.
pub fn sync(look: &phasma_core::style::Look, enabled: bool) -> Result<String, String> {
    // Un seul à la fois : l'accueil lance chaque mise au style dans un fil, et deux changements
    // rapprochés écrivaient en même temps le thème de curseurs (même dossier temporaire).
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let home =
        config_home().ok_or("dossier de réglages introuvable (ni XDG_CONFIG_HOME ni HOME)")?;
    let backup = backup_dir().ok_or("dossier d'état introuvable (ni XDG_STATE_HOME ni HOME)")?;
    let icons =
        cursor::icons_dir().ok_or("dossier des icônes introuvable (ni XDG_DATA_HOME ni HOME)")?;
    let cursor_backup = backup.with_file_name("curseur-avant");
    let keys_backup = backup.with_file_name("raccourcis-avant");
    if enabled {
        let a = theme::apply(look, &home, &backup)?;
        let p = panel::apply(look, &home, &backup)?;
        cursor::write_theme(&icons, look.cursor, look.accent)?;
        cursor::point_default(&icons, &cursor_backup)?;
        shortcuts::apply(&home, &keys_backup, look.dashboard)?;
        let cursor_note = cursor::session_override(std::env::var("XCURSOR_THEME").ok().as_deref())
            .map(|t| format!(" ; XCURSOR_THEME={t} passe avant"))
            .unwrap_or_default();
        Ok(format!(
            "COSMIC : thème {} au style {}, accent {}, barre {} ({}), curseurs {}{cursor_note}, Super ouvre le lanceur PHASMA {}{}{}",
            if a.light { "clair" } else { "sombre" },
            look.tokens.style.label(),
            a.accent,
            look.bar.code(),
            if p.dock.is_some() {
                "avec dock"
            } else {
                "sans dock"
            },
            look.cursor.code(),
            look.launcher.code(),
            if look.dashboard {
                ", Super + W le tableau de bord WD4"
            } else {
                ""
            },
            if a.saved {
                format!(" (réglages d'avant gardés dans {})", backup.display())
            } else {
                String::new()
            }
        ))
    } else if shortcuts::restore(&home, &keys_backup)?
        | cursor::restore(&icons, &cursor_backup)?
        | theme::restore(&home, &backup)?
    {
        Ok("COSMIC : réglages d'avant PHASMA remis".into())
    } else {
        Ok("COSMIC : rien à remettre".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_follow_xdg() {
        assert_eq!(config_home_for(Some("/x"), Some("/h")), Some("/x".into()));
        assert_eq!(
            config_home_for(Some(""), Some("/h")),
            Some("/h/.config".into())
        );
        assert_eq!(
            backup_dir_for(None, Some("/h")),
            Some("/h/.local/state/phasma/cosmic-avant".into())
        );
        assert_eq!(backup_dir_for(None, None), None);
    }
}
