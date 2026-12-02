//! Widgets installés (LNX-31) : un fichier JSON par widget, au format de l'app Android, dans
//! `$XDG_CONFIG_HOME/phasma/widgets/<id>.json`. Les widgets autorisés à appeler le réseau local
//! sont listés dans `$XDG_CONFIG_HOME/phasma/widgets.toml` (`reseau_local = ["id", …]`) : ce
//! choix reste sur la machine et n'entre pas dans le format partagé avec Android.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use phasma_core::widget::WidgetDefinition;
use serde::{Deserialize, Serialize};

pub fn config_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| var("HOME").map(|h| Path::new(&h).join(".config")))
        .map(|d| d.join("phasma"))
}

/// Identifiant utilisable comme nom de fichier (pas de `/`, pas de `..`).
pub fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Widgets valides de `dir`, et problèmes rencontrés (fichier illisible ou invalide).
pub fn load_all(dir: &Path) -> (BTreeMap<String, WidgetDefinition>, Vec<String>) {
    let mut out = BTreeMap::new();
    let mut problems = Vec::new();
    let Ok(read) = std::fs::read_dir(dir) else {
        return (out, problems);
    };
    let mut files: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    for path in files {
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| WidgetDefinition::from_json(&t).map_err(|e| e.to_string()));
        match parsed {
            Ok(w) => {
                out.insert(w.id.clone(), w);
            }
            Err(e) => problems.push(format!("{} : {e}", path.display())),
        }
    }
    (out, problems)
}

/// Copie un widget validé dans `dir` sous `<id>.json` (écriture atomique).
pub fn install(dir: &Path, source: &Path) -> Result<WidgetDefinition, String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{} : {e}", p.display());
    let text = std::fs::read_to_string(source).map_err(|e| at(source, &e))?;
    let w = WidgetDefinition::from_json(&text).map_err(|e| at(source, &e))?;
    if !safe_id(&w.id) {
        return Err(format!(
            "id « {} » : seulement lettres, chiffres, - _ et . (sert de nom de fichier)",
            w.id
        ));
    }
    std::fs::create_dir_all(dir).map_err(|e| at(dir, &e))?;
    let file = dir.join(format!("{}.json", w.id));
    let tmp = dir.join(format!(".{}.{}.tmp", w.id, std::process::id()));
    std::fs::write(&tmp, &text).map_err(|e| at(&tmp, &e))?;
    std::fs::rename(&tmp, &file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        at(&file, &e)
    })?;
    Ok(w)
}

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Permissions {
    /// Widgets autorisés à appeler la machine ou le réseau local.
    pub reseau_local: Vec<String>,
}

impl Permissions {
    pub fn load(file: &Path) -> Self {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn allows_local(&self, id: &str) -> bool {
        self.reseau_local.iter().any(|w| w == id)
    }

    pub fn save(&self, file: &Path) -> Result<(), String> {
        let body = toml::to_string(self).map_err(|e| e.to_string())?;
        let text = format!(
            "# Widgets autorisés à appeler le réseau local (phasma-shell widget-add --reseau-local).\n{body}"
        );
        let tmp = file.with_extension(format!("toml.{}.tmp", std::process::id()));
        std::fs::write(&tmp, text).map_err(|e| format!("{} : {e}", tmp.display()))?;
        std::fs::rename(&tmp, file).map_err(|e| format!("{} : {e}", file.display()))
    }
}

/// Champs à afficher, dans l'ordre du layout complet (sinon l'ordre des champs) : (libellé,
/// valeur lue ou « — »).
#[cfg(test)]
fn values(w: &WidgetDefinition, response: &str) -> Result<Vec<(String, String)>, String> {
    reading(w, response).map(|r| r.display)
}

/// Lecture complète : champs affichés et valeur de chaque champ (pour les Screen States).
pub fn reading(w: &WidgetDefinition, response: &str) -> Result<phasma_home::WidgetReading, String> {
    let out = w.extract(response).map_err(|e| e.to_string())?;
    let fields = w
        .fields
        .iter()
        .map(|f| (f.id.clone(), out.values.get(&f.id).cloned().flatten()))
        .collect();
    let order: Vec<&str> = if w.layouts.full.is_empty() {
        w.fields.iter().map(|f| f.id.as_str()).collect()
    } else {
        w.layouts.full.iter().map(String::as_str).collect()
    };
    let display = order
        .into_iter()
        .filter_map(|id| w.fields.iter().find(|f| f.id == id))
        .map(|f| {
            let v = out.values.get(&f.id).cloned().flatten();
            (
                f.label.clone().unwrap_or_else(|| f.id.clone()),
                v.unwrap_or_else(|| "—".into()),
            )
        })
        .collect();
    Ok(phasma_home::WidgetReading { display, fields })
}

/// Appelle l'API d'un widget et lit ses valeurs.
pub fn fetch_values(
    w: &WidgetDefinition,
    allow_local: bool,
) -> Result<phasma_home::WidgetReading, String> {
    let body = phasma_net::fetch(&w.api, allow_local).map_err(|e| e.to_string())?;
    reading(w, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXEMPLE: &str = include_str!("../../phasma-core/tests/fixtures/widget-exemple.json");
    const REPONSE: &str =
        include_str!("../../phasma-core/tests/fixtures/widget-exemple-reponse.json");

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("phasma-widgets-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn install_then_load() {
        let root = temp("install");
        let src = root.join("telecharge.json");
        std::fs::write(&src, EXEMPLE).unwrap();
        std::fs::write(root.join("casse.json"), "{").unwrap();
        let dir = root.join("widgets");
        let w = install(&dir, &src).unwrap();
        assert_eq!(w.id, "meteo-paris");
        assert!(dir.join("meteo-paris.json").is_file());
        std::fs::copy(root.join("casse.json"), dir.join("casse.json")).unwrap();
        let (all, problems) = load_all(&dir);
        assert_eq!(all.keys().collect::<Vec<_>>(), ["meteo-paris"]);
        assert_eq!(problems.len(), 1);
        // Un id qui sortirait du dossier est refusé.
        std::fs::write(&src, EXEMPLE.replace("meteo-paris", "../evasion")).unwrap();
        assert!(install(&dir, &src).unwrap_err().contains("evasion"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn values_in_layout_order() {
        let w = WidgetDefinition::from_json(EXEMPLE).unwrap();
        let v = values(&w, REPONSE).unwrap();
        assert_eq!(v[0], ("Température (°C)".into(), "7.0".into()));
        assert_eq!(v.len(), 3);
        let missing = values(&w, r#"{"current": {}}"#).unwrap();
        assert_eq!(missing[0].1, "—");
        // Valeurs brutes par champ, pour les déclencheurs : absente = None.
        let r = reading(&w, REPONSE).unwrap();
        assert_eq!(r.fields["temperature"].as_deref(), Some("7.0"));
        assert_eq!(
            reading(&w, r#"{"current": {}}"#).unwrap().fields["vent"],
            None
        );
    }

    #[test]
    fn local_network_permissions() {
        let root = temp("perm");
        let file = root.join("widgets.toml");
        assert!(!Permissions::load(&file).allows_local("nas"));
        let p = Permissions {
            reseau_local: vec!["nas".into()],
        };
        p.save(&file).unwrap();
        assert!(Permissions::load(&file).allows_local("nas"));
        assert!(!Permissions::load(&file).allows_local("meteo"));
        assert!(safe_id("meteo-paris_2.v1") && !safe_id("a/b") && !safe_id("..") && !safe_id(""));
        let _ = std::fs::remove_dir_all(root);
    }
}
