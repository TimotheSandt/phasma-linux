//! Screen States sur disque (LNX-40) :
//! - définitions : `$XDG_CONFIG_HOME/phasma/states/<id>.json` (`ScreenStateDef`) ;
//! - état du moteur (actif, pile des suspendus, refus) : `$XDG_STATE_HOME/phasma/screen-states.json`,
//!   écrit par l'accueil (qui évalue les déclencheurs) et par `phasma-shell state …`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use phasma_core::states::{EngineState, ScreenStateDef};

use crate::widgets_store::safe_id;

pub fn states_dir() -> Option<PathBuf> {
    crate::widgets_store::config_dir().map(|d| d.join("states"))
}

/// Fichier de l'état du moteur, d'après les variables données.
pub fn engine_file_for(xdg_state_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    match (
        xdg_state_home.filter(|v| !v.is_empty()),
        home.filter(|v| !v.is_empty()),
    ) {
        (Some(d), _) => Some(Path::new(d).join("phasma/screen-states.json")),
        (None, Some(h)) => Some(Path::new(h).join(".local/state/phasma/screen-states.json")),
        (None, None) => None,
    }
}

pub fn engine_file() -> Option<PathBuf> {
    let var = |k: &str| std::env::var(k).ok();
    engine_file_for(var("XDG_STATE_HOME").as_deref(), var("HOME").as_deref())
}

/// États valides de `dir` (triés par id) et problèmes rencontrés.
pub fn load_all(dir: &Path) -> (BTreeMap<String, ScreenStateDef>, Vec<String>) {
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
            .and_then(|t| ScreenStateDef::from_json(&t));
        match parsed {
            Ok(d) => {
                out.insert(d.id.clone(), d);
            }
            Err(e) => problems.push(format!("{} : {e}", path.display())),
        }
    }
    (out, problems)
}

/// Copie un état validé dans `dir` sous `<id>.json` (écriture atomique).
pub fn install(dir: &Path, source: &Path) -> Result<ScreenStateDef, String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{} : {e}", p.display());
    let text = std::fs::read_to_string(source).map_err(|e| at(source, &e))?;
    let d = ScreenStateDef::from_json(&text).map_err(|e| at(source, &e))?;
    if !safe_id(&d.id) {
        return Err(format!(
            "id « {} » : seulement lettres, chiffres, - _ et . (sert de nom de fichier)",
            d.id
        ));
    }
    write_atomic(&dir.join(format!("{}.json", d.id)), &text)?;
    Ok(d)
}

/// Fichier de l'état `id` dans `dir`, si l'id peut servir de nom de fichier.
fn state_file(dir: &Path, id: &str) -> Result<PathBuf, String> {
    if safe_id(id) {
        Ok(dir.join(format!("{id}.json")))
    } else {
        Err(format!(
            "id « {id} » : seulement lettres, chiffres, - _ et ."
        ))
    }
}

/// Texte du fichier de l'état `id` (éditeur SS4), s'il existe.
pub fn read_state(dir: &Path, id: &str) -> Option<String> {
    std::fs::read_to_string(state_file(dir, id).ok()?).ok()
}

/// Écrit l'état `id` (texte déjà validé par l'éditeur), de façon atomique.
pub fn write_state(dir: &Path, id: &str, text: &str) -> Result<(), String> {
    let def = ScreenStateDef::from_json(text)?;
    if def.id != id {
        return Err(format!(
            "l'état « {} » ne peut pas s'écrire sous l'id « {id} »",
            def.id
        ));
    }
    write_atomic(&state_file(dir, id)?, text)
}

/// Supprime l'état `id`.
pub fn remove_state(dir: &Path, id: &str) -> Result<(), String> {
    let f = state_file(dir, id)?;
    std::fs::remove_file(&f).map_err(|e| format!("{} : {e}", f.display()))
}

