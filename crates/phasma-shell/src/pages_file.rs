//! Fichier des pages d'accueil (LNX-32) : `$XDG_CONFIG_HOME/phasma/pages.toml`
//! (sinon `~/.config/phasma/pages.toml`). Absent : première installation (`Home::first_run`).
//! Invalide : signalé, puis on repart de la première installation. Le fichier n'est pas écrasé
//! tant que l'utilisateur ne modifie rien ; à la première modification, il est d'abord gardé
//! sous `pages.toml.invalide` (`keep_invalid`).

use std::path::{Path, PathBuf};

use phasma_core::pages::Home;

pub fn user_file(xdg_config_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    match (
        xdg_config_home.filter(|v| !v.is_empty()),
        home.filter(|v| !v.is_empty()),
    ) {
        (Some(xdg), _) => Some(PathBuf::from(xdg).join("phasma/pages.toml")),
        (None, Some(home)) => Some(PathBuf::from(home).join(".config/phasma/pages.toml")),
        (None, None) => None,
    }
}

pub fn session_file() -> Option<PathBuf> {
    let var = |k: &str| std::env::var(k).ok();
    user_file(var("XDG_CONFIG_HOME").as_deref(), var("HOME").as_deref())
}

pub fn from_toml(text: &str) -> Result<Home, String> {
    toml::from_str::<Home>(text)
        .map(Home::normalized)
        .map_err(|e| e.message().to_string())
}

pub fn to_toml(home: &Home) -> String {
    let body = toml::to_string(home).expect("des pages se sérialisent toujours");
    format!(
        "# Pages d'accueil PHASMA : une section [[page]] par page, `apps` = identifiants des\n\
         # fichiers .desktop (voir `phasma-shell apps`). `home` = page d'ouverture, 0 = première.\n{body}"
    )
}

/// Pages lues depuis `file`, ou celles de la première installation. Le second élément est un
/// avertissement à afficher (fichier illisible ou invalide).
pub fn load<'a>(
    file: Option<&Path>,
    installed: impl IntoIterator<Item = &'a str>,
) -> (Home, Option<String>) {
    let Some(file) = file else {
        return (Home::first_run(installed), None);
    };
    match std::fs::read_to_string(file) {
        Ok(text) => match from_toml(&text) {
            Ok(h) => (h, None),
            Err(e) => (
                Home::first_run(installed),
                Some(format!("{} ignoré : {e}", file.display())),
            ),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Home::first_run(installed), None),
        Err(e) => (
            Home::first_run(installed),
            Some(format!("{} ignoré : {e}", file.display())),
        ),
    }
}

/// Met de côté un fichier invalide (`pages.toml` → `pages.toml.invalide`) avant d'en écrire
/// un nouveau : l'utilisateur peut récupérer ce qu'il avait écrit à la main. Renvoie le chemin
/// de la copie.
pub fn keep_invalid(file: &Path) -> Result<Option<PathBuf>, String> {
    if !file.exists() {
        return Ok(None);
    }
    let kept = file.with_extension("toml.invalide");
    std::fs::rename(file, &kept).map_err(|e| format!("{} : {e}", file.display()))?;
    Ok(Some(kept))
}

/// Écrit les pages (fichier temporaire puis renommage : jamais de fichier tronqué).
pub fn save(file: &Path, home: &Home) -> Result<(), String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{} : {e}", p.display());
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| at(dir, &e))?;
    }
    let tmp = file.with_extension(format!("toml.{}.tmp", std::process::id()));
    std::fs::write(&tmp, to_toml(home)).map_err(|e| at(&tmp, &e))?;
    std::fs::rename(&tmp, file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        at(file, &e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use phasma_core::pages::Page;

    #[test]
    fn round_trip_and_readable_format() {
        let home = Home {
            paged: true,
            home: 1,
            pages: vec![
                Page {
                    name: Some("Travail".into()),
                    apps: vec!["org.mozilla.firefox".into()],
                    widgets: vec![],
                    spots: Default::default(),
                },
                Page {
                    name: None,
                    apps: vec!["com.system76.CosmicTerm".into(), "gimp".into()],
                    widgets: vec![],
                    spots: Default::default(),
                },
            ],
        };
        let text = to_toml(&home);
        assert!(text.contains("[[page]]"), "{text}");
        assert_eq!(from_toml(&text).unwrap(), home);
    }

    #[test]
    fn hand_written_file() {
        let h = from_toml(
            "[[page]]\napps = [\"a\", \"a\"]\n[[page]]\nname = \"Jeux\"\napps = [\"steam\"]\n",
        )
        .unwrap();
        assert_eq!(h.home, 0);
        assert_eq!(h.pages[0].apps, ["a"]);
        assert_eq!(h.pages[1].name.as_deref(), Some("Jeux"));
        assert!(from_toml("[[page]]\napp = []\n").is_err(), "clé inconnue");
    }

    #[test]
    fn missing_or_broken_file_falls_back_to_first_run() {
        let dir = std::env::temp_dir().join(format!("phasma-pages-{}", std::process::id()));
        let file = dir.join("phasma/pages.toml");
        let (h, warn) = load(Some(&file), ["firefox"]);
        assert_eq!(h.pages[0].apps, ["firefox"]);
        assert!(warn.is_none());
        save(&file, &Home::default()).unwrap();
        assert_eq!(load(Some(&file), ["firefox"]).0, Home::default());
        std::fs::write(&file, "pas du toml [").unwrap();
        let (h, warn) = load(Some(&file), ["firefox"]);
        assert_eq!(h.pages[0].apps, ["firefox"]);
        assert!(warn.unwrap().contains("ignoré"));
        // Première modification : l'ancien fichier est gardé à côté, puis le nouveau écrit.
        let kept = keep_invalid(&file).unwrap().unwrap();
        save(&file, &h).unwrap();
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "pas du toml [");
        assert_eq!(load(Some(&file), ["firefox"]).0, h);
        assert_eq!(
            user_file(None, Some("/home/t")),
            Some(PathBuf::from("/home/t/.config/phasma/pages.toml"))
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
