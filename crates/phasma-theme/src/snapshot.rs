//! Copie des réglages de COSMIC d'avant PHASMA, et retour à l'identique.
//!
//! Chaque réglage de COSMIC est un dossier `<config>/cosmic/<id>/` (un fichier par clé). Avant
//! la première écriture de PHASMA, les dossiers touchés sont copiés dans le dossier de
//! sauvegarde, avec la liste de ceux qui n'existaient pas (`absents`) : `restore` remet les
//! premiers et efface les seconds, puis retire la sauvegarde. Une sauvegarde existante n'est
//! jamais écrasée : elle garde l'état d'avant PHASMA, pas celui d'un style précédent.

use std::path::Path;

/// Réglages de COSMIC que PHASMA peut écrire.
pub const COSMIC_IDS: [&str; 8] = [
    "com.system76.CosmicTheme.Dark",
    "com.system76.CosmicTheme.Dark.Builder",
    "com.system76.CosmicTheme.Light",
    "com.system76.CosmicTheme.Light.Builder",
    "com.system76.CosmicTheme.Mode",
    "com.system76.CosmicPanel",
    "com.system76.CosmicPanel.Panel",
    "com.system76.CosmicPanel.Dock",
];

const ABSENT: &str = "absents";

fn at(p: &Path, e: &dyn std::fmt::Display) -> String {
    format!("{} : {e}", p.display())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| at(to, &e))?;
    for entry in std::fs::read_dir(from).map_err(|e| at(from, &e))? {
        let entry = entry.map_err(|e| at(from, &e))?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type().map_err(|e| at(&src, &e))?;
        if kind.is_dir() {
            copy_dir(&src, &dst)?;
        } else if kind.is_file() {
            std::fs::copy(&src, &dst).map_err(|e| at(&src, &e))?;
        }
        // Liens et autres : COSMIC n'en écrit pas, ignorés.
    }
    Ok(())
}

/// Vrai si une sauvegarde est en place.
pub fn exists(backup: &Path) -> bool {
    backup.join(ABSENT).is_file()
}

/// Copie les réglages `ids` de `cosmic_dir` (`<config>/cosmic`) dans `backup`, sauf si une
/// sauvegarde existe déjà. Renvoie vrai si une copie a été faite.
pub fn save(cosmic_dir: &Path, backup: &Path, ids: &[&str]) -> Result<bool, String> {
    if exists(backup) {
        return Ok(false);
    }
    // Copie dans un dossier temporaire puis renommage : une sauvegarde à moitié faite ne
    // passe jamais pour complète.
    let tmp = backup.with_extension("tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    let mut absent = Vec::new();
    for id in ids {
        let src = cosmic_dir.join(id);
        if src.is_dir() {
            copy_dir(&src, &tmp.join(id))?;
        } else {
            absent.push(*id);
        }
    }
    std::fs::create_dir_all(&tmp).map_err(|e| at(&tmp, &e))?;
    std::fs::write(tmp.join(ABSENT), absent.join("\n")).map_err(|e| at(&tmp, &e))?;
    if let Some(parent) = backup.parent() {
        std::fs::create_dir_all(parent).map_err(|e| at(parent, &e))?;
    }
    std::fs::rename(&tmp, backup).map_err(|e| at(backup, &e))?;
    Ok(true)
}

/// Remet les réglages sauvegardés et retire la sauvegarde. Sans sauvegarde : rien à faire
/// (renvoie faux).
pub fn restore(cosmic_dir: &Path, backup: &Path) -> Result<bool, String> {
    if !exists(backup) {
        return Ok(false);
    }
    let absent = std::fs::read_to_string(backup.join(ABSENT)).map_err(|e| at(backup, &e))?;
    for id in absent.lines().filter(|l| !l.is_empty()) {
        let dir = cosmic_dir.join(id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| at(&dir, &e))?;
        }
    }
    for entry in std::fs::read_dir(backup).map_err(|e| at(backup, &e))? {
        let entry = entry.map_err(|e| at(backup, &e))?;
        if !entry.path().is_dir() {
            continue;
        }
        let dst = cosmic_dir.join(entry.file_name());
        if dst.exists() {
            std::fs::remove_dir_all(&dst).map_err(|e| at(&dst, &e))?;
        }
        copy_dir(&entry.path(), &dst)?;
    }
    std::fs::remove_dir_all(backup).map_err(|e| at(backup, &e))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(dir: &Path) -> Vec<(String, String)> {
        let mut out = Vec::new();
        fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
            let Ok(rd) = std::fs::read_dir(dir) else {
                return;
            };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(base, &p, out);
                } else {
                    out.push((
                        p.strip_prefix(base).unwrap().display().to_string(),
                        std::fs::read_to_string(&p).unwrap(),
                    ));
                }
            }
        }
        walk(dir, dir, &mut out);
        out.sort();
        out
    }

    #[test]
    fn restore_gives_back_exactly_the_user_settings() {
        let root = std::env::temp_dir().join(format!("phasma-snapshot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (cosmic, backup) = (root.join("cosmic"), root.join("state/cosmic-avant"));
        let builder = cosmic.join("com.system76.CosmicTheme.Dark.Builder/v1");
        std::fs::create_dir_all(&builder).unwrap();
        std::fs::write(
            builder.join("accent"),
            "Some((red: 0.1, green: 0.2, blue: 0.3))",
        )
        .unwrap();
        std::fs::create_dir_all(cosmic.join("autre")).unwrap();
        std::fs::write(cosmic.join("autre/cle"), "1").unwrap();
        let before = tree(&cosmic);

        let ids = [
            "com.system76.CosmicTheme.Dark.Builder",
            "com.system76.CosmicTheme.Mode",
        ];
        assert!(save(&cosmic, &backup, &ids).unwrap());
        // PHASMA écrit : une clé changée, une ajoutée, un réglage créé.
        std::fs::write(
            builder.join("accent"),
            "Some((red: 1.0, green: 0.4, blue: 0.3))",
        )
        .unwrap();
        std::fs::write(builder.join("active_hint"), "2").unwrap();
        std::fs::create_dir_all(cosmic.join("com.system76.CosmicTheme.Mode/v1")).unwrap();
        std::fs::write(
            cosmic.join("com.system76.CosmicTheme.Mode/v1/is_dark"),
            "false",
        )
        .unwrap();
        // Un deuxième style ne remplace pas la sauvegarde d'avant PHASMA.
        assert!(!save(&cosmic, &backup, &ids).unwrap());

        assert!(restore(&cosmic, &backup).unwrap());
        assert_eq!(tree(&cosmic), before);
        assert!(!cosmic.join("com.system76.CosmicTheme.Mode").exists());
        assert!(!backup.exists(), "sauvegarde retirée");
        assert!(!restore(&cosmic, &backup).unwrap(), "plus rien à remettre");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
