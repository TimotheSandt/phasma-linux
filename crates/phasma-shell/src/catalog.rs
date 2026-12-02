//! Applications installées (LNX-30) : recherche des fichiers `.desktop` dans les dossiers XDG,
//! lecture par `phasma_core::apps`, lancement.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use phasma_core::apps::{self, DesktopEntry};

/// Une application et le fichier d'où elle vient.
#[derive(Debug, Clone)]
pub struct App {
    pub entry: DesktopEntry,
    pub path: PathBuf,
}

/// Apps visibles, triées par nom, et fichiers illisibles rencontrés.
#[derive(Debug, Default)]
pub struct Catalog {
    pub apps: Vec<App>,
    pub problems: Vec<String>,
}

impl Catalog {
    pub fn get(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.entry.id == id)
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.apps.iter().map(|a| a.entry.id.as_str())
    }
}

/// Dossiers `applications/`, du plus prioritaire au moins prioritaire
/// (`$XDG_DATA_HOME`, puis `$XDG_DATA_DIRS`), d'après les valeurs données.
pub fn application_dirs(
    data_home: Option<&str>,
    home: Option<&str>,
    data_dirs: Option<&str>,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match (data_home.filter(|v| !v.is_empty()), home) {
        (Some(d), _) => dirs.push(PathBuf::from(d)),
        (None, Some(h)) if !h.is_empty() => dirs.push(Path::new(h).join(".local/share")),
        _ => {}
    }
    let system = data_dirs
        .filter(|v| !v.is_empty())
        .unwrap_or("/usr/local/share:/usr/share");
    dirs.extend(
        system
            .split(':')
            .filter(|d| !d.is_empty())
            .map(PathBuf::from),
    );
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs {
        let d = d.join("applications");
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// Fichiers `.desktop` d'un dossier `applications/`, sous-dossiers compris, avec leur
/// identifiant. Les liens vers des dossiers ne sont pas suivis (une boucle de liens figerait le
/// scan) ; les liens vers des fichiers `.desktop` le sont (exports Flatpak).
fn desktop_files(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for item in read.flatten() {
            let path = item.path();
            let Ok(kind) = item.file_type() else {
                continue;
            };
            if kind.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "desktop")
                && let Ok(rel) = path.strip_prefix(root)
            {
                out.push((apps::desktop_file_id(&rel.to_string_lossy()), path));
            }
        }
    }
    // Ordre stable : même résultat d'un lancement à l'autre.
    out.sort();
    out
}

/// Programme trouvé (chemin absolu exécutable, ou nom présent dans `path_var`).
fn program_exists(program: &str, path_var: &str) -> bool {
    let is_exec = |p: &Path| {
        use std::os::unix::fs::PermissionsExt;
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return is_exec(Path::new(program));
    }
    path_var
        .split(':')
        .filter(|d| !d.is_empty())
        .any(|d| is_exec(&Path::new(d).join(program)))
}

/// Lit toutes les apps de `dirs` pour la langue `lang` et le bureau `desktops`.
pub fn scan(dirs: &[PathBuf], lang: &str, desktops: &str, path_var: &str) -> Catalog {
    let locales = apps::locale_candidates(lang);
    let mut problems = Vec::new();
    let mut paths: HashMap<String, PathBuf> = HashMap::new();
    let mut entries = Vec::new();
    for dir in dirs {
        for (id, path) in desktop_files(dir) {
            let text = match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(e) => {
                    problems.push(format!("{} : {e}", path.display()));
                    continue;
                }
            };
            match DesktopEntry::parse(&id, &text, &locales) {
                Ok(mut entry) => {
                    // TryExec absent : l'app est désinstallée mais son fichier traîne. On la
                    // garde comme masquée, pour qu'elle cache aussi les copies moins prioritaires.
                    if let Some(t) = &entry.try_exec
                        && !program_exists(t, path_var)
                    {
                        entry.hidden = true;
                    }
                    paths.entry(id).or_insert(path);
                    entries.push(entry);
                }
                // Liens, dossiers : rien à lancer, ce n'est pas un problème.
                Err(apps::AppError::NotAnApplication(_)) => {}
                Err(e) => problems.push(format!("{} : {e}", path.display())),
            }
        }
    }
    let apps = apps::merge(entries, desktops)
        .into_iter()
        .filter_map(|entry| {
            let path = paths.get(&entry.id)?.clone();
            Some(App { entry, path })
        })
        .collect();
    Catalog { apps, problems }
}

/// Catalogue de la session courante (variables d'environnement XDG).
pub fn scan_session() -> Catalog {
    let var = |k: &str| std::env::var(k).ok();
    let dirs = application_dirs(
        var("XDG_DATA_HOME").as_deref(),
        var("HOME").as_deref(),
        var("XDG_DATA_DIRS").as_deref(),
    );
    let lang = var("LC_ALL")
        .filter(|v| !v.is_empty())
        .or_else(|| var("LC_MESSAGES").filter(|v| !v.is_empty()))
        .or_else(|| var("LANG"))
        .unwrap_or_default();
    let desktops = var("XDG_CURRENT_DESKTOP").unwrap_or_else(|| "COSMIC".into());
    scan(&dirs, &lang, &desktops, &var("PATH").unwrap_or_default())
}

