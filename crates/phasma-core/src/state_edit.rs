//! Écriture d'un Screen State par l'éditeur (SS4, LNX-76), sans perdre ce qu'il ne connaît pas :
//! le fichier JSON est relu, seules les clés modifiables sont réécrites (nom, priorité, affichage,
//! style imposé, couleur, déclencheur), dans l'ordre d'origine ; dans le déclencheur, les clés
//! inconnues restent aussi. Le résultat est validé comme un état lu sur disque.

use serde_json::{Map, Value};

use crate::states::ScreenStateDef;

/// Texte JSON de `def`, écrit par-dessus `old` (le fichier actuel, `None` pour un nouvel état).
/// Refuse un `old` illisible ou d'un autre id, et un résultat invalide (nom vide…).
pub fn rewrite(old: Option<&str>, def: &ScreenStateDef) -> Result<String, String> {
    let fresh = serde_json::to_value(def).map_err(|e| e.to_string())?;
    let Value::Object(fresh) = fresh else {
        return Err("état : pas un objet JSON".into());
    };
    let out = match old {
        None => Value::Object(fresh),
        Some(text) => {
            let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
            let Value::Object(mut obj) = v else {
                return Err("fichier de l'état : pas un objet JSON".into());
            };
            if obj.get("id").and_then(Value::as_str) != Some(def.id.as_str()) {
                return Err(format!(
                    "le fichier n'est pas celui de l'état « {} »",
                    def.id
                ));
            }
            for key in [
                "name",
                "priority",
                "displayMode",
                "launcherStyle",
                "accentColor",
            ] {
                set(&mut obj, key, fresh.get(key));
            }
            let trigger = match obj.get("trigger") {
                Some(old) => merge_trigger(old, &def.trigger),
                None => def.trigger.clone(),
            };
            obj.insert("trigger".into(), trigger);
            Value::Object(obj)
        }
    };
    let text = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
    ScreenStateDef::from_json(&text)?;
    Ok(text)
}

fn set(obj: &mut Map<String, Value>, key: &str, value: Option<&Value>) {
    match value {
        Some(v) => {
            obj.insert(key.into(), v.clone());
        }
        None => {
            obj.remove(key);
        }
    }
}

/// Nouveau déclencheur posé sur l'ancien : `type`, `slots` et `condition` viennent du nouveau
/// (retirés s'il ne les a pas) ; les autres clés de l'ancien restent, et dans la condition aussi.
fn merge_trigger(old: &Value, new: &Value) -> Value {
    let (Value::Object(o), Value::Object(n)) = (old, new) else {
        return new.clone();
    };
    let mut out = o.clone();
    for key in ["type", "slots"] {
        set(&mut out, key, n.get(key));
    }
    let condition = match (o.get("condition"), n.get("condition")) {
        (Some(Value::Object(oc)), Some(Value::Object(nc))) => {
            let mut c = oc.clone();
            for (k, v) in nc {
                c.insert(k.clone(), v.clone());
            }
            Some(Value::Object(c))
        }
        (_, nc) => nc.cloned(),
    };
    set(&mut out, "condition", condition.as_ref());
    for (k, v) in n {
        out.entry(k.clone()).or_insert_with(|| v.clone());
    }
    Value::Object(out)
}

/// Identifiant d'un nouvel état tiré de son nom (`Révisions du bac` → `revisions-du-bac`),
/// suivi de `-2`, `-3`… s'il est pris. Sert de nom de fichier : lettres, chiffres et `-`.
pub fn new_id(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut base = String::new();
    for c in name
        .chars()
        .flat_map(fold_accent)
        .map(|c| c.to_ascii_lowercase())
    {
        if c.is_ascii_alphanumeric() {
            base.push(c);
        } else if !base.is_empty() && !base.ends_with('-') {
            base.push('-');
        }
    }
    let mut base = base.trim_end_matches('-').to_owned();
    base.truncate(40);
    let base = match base.trim_end_matches('-') {
        "" => "etat".to_owned(),
        b => b.to_owned(),
    };
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !taken(id))
        .unwrap_or(base)
}

