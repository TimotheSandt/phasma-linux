//! Service D-Bus `org.freedesktop.FileManager1` (« Afficher dans le dossier » des navigateurs,
//! des téléchargements…). Sous COSMIC, il est fourni par `cosmic-files-applet`, que l'image
//! PHASMA remplace par la page d'accueil (Q-04) : l'accueil le reprend et ouvre le dossier dans
//! le gestionnaire de fichiers de COSMIC.

use std::path::PathBuf;

/// Dossier à ouvrir pour une URI : le dossier lui-même (`ShowFolders`) ou celui qui contient
/// l'élément (`ShowItems`). Seules les URI `file://` locales sont acceptées.
pub fn folder_for(uri: &str, item: bool) -> Option<PathBuf> {
    let path = url::Url::parse(uri)
        .ok()
        .filter(|u| u.scheme() == "file")
        .and_then(|u| u.to_file_path().ok())
        .or_else(|| uri.starts_with('/').then(|| PathBuf::from(uri)))?;
    if item {
        path.parent().map(PathBuf::from)
    } else {
        Some(path)
    }
}

/// Ouvre les dossiers (sans doublon) dans `cosmic-files`.
fn open(uris: &[String], item: bool) {
    let mut seen = Vec::new();
    for dir in uris.iter().filter_map(|u| folder_for(u, item)) {
        if seen.contains(&dir) {
            continue;
        }
        let spawned = std::process::Command::new("cosmic-files")
            .arg(&dir)
            .stdin(std::process::Stdio::null())
            .spawn();
        match spawned {
            Ok(mut child) => {
                std::thread::spawn(move || child.wait());
            }
            Err(e) => eprintln!("attention : cosmic-files {} : {e}", dir.display()),
        }
        seen.push(dir);
    }
}

struct FileManager;

#[zbus::interface(name = "org.freedesktop.FileManager1")]
impl FileManager {
    fn show_folders(&self, uris: Vec<String>, _startup_id: &str) {
        open(&uris, false);
    }

    fn show_items(&self, uris: Vec<String>, _startup_id: &str) {
        open(&uris, true);
    }

    fn show_item_properties(&self, uris: Vec<String>, _startup_id: &str) {
        open(&uris, true);
    }
}

/// Prend le nom sur le bus de session si personne ne l'a (sinon `cosmic-files-applet` le
/// fournit déjà). La connexion doit vivre aussi longtemps que l'accueil.
pub fn serve() -> Option<zbus::blocking::Connection> {
    let built = zbus::blocking::connection::Builder::session()
        .and_then(|b| b.serve_at("/org/freedesktop/FileManager1", FileManager))
        .and_then(|b| b.name("org.freedesktop.FileManager1"))
        .and_then(|b| b.build());
    match built {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("note : org.freedesktop.FileManager1 non repris ({e})");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_from_uris() {
        assert_eq!(
            folder_for(
                "file:///home/t/T%C3%A9l%C3%A9chargements/photo%201.jpg",
                true
            ),
            Some(PathBuf::from("/home/t/Téléchargements"))
        );
        assert_eq!(
            folder_for("file:///home/t/Documents", false),
            Some(PathBuf::from("/home/t/Documents"))
        );
        assert_eq!(
            folder_for("/home/t/a.txt", true),
            Some(PathBuf::from("/home/t"))
        );
        assert_eq!(folder_for("https://example.org/a", false), None);
        assert_eq!(folder_for("file://serveur/partage/a", true), None);
        assert_eq!(folder_for("pas une uri", false), None);
    }
}