/// Lance une app, détachée (le shell n'attend pas sa fin). Une app « Terminal=true » s'ouvre
/// dans le terminal de COSMIC.
pub fn launch(app: &App) -> Result<(), String> {
    let entry = &app.entry;
    let location = app.path.to_string_lossy();
    let mut argv = if entry.exec.is_none() && entry.dbus_activatable {
        // Lancement D-Bus : `gapplication launch <id>` fait l'appel Activate standard.
        vec!["gapplication".into(), "launch".into(), entry.id.clone()]
    } else {
        entry.command(&location).map_err(|e| e.to_string())?
    };
    if entry.terminal {
        let mut t = vec!["cosmic-term".to_string(), "-e".into()];
        t.append(&mut argv);
        argv = t;
    }
    let mut cmd = std::process::Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(dir) = &entry.path {
        cmd.current_dir(dir);
    }
    // Groupe de processus à part : l'app ne reçoit pas les signaux envoyés au shell (Ctrl+C).
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().map_err(|e| format!("{} : {e}", argv[0]))?;
    // Récupère le processus à sa fin sans bloquer le shell (pas de zombie).
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("phasma-catalog-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn xdg_directories_in_priority_order() {
        assert_eq!(
            application_dirs(None, Some("/home/t"), None),
            [
                PathBuf::from("/home/t/.local/share/applications"),
                PathBuf::from("/usr/local/share/applications"),
                PathBuf::from("/usr/share/applications"),
            ]
        );
        assert_eq!(
            application_dirs(
                Some("/d"),
                Some("/home/t"),
                Some("/var/lib/flatpak/exports/share:/usr/share::/usr/share")
            ),
            [
                PathBuf::from("/d/applications"),
                PathBuf::from("/var/lib/flatpak/exports/share/applications"),
                PathBuf::from("/usr/share/applications"),
            ]
        );
    }

    #[test]
    fn user_files_override_and_broken_files_are_reported() {
        let root = temp("scan");
        let (user, system) = (root.join("user"), root.join("system"));
        let app = |name: &str, extra: &str| {
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec=true\n{extra}")
        };
        write(&system.join("editeur.desktop"), &app("Éditeur", ""));
        write(&user.join("editeur.desktop"), &app("Mon éditeur", ""));
        write(&system.join("kde/konsole.desktop"), &app("Konsole", ""));
        write(
            &system.join("casse.desktop"),
            "[Desktop Entry]\nType=Application\n",
        );
        write(
            &system.join("lien.desktop"),
            "[Desktop Entry]\nType=Link\nName=L\n",
        );
        write(
            &system.join("partie.desktop"),
            &app("Partie", "TryExec=/nexiste/pas\n"),
        );
        write(
            &system.join("cachee.desktop"),
            &app("Cachée", "NoDisplay=true\n"),
        );
        write(&system.join("pas-un-desktop.txt"), "rien");
        let c = scan(&[user, system], "fr_FR.UTF-8", "COSMIC", "/usr/bin");
        let names: Vec<_> = c.apps.iter().map(|a| a.entry.name.as_str()).collect();
        assert_eq!(names, ["Konsole", "Mon éditeur"]);
        assert_eq!(c.get("kde-konsole").unwrap().entry.name, "Konsole");
        assert!(
            c.get("editeur")
                .unwrap()
                .path
                .starts_with(root.join("user"))
        );
        assert_eq!(c.problems.len(), 1, "{:?}", c.problems);
        assert!(c.problems[0].contains("casse.desktop"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn symlink_loops_do_not_hang_the_scan() {
        let root = temp("boucle");
        let apps = root.join("applications");
        write(
            &apps.join("vraie.desktop"),
            "[Desktop Entry]\nType=Application\nName=Vraie\nExec=true\n",
        );
        std::fs::create_dir_all(apps.join("sous")).unwrap();
        std::os::unix::fs::symlink(&apps, apps.join("sous/boucle")).unwrap();
        // Un .desktop qui est un lien (comme les exports Flatpak) reste lu.
        std::os::unix::fs::symlink(apps.join("vraie.desktop"), apps.join("sous/lien.desktop"))
            .unwrap();
        let c = scan(&[apps], "", "COSMIC", "");
        let ids: Vec<_> = c.ids().collect();
        assert_eq!(ids, ["sous-lien", "vraie"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn programs_are_looked_up_in_path() {
        assert!(program_exists("sh", "/nexiste:/bin:/usr/bin"));
        assert!(!program_exists("sh", "/nexiste"));
        assert!(program_exists("/bin/sh", ""));
        assert!(!program_exists("/etc/passwd", ""), "pas exécutable");
    }
}
