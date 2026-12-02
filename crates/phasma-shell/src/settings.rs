//! Réglages du fond parallax (LNX-22) : quelle image, combien de couches.
//!
//! Fichiers lus dans l'ordre, le premier présent gagne :
//! 1. `$XDG_CONFIG_HOME/phasma/wallpaper.toml` (sinon `~/.config/phasma/wallpaper.toml`),
//!    écrit par `phasma-shell wallpaper-set` ;
//! 2. `/usr/share/phasma/wallpaper.toml`, livré avec l'image système.
//!
//! Un fichier présent mais invalide est signalé puis ignoré : le fond doit quand même s'afficher
//! à l'ouverture de session. Sans image choisie, on prend la première image des dossiers de
//! fonds du système (ceux de COSMIC d'abord).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Fichier de réglages livré avec l'image système.
pub const VENDOR_FILE: &str = "/usr/share/phasma/wallpaper.toml";

/// Dossiers où chercher une image quand aucune n'est choisie.
pub const SYSTEM_BACKGROUNDS: [&str; 2] =
    ["/usr/share/backgrounds/cosmic", "/usr/share/backgrounds"];

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct WallpaperSettings {
    /// Image du fond. Un chemin relatif part du dossier du fichier de réglages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<PathBuf>,
    /// Nombre de couches de profondeur (2 à 8).
    pub layers: usize,
    /// Fondu des bords de couche, en pixels.
    pub feather: u32,
}

impl Default for WallpaperSettings {
    fn default() -> Self {
        Self {
            image: None,
            layers: 4,
            feather: 6,
        }
    }
}

impl WallpaperSettings {
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let s: Self = toml::from_str(text).map_err(|e| e.message().to_string())?;
        if !(2..=8).contains(&s.layers) {
            return Err(format!("layers = {} : de 2 à 8", s.layers));
        }
        Ok(s)
    }

    pub fn to_toml(&self) -> String {
        let body = toml::to_string(self).expect("des réglages simples se sérialisent toujours");
        format!("# Fond parallax PHASMA (écrit par phasma-shell wallpaper-set).\n{body}")
    }
}

/// Réglages retenus, avec le fichier d'où ils viennent et les problèmes rencontrés.
#[derive(Debug, PartialEq)]
pub struct Loaded {
    pub settings: WallpaperSettings,
    pub source: Option<PathBuf>,
    pub warnings: Vec<String>,
}

/// Fichier de réglages de l'utilisateur, d'après les variables d'environnement données.
pub fn user_file(xdg_config_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    match (
        xdg_config_home.filter(|v| !v.is_empty()),
        home.filter(|v| !v.is_empty()),
    ) {
        (Some(xdg), _) => Some(PathBuf::from(xdg).join("phasma/wallpaper.toml")),
        (None, Some(home)) => Some(PathBuf::from(home).join(".config/phasma/wallpaper.toml")),
        (None, None) => None,
    }
}

/// Lit le premier fichier présent et valide parmi `files`. Un chemin d'image relatif est rendu
/// absolu par rapport au dossier du fichier.
pub fn load(files: &[PathBuf]) -> Loaded {
    let mut warnings = Vec::new();
    for path in files {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                warnings.push(format!("{} ignoré : {e}", path.display()));
                continue;
            }
        };
        match WallpaperSettings::from_toml(&text) {
            Ok(mut settings) => {
                if let (Some(img), Some(dir)) = (&settings.image, path.parent())
                    && img.is_relative()
                {
                    settings.image = Some(dir.join(img));
                }
                return Loaded {
                    settings,
                    source: Some(path.clone()),
                    warnings,
                };
            }
            Err(e) => warnings.push(format!("{} ignoré : {e}", path.display())),
        }
    }
    Loaded {
        settings: WallpaperSettings::default(),
        source: None,
        warnings,
    }
}

/// Vrai pour les formats que sait lire le fond.
fn is_image(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "jpg" | "jpeg" | "png" | "webp"
        )
    })
}

/// Première image (ordre alphabétique) du premier dossier qui en contient une.
pub fn first_image(dirs: &[&Path]) -> Option<PathBuf> {
    dirs.iter().find_map(|dir| {
        let mut images: Vec<PathBuf> = std::fs::read_dir(dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && is_image(p))
            .collect();
        images.sort();
        images.into_iter().next()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("phasma-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn user_file_follows_xdg() {
        assert_eq!(
            user_file(Some("/x"), Some("/h")),
            Some("/x/phasma/wallpaper.toml".into())
        );
        assert_eq!(
            user_file(Some(""), Some("/h")),
            Some("/h/.config/phasma/wallpaper.toml".into())
        );
        assert_eq!(user_file(None, None), None);
    }

    #[test]
    fn toml_round_trip_and_validation() {
        let s = WallpaperSettings {
            image: Some("/img/montagne é.jpg".into()),
            layers: 5,
            feather: 3,
        };
        assert_eq!(WallpaperSettings::from_toml(&s.to_toml()).unwrap(), s);
        assert_eq!(
            WallpaperSettings::from_toml("").unwrap(),
            WallpaperSettings::default()
        );
        for bad in [
            "layers = 9",
            "layers = 1",
            "couleur = 'rouge'",
            "layers = 'x'",
        ] {
            assert!(WallpaperSettings::from_toml(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn first_valid_file_wins_and_broken_ones_are_reported() {
        let dir = temp("load");
        let (user, vendor) = (dir.join("user.toml"), dir.join("vendor.toml"));
        std::fs::write(&vendor, "image = 'fonds/a.jpg'\nlayers = 3\n").unwrap();

        // Fichier utilisateur absent : réglages du système, image relative à son dossier.
        let l = load(&[user.clone(), vendor.clone()]);
        assert_eq!(l.source.as_ref(), Some(&vendor));
        assert_eq!(l.settings.image, Some(dir.join("fonds/a.jpg")));
        assert_eq!((l.settings.layers, l.warnings.len()), (3, 0));

        // Fichier utilisateur cassé : signalé, puis ignoré.
        std::fs::write(&user, "layers = 12").unwrap();
        let l = load(&[user.clone(), vendor.clone()]);
        assert_eq!(l.source.as_ref(), Some(&vendor));
        assert_eq!(l.warnings.len(), 1);

        // Fichier utilisateur valide : il gagne.
        std::fs::write(&user, "image = '/abs.png'").unwrap();
        let l = load(&[user.clone(), vendor]);
        assert_eq!(l.settings.image, Some("/abs.png".into()));
        assert_eq!(l.settings.layers, 4);

        assert_eq!(load(&[dir.join("absent")]).source, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn first_image_skips_empty_dirs_and_other_files() {
        let dir = temp("images");
        let (empty, full) = (dir.join("vide"), dir.join("fonds"));
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::create_dir_all(full.join("sous-dossier.jpg")).unwrap();
        for f in ["lisez-moi.txt", "b.PNG", "c.jpg"] {
            std::fs::write(full.join(f), b"x").unwrap();
        }
        assert_eq!(
            first_image(&[&dir.join("absent"), &empty, &full]),
            Some(full.join("b.PNG"))
        );
        assert_eq!(first_image(&[&empty]), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
