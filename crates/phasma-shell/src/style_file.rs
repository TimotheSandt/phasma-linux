//! Choix de style de l'utilisateur (LNX-70) : `$XDG_CONFIG_HOME/phasma/style.toml`, écrit par
//! `phasma-shell style set`, sinon `/usr/share/phasma/style.toml` livré avec l'image, sinon le
//! style par défaut (D2). Un fichier invalide est signalé puis ignoré.

use std::path::{Path, PathBuf};

use phasma_core::style::{
    BarLayout, CursorStyle, LauncherLayout, LauncherStyle, Motion, Parallax, RADIUS_RANGE, Rgba,
    SLEEP_RANGE, StateSignal, StyleSettings, Typeface, WidgetLook, WidgetPlacement, WindowFrame,
};

pub const VENDOR_FILE: &str = "/usr/share/phasma/style.toml";

pub fn user_file() -> Option<PathBuf> {
    crate::widgets_store::config_dir().map(|d| d.join("style.toml"))
}

/// Fichiers lus dans l'ordre : celui de l'utilisateur, puis celui du système.
pub fn files() -> Vec<PathBuf> {
    user_file()
        .into_iter()
        .chain(std::iter::once(PathBuf::from(VENDOR_FILE)))
        .collect()
}

pub fn from_toml(text: &str) -> Result<StyleSettings, String> {
    toml::from_str(text).map_err(|e| e.message().to_string())
}

pub fn to_toml(s: &StyleSettings) -> String {
    let body = toml::to_string(s).expect("des réglages simples se sérialisent toujours");
    format!(
        "# Style du bureau PHASMA (écrit par phasma-shell style set).\n\
         # Un réglage absent prend la valeur du style. Codes : voir docs/design.\n{body}"
    )
}

/// Premier fichier présent et valide ; réglages et avertissements.
pub fn load(files: &[PathBuf]) -> (StyleSettings, Option<PathBuf>, Vec<String>) {
    let mut warnings = Vec::new();
    for path in files {
        match std::fs::read_to_string(path) {
            Ok(t) => match from_toml(&t) {
                Ok(s) => return (s, Some(path.clone()), warnings),
                Err(e) => warnings.push(format!("{} ignoré : {e}", path.display())),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => warnings.push(format!("{} ignoré : {e}", path.display())),
        }
    }
    (StyleSettings::default(), None, warnings)
}

/// Réglages à modifier : ceux du fichier de l'utilisateur s'il est valide, sinon (absent) ceux du
/// système ou du style par défaut. Un fichier de l'utilisateur invalide est refusé : l'écrire
/// effacerait tous ses autres choix.
pub fn load_for_edit(user: &Path, others: &[PathBuf]) -> Result<StyleSettings, String> {
    match std::fs::read_to_string(user) {
        Ok(t) => from_toml(&t).map_err(|e| {
            format!(
                "{} invalide ({e}) : corrigez-le ou supprimez-le avant de le modifier",
                user.display()
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(load(others).0),
        Err(e) => Err(format!("{} : {e}", user.display())),
    }
}

pub fn save(file: &Path, s: &StyleSettings) -> Result<(), String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{} : {e}", p.display());
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| at(dir, &e))?;
    }
    let tmp = file.with_extension(format!("toml.{}.tmp", std::process::id()));
    std::fs::write(&tmp, to_toml(s)).map_err(|e| at(&tmp, &e))?;
    std::fs::rename(&tmp, file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        at(file, &e)
    })
}

/// Réglages modifiables par `style set <clé> <valeur>` et `style reset <clé>`.
pub const KEYS: &str = "style, accent, radius, typeface, bar, frame, cursor, launcher, widgets, \
                        widget-look, motion, parallax, signals, dashboard, reduce-motion, sleep, \
                        cosmic";

fn on_off(v: &str) -> Result<bool, String> {
    match v {
        "on" | "oui" | "true" => Ok(true),
        "off" | "non" | "false" => Ok(false),
        _ => Err(format!("« {v} » : on ou off")),
    }
}

fn coded<T: Copy>(
    v: &str,
    parse: fn(&str) -> Option<T>,
    all: &[T],
    code: fn(T) -> &'static str,
) -> Result<T, String> {
    parse(v).ok_or_else(|| {
        let codes: Vec<&str> = all.iter().map(|x| code(*x)).collect();
        format!("« {v} » : {}", codes.join(", "))
    })
}