/// Lettre sans accent (les plus courantes du français), pour les identifiants.
fn fold_accent(c: char) -> std::iter::Once<char> {
    let plain = match c {
        'à' | 'â' | 'ä' | 'á' | 'À' | 'Â' | 'Ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'î' | 'ï' | 'í' | 'Î' | 'Ï' => 'i',
        'ô' | 'ö' | 'ó' | 'Ô' | 'Ö' => 'o',
        'ù' | 'û' | 'ü' | 'ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ÿ' => 'y',
        other => other,
    };
    std::iter::once(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::states::{DisplayMode, Schedule, StateTrigger, TimeSlot, Weekday};

    const FILE: &str = r#"{
  "id": "travail",
  "name": "Travail",
  "trigger": {"type": "api", "condition": {"widgetId": "w", "field": "f", "operator": "eq", "value": "1", "note": "garde"}, "android": 3},
  "apps": ["org.gnome.Terminal"],
  "widgets": ["meteo"],
  "priority": 2,
  "launcherStyle": "MATRIX"
}"#;

    fn def() -> ScreenStateDef {
        ScreenStateDef::from_json(FILE).unwrap()
    }

    #[test]
    fn rewrite_keeps_what_it_does_not_edit() {
        let mut d = def();
        d.name = "Travail profond".into();
        d.priority = 5;
        d.display_mode = DisplayMode::OverlayLeft;
        d.launcher_style = None;
        d.accent_color = Some(0xFF00C853);
        let text = rewrite(Some(FILE), &d).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["name"], "Travail profond");
        assert_eq!(v["priority"], 5);
        assert_eq!(v["displayMode"], "OVERLAY_LEFT");
        assert_eq!(v["accentColor"], 0xFF00C853u32);
        assert!(v.get("launcherStyle").is_none());
        // Apps, widgets, et le déclencheur (clés inconnues comprises) sont intacts.
        assert_eq!(v["apps"][0], "org.gnome.Terminal");
        assert_eq!(v["widgets"][0], "meteo");
        assert_eq!(v["trigger"]["android"], 3);
        assert_eq!(v["trigger"]["condition"]["note"], "garde");
        // L'ordre des clés d'origine est gardé (id, name, trigger, apps…).
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(&keys[..4], ["id", "name", "trigger", "apps"]);
    }

    #[test]
    fn rewrite_changes_trigger_type_and_keeps_extra_keys() {
        let mut d = def();
        let slot = TimeSlot {
            days: [Weekday::Monday].into(),
            start: 8 * 60,
            end: 12 * 60,
        };
        let sched = Schedule { slots: vec![slot] };
        d.trigger = StateTrigger::Scheduled(sched.clone()).to_value().unwrap();
        let text = rewrite(Some(FILE), &d).unwrap();
        let back = ScreenStateDef::from_json(&text).unwrap();
        assert_eq!(back.trigger(), StateTrigger::Scheduled(sched));
        let v: Value = serde_json::from_str(&text).unwrap();
        // La condition n'a plus lieu d'être ; la clé inconnue reste.
        assert!(v["trigger"].get("condition").is_none());
        assert_eq!(v["trigger"]["android"], 3);
    }

    #[test]
    fn rewrite_refuses_bad_results() {
        let mut d = def();
        d.name = "  ".into();
        assert!(rewrite(Some(FILE), &d).is_err());
        let mut other = def();
        other.id = "autre".into();
        assert!(rewrite(Some(FILE), &other).is_err());
        assert!(rewrite(Some("[1]"), &def()).is_err());
    }

    #[test]
    fn new_state_is_written_whole() {
        let d = ScreenStateDef::from_json(r#"{"id":"sport","name":"Sport"}"#).unwrap();
        let text = rewrite(None, &d).unwrap();
        assert_eq!(ScreenStateDef::from_json(&text).unwrap(), d);
    }

    #[test]
    fn ids_from_names() {
        let none = |_: &str| false;
        assert_eq!(new_id("Révisions du Bac !", none), "revisions-du-bac");
        assert_eq!(new_id("  ", none), "etat");
        assert_eq!(new_id("Été", none), "ete");
        let taken = |id: &str| id == "sport" || id == "sport-2";
        assert_eq!(new_id("Sport", taken), "sport-3");
    }
}