/// État du moteur ; absent ou illisible : aucun état actif (signalé).
pub fn load_engine(file: &Path) -> (EngineState, Option<String>) {
    match std::fs::read_to_string(file) {
        Ok(t) => match serde_json::from_str(&t) {
            Ok(e) => (e, None),
            Err(e) => (
                EngineState::default(),
                Some(format!("{} ignoré : {e}", file.display())),
            ),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (EngineState::default(), None),
        Err(e) => (
            EngineState::default(),
            Some(format!("{} ignoré : {e}", file.display())),
        ),
    }
}

pub fn save_engine(file: &Path, engine: &EngineState) -> Result<(), String> {
    let text = serde_json::to_string_pretty(engine).map_err(|e| e.to_string())?;
    write_atomic(file, &text)
}

fn write_atomic(file: &Path, text: &str) -> Result<(), String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{} : {e}", p.display());
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| at(dir, &e))?;
    }
    let tmp = file.with_extension(format!("json.{}.tmp", std::process::id()));
    std::fs::write(&tmp, text).map_err(|e| at(&tmp, &e))?;
    std::fs::rename(&tmp, file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        at(file, &e)
    })
}

/// Instant présent en millisecondes (horloge murale), pour `activatedAt` / `suspendedAt`.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use phasma_core::states::{ActivationSource, EngineCommand, Transition, reduce};

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("phasma-states-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn editor_reads_writes_and_removes_states() {
        let dir = temp("editeur");
        let text = r#"{"id":"sport","name":"Sport"}"#;
        write_state(&dir, "sport", text).unwrap();
        assert_eq!(read_state(&dir, "sport").as_deref(), Some(text));
        assert!(load_all(&dir).0.contains_key("sport"));
        // Un id qui sortirait du dossier, ou un texte invalide, est refusé.
        assert!(write_state(&dir, "../x", text).is_err());
        assert!(write_state(&dir, "vide", r#"{"id":"vide","name":""}"#).is_err());
        assert_eq!(read_state(&dir, "../x"), None);
        // Le fichier porte le nom de l'id : un JSON d'un autre id est refusé.
        assert!(write_state(&dir, "autre", text).is_err());
        assert_eq!(read_state(&dir, "autre"), None);
        remove_state(&dir, "sport").unwrap();
        assert_eq!(read_state(&dir, "sport"), None);
        assert!(remove_state(&dir, "sport").is_err());
    }

    #[test]
    fn install_load_and_engine_round_trip() {
        let root = temp("store");
        let src = root.join("jeu.json");
        std::fs::write(&src, r#"{"id":"jeu","name":"Soirée jeu","apps":["steam"]}"#).unwrap();
        let dir = root.join("states");
        assert_eq!(install(&dir, &src).unwrap().name, "Soirée jeu");
        std::fs::write(dir.join("casse.json"), "{").unwrap();
        let (all, problems) = load_all(&dir);
        assert_eq!(all.keys().collect::<Vec<_>>(), ["jeu"]);
        assert_eq!(problems.len(), 1);
        std::fs::write(&src, r#"{"id":"../x","name":"X"}"#).unwrap();
        assert!(install(&dir, &src).is_err());

        let file = root.join("state/phasma/screen-states.json");
        let (e, warn) = load_engine(&file);
        assert_eq!((e, warn), (EngineState::default(), None));
        let cmd = EngineCommand::Activate {
            state_id: "jeu".into(),
            source: ActivationSource::User,
            ends_with_event: false,
        };
        let Transition::Applied(active) = reduce(&EngineState::default(), &cmd, now_ms()) else {
            panic!()
        };
        save_engine(&file, &active).unwrap();
        assert_eq!(load_engine(&file).0, active);
        std::fs::write(&file, "?").unwrap();
        assert!(load_engine(&file).1.is_some());
        assert_eq!(
            engine_file_for(None, Some("/home/t")),
            Some(PathBuf::from(
                "/home/t/.local/state/phasma/screen-states.json"
            ))
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