/// Change un réglage. `value` `None` : revient à la valeur du style (`style reset`).
pub fn set(s: &mut StyleSettings, key: &str, value: Option<&str>) -> Result<(), String> {
    let defaults = StyleSettings::default();
    match (key, value) {
        ("style", Some(v)) => {
            s.style = LauncherStyle::parse(v).ok_or_else(|| {
                format!("style « {v} » : D1 à D5 (MATRIX, STRATA, SPECTRE, INSTRUMENT, INDEX)")
            })?;
        }
        ("style", None) => s.style = defaults.style,
        ("accent", Some(v)) => {
            s.accent = Some(Rgba::parse(v).ok_or_else(|| format!("accent « {v} » : #RRGGBB"))?);
        }
        ("accent", None) => s.accent = None,
        ("radius", Some(v)) => {
            let r: u16 = v
                .parse()
                .ok()
                .filter(|r| RADIUS_RANGE.contains(r))
                .ok_or_else(|| format!("radius « {v} » : de 0 à 32"))?;
            s.radius = Some(r);
        }
        ("radius", None) => s.radius = None,
        ("typeface", Some(v)) => {
            s.typeface = Some(Typeface::parse(v).ok_or_else(|| {
                format!("typeface « {v} » : DOTS, ROUNDED, SERIF, TECHNICAL, TIGHT, SYSTEM")
            })?);
        }
        ("typeface", None) => s.typeface = None,
        ("bar", v) => {
            s.bar = v
                .map(|v| coded(v, BarLayout::parse, BarLayout::ALL, BarLayout::code))
                .transpose()?;
        }
        ("frame", v) => {
            s.frame = v
                .map(|v| coded(v, WindowFrame::parse, WindowFrame::ALL, WindowFrame::code))
                .transpose()?;
        }
        ("cursor", v) => {
            s.cursor = v
                .map(|v| coded(v, CursorStyle::parse, CursorStyle::ALL, CursorStyle::code))
                .transpose()?;
        }
        ("launcher", v) => {
            s.launcher = v
                .map(|v| {
                    coded(
                        v,
                        LauncherLayout::parse,
                        LauncherLayout::ALL,
                        LauncherLayout::code,
                    )
                })
                .transpose()?;
        }
        ("widgets", v) => {
            s.widgets = v
                .map(|v| {
                    coded(
                        v,
                        WidgetPlacement::parse,
                        WidgetPlacement::ALL,
                        WidgetPlacement::code,
                    )
                })
                .transpose()?;
        }
        ("widget-look", v) => {
            s.widget_look = v
                .map(|v| coded(v, WidgetLook::parse, WidgetLook::ALL, WidgetLook::code))
                .transpose()?;
        }
        ("motion", v) => {
            s.motion = v
                .map(|v| coded(v, Motion::parse, Motion::ALL, Motion::code))
                .transpose()?;
        }
        ("parallax", v) => {
            s.parallax = v
                .map(|v| coded(v, Parallax::parse, Parallax::ALL, Parallax::code))
                .transpose()?;
        }
        ("signals", Some(v)) => {
            let mut out = Vec::new();
            for part in v.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                let sig = coded(
                    part,
                    StateSignal::parse,
                    StateSignal::ALL,
                    StateSignal::code,
                )?;
                if !out.contains(&sig) {
                    out.push(sig);
                }
            }
            s.signals = out;
        }
        ("signals", None) => s.signals = defaults.signals,
        ("dashboard", v) => s.dashboard = v.map_or(Ok(defaults.dashboard), on_off)?,
        ("reduce-motion", v) => s.reduce_motion = v.map_or(Ok(defaults.reduce_motion), on_off)?,
        ("sleep", Some("off" | "non" | "0")) => s.sleep_after = 0,
        ("sleep", Some(v)) => {
            s.sleep_after = v
                .parse()
                .ok()
                .filter(|m| SLEEP_RANGE.contains(m))
                .ok_or_else(|| format!("sleep « {v} » : minutes de 1 à 240, ou off"))?;
        }
        ("sleep", None) => s.sleep_after = defaults.sleep_after,
        ("cosmic", v) => s.cosmic = v.map_or(Ok(defaults.cosmic), on_off)?,
        _ => return Err(format!("réglage « {key} » inconnu : {KEYS}")),
    }
    Ok(())
}

/// Donne (ou retire, `None`) un style imposé à un état installé : réécrit son fichier JSON en
/// gardant tout le reste (ordre des clés compris).
pub fn set_state_style(file: &Path, style: Option<LauncherStyle>) -> Result<(), String> {
    let at = |e: &dyn std::fmt::Display| format!("{} : {e}", file.display());
    let text = std::fs::read_to_string(file).map_err(|e| at(&e))?;
    let mut v: serde_json::Value = serde_json::from_str(&text).map_err(|e| at(&e))?;
    let obj = v.as_object_mut().ok_or_else(|| at(&"pas un objet JSON"))?;
    match style {
        Some(s) => {
            obj.insert("launcherStyle".into(), s.name().into());
        }
        None => {
            obj.remove("launcherStyle");
        }
    }
    let out = serde_json::to_string_pretty(&v).map_err(|e| at(&e))?;
    phasma_core::states::ScreenStateDef::from_json(&out).map_err(|e| at(&e))?;
    let tmp = file.with_extension(format!("json.{}.tmp", std::process::id()));
    std::fs::write(&tmp, out).map_err(|e| at(&e))?;
    std::fs::rename(&tmp, file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        at(&e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_round_trip_with_codes() {
        let mut s = StyleSettings::default();
        assert_eq!(from_toml("").unwrap(), s);
        for (k, v) in [
            ("style", "d4"),
            ("accent", "#64B5F6"),
            ("radius", "12"),
            ("bar", "ba3"),
            ("cursor", "CU4"),
            ("signals", "SS1, SS3, SS1"),
            ("dashboard", "off"),
            ("sleep", "12"),
        ] {
            set(&mut s, k, Some(v)).unwrap();
        }
        let text = to_toml(&s);
        assert!(text.contains("style = \"INSTRUMENT\""), "{text}");
        assert!(text.contains("bar = \"BA3\""), "{text}");
        assert!(text.contains("signals = [\"SS1\", \"SS3\"]"), "{text}");
        assert!(text.contains("sleep_after = 12"), "{text}");
        assert_eq!(from_toml(&text).unwrap(), s);
        set(&mut s, "sleep", Some("off")).unwrap();
        assert_eq!(s.sleep_after, 0);
        set(&mut s, "sleep", None).unwrap();
        assert_eq!(s.sleep_after, 5);
        set(&mut s, "bar", None).unwrap();
        assert_eq!(s.bar, None);
        set(&mut s, "signals", None).unwrap();
        assert_eq!(s.signals, StyleSettings::default().signals);
    }

    #[test]
    fn bad_values_are_refused() {
        let mut s = StyleSettings::default();
        for (k, v) in [
            ("style", "D7"),
            ("accent", "rouge"),
            ("radius", "33"),
            ("bar", "BA6"),
            ("signals", "SS4"),
            ("dashboard", "peut-être"),
            ("sleep", "0.5"),
            ("sleep", "241"),
            ("couleur", "x"),
        ] {
            assert!(set(&mut s, k, Some(v)).is_err(), "{k} {v}");
        }
        assert_eq!(s, StyleSettings::default(), "rien n'a changé");
        let e = set(&mut s, "cursor", Some("CU9")).unwrap_err();
        assert!(e.contains("CU1, CU2, CU3, CU4, CU5"), "{e}");
        for bad in ["style = 'D9'", "radius = 'x'", "inconnu = 1", "bar = 'XX'"] {
            assert!(from_toml(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn user_file_wins_and_broken_files_are_reported() {
        let dir = std::env::temp_dir().join(format!("phasma-style-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (user, vendor) = (dir.join("user.toml"), dir.join("vendor.toml"));
        std::fs::write(&vendor, "style = 'SPECTRE'\n").unwrap();
        let (s, src, w) = load(&[user.clone(), vendor.clone()]);
        assert_eq!(
            (s.style, src.as_ref(), w.len()),
            (LauncherStyle::Spectre, Some(&vendor), 0)
        );
        std::fs::write(&user, "style = 'X'").unwrap();
        let (s, _, w) = load(&[user.clone(), vendor.clone()]);
        assert_eq!((s.style, w.len()), (LauncherStyle::Spectre, 1));
        let mut mine = StyleSettings::default();
        set(&mut mine, "style", Some("D1")).unwrap();
        save(&user, &mine).unwrap();
        assert_eq!(load(&[user, vendor]).0, mine);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_invalid_user_file_is_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("phasma-style-edit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (user, vendor) = (dir.join("style.toml"), dir.join("vendor.toml"));
        std::fs::write(&vendor, "style = 'SPECTRE'\n").unwrap();
        // Absent : on part du fichier du système.
        let s = load_for_edit(&user, std::slice::from_ref(&vendor)).unwrap();
        assert_eq!(s.style, LauncherStyle::Spectre);
        // Invalide : refusé, le fichier reste tel quel.
        std::fs::write(&user, "style = 'D1'\nbar = 'BA9'\n").unwrap();
        let e = load_for_edit(&user, &[vendor]).unwrap_err();
        assert!(e.contains("corrigez-le"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&user).unwrap(),
            "style = 'D1'\nbar = 'BA9'\n"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn state_style_keeps_the_rest_of_the_file() {
        let dir = std::env::temp_dir().join(format!("phasma-state-style-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("f1.json");
        std::fs::write(&f, r#"{"name":"Course F1","id":"f1","apps":["f1tv"]}"#).unwrap();
        set_state_style(&f, Some(LauncherStyle::Matrix)).unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(
            text.find("\"name\"") < text.find("\"id\""),
            "ordre gardé : {text}"
        );
        let d = phasma_core::states::ScreenStateDef::from_json(&text).unwrap();
        assert_eq!(d.launcher_style(), Some(LauncherStyle::Matrix));
        assert_eq!(d.apps, ["f1tv"]);
        set_state_style(&f, None).unwrap();
        let d =
            phasma_core::states::ScreenStateDef::from_json(&std::fs::read_to_string(&f).unwrap())
                .unwrap();
        assert_eq!(d.launcher_style, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
